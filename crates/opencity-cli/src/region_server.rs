//! A region server: several players, each with a town of one region.
//!
//! A tiny HTTP/1.1 service on the standard library, keeping the region
//! file (`region.json`, see `opencity_core::region`) in a folder. Players
//! claim a slot, then send their town's summary every month and read the
//! others'; trade and shared culture are worked out by each game from the
//! summaries, exactly as in a region played alone.
//!
//! * `GET /region`: the region, every town's summary and player.
//! * `POST /claim` `{"slot": [x, y], "player": "name"}`: claims a free slot
//!   (or the player's own again) and returns `{"token": …}`.
//! * `PUT /city` `{"token": …, "summary": {…}}`: the town's latest summary.
//! * `POST /deal` `{"token": …, "action": …}`: deals with the neighbours
//!   (see `opencity_core::deals`): `offer` (`to`, `resource`, `amount`,
//!   `fee`, `months`, `sells`), `accept`, `decline`, `cancel` (`id`),
//!   `report` (`id`, `delivered`: the seller's month) and `collect` (what
//!   the town is owed for deals the other side cancelled). An offer to a
//!   town nobody plays is answered at once, from its summary.
//!
//! Every answer allows any origin and `OPTIONS` is answered for free, so
//! the browser build (a page on another host) can play too.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use opencity_core::region::{Region, RegionCity};
use serde_json::{json, Value};

pub struct State {
    dir: PathBuf,
    region: Region,
    /// Token -> slot.
    tokens: BTreeMap<String, [u32; 2]>,
    /// The region's rules, for deals between towns (none: no deals).
    rules: Option<Arc<opencity_core::rules::Ruleset>>,
}

impl State {
    fn save(&self) -> Result<()> {
        std::fs::write(self.dir.join("region.json"), self.region.to_json())?;
        std::fs::write(self.dir.join("tokens.json"), serde_json::to_string_pretty(&self.tokens)?)?;
        Ok(())
    }
}

/// Opens (or creates) the region in `dir`, without rules (no deals).
#[cfg(test)]
pub fn open(dir: &Path, create: impl FnOnce() -> Region) -> Result<Arc<Mutex<State>>> {
    open_with(dir, create, |_| None)
}

/// Opens (or creates) the region in `dir`, with its rules loaded by `rules`
/// (from its rules id) for the deals between towns.
pub fn open_with(
    dir: &Path,
    create: impl FnOnce() -> Region,
    rules: impl FnOnce(&str) -> Option<Arc<opencity_core::rules::Ruleset>>,
) -> Result<Arc<Mutex<State>>> {
    std::fs::create_dir_all(dir)?;
    let region = match std::fs::read_to_string(dir.join("region.json")) {
        Ok(text) => Region::from_json(&text).context("parsing region.json")?,
        Err(_) => create(),
    };
    let tokens = std::fs::read_to_string(dir.join("tokens.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let rules = region.rules.as_deref().and_then(rules);
    let state = State { dir: dir.to_owned(), region, tokens, rules };
    state.save()?;
    Ok(Arc::new(Mutex::new(state)))
}

/// Serves until the process ends.
pub fn serve(listener: TcpListener, state: Arc<Mutex<State>>) -> Result<()> {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let state = state.clone();
        std::thread::spawn(move || {
            if let Err(e) = handle(stream, &state) {
                log::warn!("region server: {e:#}");
            }
        });
    }
    Ok(())
}

/// Headers letting pages from any origin call the server (CORS).
const CORS: &str = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, PUT, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Max-Age: 86400";

fn respond(mut s: &TcpStream, code: u16, body: &Value) -> Result<()> {
    if code == 204 {
        write!(s, "HTTP/1.1 204 No Content\r\n{CORS}\r\nConnection: close\r\n\r\n")?;
        return Ok(());
    }
    let text = body.to_string();
    let reason = match code {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        _ => "Error",
    };
    write!(s, "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{CORS}\r\nConnection: close\r\n\r\n{text}", text.len())?;
    Ok(())
}

fn handle(stream: TcpStream, state: &Mutex<State>) -> Result<()> {
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; length.min(1 << 20)];
    reader.read_exact(&mut body)?;
    let body: Value = if body.is_empty() { Value::Null } else { serde_json::from_slice(&body).unwrap_or(Value::Null) };
    let mut st = state.lock().unwrap();
    match (method.as_str(), path.as_str()) {
        // A browser asking whether it may send the real request.
        ("OPTIONS", _) => respond(&stream, 204, &Value::Null),
        ("GET", "/region") => respond(&stream, 200, &serde_json::to_value(&st.region)?),
        ("GET", "/health") => respond(&stream, 200, &json!({ "ok": true })),
        ("POST", "/claim") => {
            let (Some(slot), Some(player)) =
                (body.get("slot").and_then(|s| serde_json::from_value::<[u32; 2]>(s.clone()).ok()), body.get("player").and_then(Value::as_str))
            else {
                return respond(&stream, 400, &json!({ "error": "needs slot [x, y] and player" }));
            };
            if slot[0] >= st.region.size[0] || slot[1] >= st.region.size[1] {
                return respond(&stream, 400, &json!({ "error": "no such slot" }));
            }
            if let Some(c) = st.region.city(slot) {
                if c.player.as_deref().is_some_and(|p| p != player) {
                    return respond(&stream, 409, &json!({ "error": format!("{} plays that town", c.player.clone().unwrap_or_default()) }));
                }
            }
            let token = format!("{:016x}{:016x}", rand_u64(), rand_u64());
            st.tokens.retain(|_, s| *s != slot);
            st.tokens.insert(token.clone(), slot);
            if st.region.city(slot).is_none() {
                // Unnamed until the player's game names the town.
                st.region.cities.push(RegionCity { slot, ..Default::default() });
            }
            if let Some(c) = st.region.cities.iter_mut().find(|c| c.slot == slot) {
                c.player = Some(player.to_string());
            }
            st.save()?;
            respond(&stream, 200, &json!({ "token": token, "slot": slot, "region": st.region }))
        }
        ("PUT", "/city") => {
            let Some(slot) = body.get("token").and_then(Value::as_str).and_then(|t| st.tokens.get(t).copied()) else {
                return respond(&stream, 403, &json!({ "error": "unknown token: claim a slot first" }));
            };
            let Some(mut summary) = body.get("summary").and_then(|s| serde_json::from_value::<RegionCity>(s.clone()).ok()) else {
                return respond(&stream, 400, &json!({ "error": "needs a summary" }));
            };
            summary.slot = slot;
            summary.player = st.region.city(slot).and_then(|c| c.player.clone());
            match st.region.cities.iter_mut().find(|c| c.slot == slot) {
                Some(c) => *c = summary,
                None => st.region.cities.push(summary),
            }
            st.save()?;
            respond(&stream, 200, &json!({ "ok": true }))
        }
        ("POST", "/deal") => {
            let Some(slot) = body.get("token").and_then(Value::as_str).and_then(|t| st.tokens.get(t).copied()) else {
                return respond(&stream, 403, &json!({ "error": "unknown token: claim a slot first" }));
            };
            let Some(rules) = st.rules.clone() else {
                return respond(&stream, 400, &json!({ "error": "this region has no rules with deals" }));
            };
            let id = || body.get("id").and_then(Value::as_u64).map(|i| i as u32).ok_or("needs the deal's id".to_string());
            let num = |k: &str| body.get(k).and_then(Value::as_f64);
            let done: Result<Value, String> = match body.get("action").and_then(Value::as_str).unwrap_or("") {
                "offer" => (|| {
                    let to = body.get("to").and_then(|s| serde_json::from_value::<[u32; 2]>(s.clone()).ok()).ok_or("needs to [x, y]")?;
                    let resource = body.get("resource").and_then(Value::as_str).ok_or("needs a resource")?;
                    let sells = body.get("sells").and_then(Value::as_bool).unwrap_or(true);
                    let (amount, fee, months) = (num("amount").unwrap_or(0.0) as f32, num("fee").unwrap_or(0.0) as i64, num("months").unwrap_or(0.0) as u32);
                    let id = st.region.offer(&rules, slot, to, resource, amount, fee, months, sells)?;
                    // A town nobody plays answers at once.
                    let answer = st.region.consider(&rules, id, num("ticks_a_month").unwrap_or(100.0) as f32);
                    Ok(json!({ "id": id, "answer": format!("{answer:?}") }))
                })(),
                "accept" => id().and_then(|i| st.region.accept(i, slot)).map(|_| json!({ "ok": true })),
                "decline" => id().and_then(|i| st.region.decline(i, slot)).map(|_| json!({ "ok": true })),
                "cancel" => id().and_then(|i| st.region.cancel(&rules, i, slot)).map(|fee| json!({ "fee": fee })),
                "report" => id()
                    .and_then(|i| {
                        if st.region.contracts.iter().any(|c| c.id == i && c.seller != slot) {
                            return Err("only the seller reports a month".into());
                        }
                        st.region.report(&rules, i, num("delivered").unwrap_or(1.0) as f32)
                    })
                    .map(|_| json!({ "ok": true })),
                "collect" => Ok(json!({ "collected": st.region.collect(slot) })),
                other => Err(format!("unknown action {other:?}")),
            };
            match done {
                Ok(v) => {
                    st.save()?;
                    respond(&stream, 200, &v)
                }
                Err(e) => respond(&stream, 400, &json!({ "error": e })),
            }
        }
        _ => respond(&stream, 404, &json!({ "error": "unknown route" })),
    }
}

/// Unpredictable enough for tokens among friends (not cryptographic).
fn rand_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(addr: &str, method: &str, path: &str, body: &Value) -> String {
        let mut s = TcpStream::connect(addr).unwrap();
        let text = body.to_string();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{text}", text.len()).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    fn call(addr: &str, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let out = raw(addr, method, path, body);
        let code = out.split_whitespace().nth(1).unwrap().parse().unwrap();
        let body = out.split("\r\n\r\n").nth(1).unwrap_or("null");
        (code, serde_json::from_str(body).unwrap())
    }

    #[test]
    fn players_claim_towns_and_share_summaries() {
        let dir = std::env::temp_dir().join(format!("citysim-region-{}", rand_u64()));
        let state = open(&dir, || Region::new("Net", [2, 1], 32, 3, Some("glassbox".into()))).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || serve(listener, state));
        let (code, r) = call(&addr, "POST", "/claim", &json!({ "slot": [0, 0], "player": "ada" }));
        assert_eq!(code, 200, "{r}");
        let token = r["token"].as_str().unwrap().to_string();
        // Someone else cannot take Ada's town; the next one is free.
        assert_eq!(call(&addr, "POST", "/claim", &json!({ "slot": [0, 0], "player": "bob" })).0, 409);
        assert_eq!(call(&addr, "POST", "/claim", &json!({ "slot": [1, 0], "player": "bob" })).0, 200);
        let summary = json!({ "slot": [9, 9], "name": "Adaville", "file": "", "population": 1200, "culture": { "ideas": 4.0 } });
        assert_eq!(call(&addr, "PUT", "/city", &json!({ "token": token, "summary": summary })).0, 200);
        assert_eq!(call(&addr, "PUT", "/city", &json!({ "token": "nope", "summary": summary })).0, 403);
        let (_, region) = call(&addr, "GET", "/region", &Value::Null);
        let region: Region = serde_json::from_value(region).unwrap();
        let ada = region.city([0, 0]).unwrap();
        assert_eq!((ada.name.as_str(), ada.population, ada.player.as_deref()), ("Adaville", 1200, Some("ada")));
        // Bob's town takes in a share of Ada's ideas.
        assert!((region.culture_for([1, 0])["ideas"] - 0.4).abs() < 1e-6);
        // The browser build calls from another origin: preflights pass and
        // every answer names the allowed origin.
        let preflight = raw(&addr, "OPTIONS", "/city", &Value::Null);
        assert!(preflight.starts_with("HTTP/1.1 204") && preflight.contains("Access-Control-Allow-Methods: GET, POST, PUT, OPTIONS"), "{preflight}");
        assert!(raw(&addr, "GET", "/region", &Value::Null).contains("Access-Control-Allow-Origin: *"));
        assert!(dir.join("region.json").is_file() && dir.join("tokens.json").is_file());
        // Without rules there are no deals.
        assert_eq!(call(&addr, "POST", "/deal", &json!({ "token": token, "action": "collect" })).0, 400);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn players_make_deals_through_the_server() {
        let dir = std::env::temp_dir().join(format!("citysim-deals-{}", rand_u64()));
        let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let state = open_with(&dir, || Region::new("Net", [2, 1], 32, 3, Some("glassbox".into())), |id| opencity_assets::rules::load(&data, id).ok()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || serve(listener, state));
        let token = |slot: [u32; 2], who: &str| call(&addr, "POST", "/claim", &json!({ "slot": slot, "player": who })).1["token"].as_str().unwrap().to_string();
        let (ada, bob) = (token([0, 0], "ada"), token([1, 0], "bob"));
        // Ada offers Bob water; Bob plays his town, so it waits for him.
        let (code, r) = call(
            &addr,
            "POST",
            "/deal",
            &json!({ "token": ada, "action": "offer", "to": [1, 0], "resource": "water", "amount": 10, "fee": 120, "months": 6, "sells": true }),
        );
        assert_eq!(code, 200, "{r}");
        assert_eq!(r["answer"], "Waiting");
        let id = r["id"].as_u64().unwrap();
        assert_eq!(call(&addr, "POST", "/deal", &json!({ "token": ada, "action": "accept", "id": id })).0, 400, "not Ada's to accept");
        assert_eq!(call(&addr, "POST", "/deal", &json!({ "token": bob, "action": "accept", "id": id })).0, 200);
        // Ada (the seller) reports a short month; Bob cancels and Ada collects.
        assert_eq!(call(&addr, "POST", "/deal", &json!({ "token": bob, "action": "report", "id": id, "delivered": 0.2 })).0, 400);
        assert_eq!(call(&addr, "POST", "/deal", &json!({ "token": ada, "action": "report", "id": id, "delivered": 0.5 })).0, 200);
        let (_, r) = call(&addr, "POST", "/deal", &json!({ "token": bob, "action": "cancel", "id": id }));
        assert_eq!(r["fee"], 240);
        let (_, r) = call(&addr, "POST", "/deal", &json!({ "token": ada, "action": "collect" }));
        assert_eq!(r["collected"][0][1], 240);
        let (_, region) = call(&addr, "GET", "/region", &Value::Null);
        let region: Region = serde_json::from_value(region).unwrap();
        assert_eq!(region.contracts[0].short, 1);
        assert!(matches!(&region.contracts[0].stage, opencity_core::deals::Stage::Ended { why } if why.contains("cancelled")));
        let _ = std::fs::remove_dir_all(dir);
    }
}
