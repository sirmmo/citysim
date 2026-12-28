//! Build helpers.
//!
//! `android-shim <dir>`: writes a copy of the game's crates whose manifests
//! the Cargo 1.61 embedded in cargo-quad-apk can parse (no workspace
//! inheritance, lockfile v3). See scripts/android.sh.
//!
//! `web-dist <dir>`: assembles the browser version (the wasm, the page, its
//! JavaScript and the data files packed into one download). See scripts/web.sh.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use toml::{Table, Value};

/// Dependencies unused on Android whose manifests Cargo 1.61 cannot resolve.
const DROP_ON_ANDROID: &[&str] = &["env_logger", "egui-macroquad", "egui_plot", "opencity-zeroad", "ureq"];

/// Declared MSRV of the shim crates; see `android_shim`.
const SHIM_RUST_VERSION: &str = "1.79";

/// Crates the Android game needs, in dependency order.
const CRATES: &[&str] = &["opencity-core", "opencity-mapgen", "opencity-assets", "opencity-geo", "opencity-kit", "opencity"];

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [task, out] if task == "android-shim" => android_shim(Path::new(out)),
        [task, out] if task == "web-dist" => web_dist(Path::new(out)),
        _ => bail!("usage: cargo run -p xtask -- android-shim <out-dir> | web-dist <out-dir>"),
    }
}

fn read_toml(p: &Path) -> Result<Table> {
    Ok(fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?.parse::<Table>()?)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

fn is_inherited(v: &Value) -> bool {
    v.as_table().and_then(|t| t.get("workspace")).and_then(Value::as_bool) == Some(true)
}

fn android_shim(out: &Path) -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let ws_manifest = read_toml(&root.join("Cargo.toml"))?;
    let ws = ws_manifest.get("workspace").and_then(Value::as_table).context("no [workspace]")?;
    let ws_package = ws.get("package").and_then(Value::as_table).cloned().unwrap_or_default();
    let ws_deps = ws.get("dependencies").and_then(Value::as_table).cloned().unwrap_or_default();

    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    for name in CRATES {
        let dir = root.join("crates").join(name);
        let mut manifest = read_toml(&dir.join("Cargo.toml"))?;
        let package = manifest.get_mut("package").and_then(Value::as_table_mut).context("no [package]")?;
        for (key, value) in package.iter_mut() {
            if is_inherited(value) {
                *value = ws_package.get(key).cloned().with_context(|| format!("{name}: workspace has no package.{key}"))?;
            }
        }
        package.insert("edition".into(), "2021".into());
        // Lets the MSRV-aware resolver pick dependency versions that predate
        // edition 2024 (which Cargo 1.61 cannot parse). rustc 1.88 still compiles.
        package.insert("rust-version".into(), SHIM_RUST_VERSION.into());
        // Tests are not built for Android; the platform-specific dependencies
        // (desktop networking, the browser glue) are not used there.
        manifest.remove("dev-dependencies");
        manifest.remove("target");
        if let Some(deps) = manifest.get_mut("dependencies").and_then(Value::as_table_mut) {
            deps.retain(|dep, _| !DROP_ON_ANDROID.contains(&dep));
            for (dep, value) in deps.iter_mut() {
                if !is_inherited(value) {
                    continue;
                }
                let mut resolved = match ws_deps.get(dep).with_context(|| format!("{name}: workspace has no dependency {dep}"))? {
                    Value::String(v) => {
                        let mut t = Table::new();
                        t.insert("version".into(), v.clone().into());
                        t
                    }
                    Value::Table(t) => t.clone(),
                    other => bail!("unexpected workspace dependency {dep} = {other}"),
                };
                if let Some(Value::String(path)) = resolved.get("path") {
                    // Workspace paths are relative to the root; make them relative to the crate.
                    let crate_dir = Path::new(path).file_name().unwrap().to_string_lossy().into_owned();
                    resolved.insert("path".into(), format!("../{crate_dir}").into());
                }
                if let Some(local) = value.as_table() {
                    for (k, v) in local {
                        if k != "workspace" {
                            resolved.insert(k.clone(), v.clone());
                        }
                    }
                }
                *value = Value::Table(resolved);
            }
        }
        let dest = out.join("crates").join(name);
        fs::create_dir_all(&dest)?;
        fs::write(dest.join("Cargo.toml"), toml::to_string(&manifest)?)?;
        copy_dir(&dir.join("src"), &dest.join("src"))?;
        if dir.join("android").exists() {
            copy_dir(&dir.join("android"), &dest.join("android"))?;
        }
    }

    let mut root_manifest = Table::new();
    let mut workspace = Table::new();
    workspace.insert("members".into(), Value::Array(CRATES.iter().map(|c| Value::from(format!("crates/{c}"))).collect()));
    workspace.insert("resolver".into(), "2".into());
    root_manifest.insert("workspace".into(), Value::Table(workspace));
    if let Some(profile) = ws_manifest.get("profile") {
        root_manifest.insert("profile".into(), profile.clone());
    }
    fs::write(out.join("Cargo.toml"), toml::to_string(&root_manifest)?)?;

    copy_dir(&root.join("assets"), &out.join("assets"))?;
    // Kit packs hold bought art and stay on the machine that built them.
    let _ = fs::remove_dir_all(out.join("assets").join("kits"));
    // Baked art skins (e.g. 0 A.D.) are large and locally installed; leave them
    // out of the APK unless CITYSIM_ANDROID_BAKED_ART=1.
    if std::env::var("CITYSIM_ANDROID_BAKED_ART").as_deref() != Ok("1") {
        let skins = out.join("assets").join("skins");
        if let Ok(text) = fs::read_to_string(skins.join("generated.toml")) {
            let generated: Table = text.parse()?;
            for id in generated.get("skins").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                let _ = fs::remove_dir_all(skins.join(id));
            }
            fs::remove_file(skins.join("generated.toml"))?;
        }
    }
    // Fresh lockfile: dependency versions compatible with Rust 1.79, written in
    // lockfile format v3 (chosen by Cargo from that MSRV).
    let status = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["generate-lockfile", "--quiet"])
        .env("CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS", "fallback")
        .current_dir(out)
        .status()?;
    if !status.success() {
        bail!("cargo generate-lockfile failed in {}", out.display());
    }
    println!("android shim written to {}", out.display());
    Ok(())
}

/// Files under `assets/` left out of the browser pack: source downloads,
/// locally baked art (gitignored) and leftovers.
fn skip_in_pack(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    rel.starts_with("third-party/")
        // Kit packs hold bought art: never in the browser's download
        // (docs/ROMAN.md).
        || rel.starts_with("kits/")
        || rel.starts_with("zeroad/")
        || rel.starts_with("skins/antiquity-")
        || rel.starts_with("skins/antiquity/models/")
        || rel.starts_with("skins/antiquity/textures/")
        || rel == "skins/antiquity/models.toml"
        || rel == "skins/antiquity/ATTRIBUTION.txt"
        || rel == "skins/generated.toml"
        || rel.contains("__pycache__")
        || name.starts_with('.')
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk(&path, base, out)?;
        } else {
            let rel = path.strip_prefix(base)?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            out.push((rel, path));
        }
    }
    Ok(())
}

/// `assets.pack`: gzip of a text index (`CSPK1`, then `<size> <path>` lines,
/// then a blank line) followed by the files' bytes in index order. Read by
/// `crates/opencity/src/web.rs`.
fn web_dist(out: &Path) -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    fs::create_dir_all(out)?;
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let wasm = std::env::var_os("CITYSIM_WASM").map_or_else(|| target.join("wasm32-unknown-unknown/release/opencity.wasm"), PathBuf::from);
    fs::copy(&wasm, out.join("opencity.wasm"))
        .with_context(|| format!("copying {} (build it: cargo build --release --target wasm32-unknown-unknown -p opencity)", wasm.display()))?;
    for f in
        ["index.html", "citysim.js", "wavedash.js", "mq_js_bundle.js", "manifest.webmanifest", "sw.js", "icon-192.png", "icon-512.png", "icon-maskable-512.png"]
    {
        fs::copy(root.join("web").join(f), out.join(f)).with_context(|| format!("copying web/{f}"))?;
    }
    // Each build loads its own game code, whatever the browser kept (the
    // game asks for its asset pack the same way, see `web.rs`).
    let build = std::env::var("GITHUB_SHA")
        .unwrap_or_else(|_| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or_else(|_| "0".into(), |d| d.as_secs().to_string()));
    let page = fs::read_to_string(out.join("index.html"))?;
    if !page.contains("load(\"opencity.wasm\")") {
        bail!("web/index.html no longer loads opencity.wasm the way web-dist stamps it");
    }
    fs::write(out.join("index.html"), page.replace("load(\"opencity.wasm\")", &format!("load(\"opencity.wasm?v={build}\")")))?;
    // The service worker keeps exactly this build: a new stamp makes the
    // browser fetch the new one. It asks for the two big files by the
    // addresses the page and the game use (`web.rs` stamps the pack with
    // the commit when there is one).
    let worker = fs::read_to_string(out.join("sw.js"))?;
    let stamps = ["var BUILD = \"dev\";", "var WASM = \"opencity.wasm\";", "var PACK = \"assets.pack\";"];
    if let Some(missing) = stamps.iter().find(|s| !worker.contains(**s)) {
        bail!("web/sw.js no longer has the line web-dist stamps: {missing}");
    }
    let pack = std::env::var("GITHUB_SHA").map_or_else(|_| "assets.pack".to_string(), |sha| format!("assets.pack?v={sha}"));
    let worker = worker
        .replace(stamps[0], &format!("var BUILD = \"{build}\";"))
        .replace(stamps[1], &format!("var WASM = \"opencity.wasm?v={build}\";"))
        .replace(stamps[2], &format!("var PACK = \"{pack}\";"));
    fs::write(out.join("sw.js"), worker)?;
    let assets = root.join("assets");
    let mut files = Vec::new();
    walk(&assets, &assets, &mut files)?;
    let mut index = String::from("CSPK1\n");
    let mut data = Vec::new();
    let mut count = 0;
    for (rel, path) in &files {
        if skip_in_pack(rel) {
            continue;
        }
        let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        index.push_str(&format!("{} {rel}\n", bytes.len()));
        data.extend_from_slice(&bytes);
        count += 1;
    }
    index.push('\n');
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(index.as_bytes())?;
    enc.write_all(&data)?;
    let gz = enc.finish()?;
    fs::write(out.join("assets.pack"), &gz)?;
    let mb = |n: usize| n as f64 / (1024.0 * 1024.0);
    println!(
        "web build in {}: opencity.wasm {:.1} MB, assets.pack {:.1} MB ({count} files, {:.1} MB unpacked)",
        out.display(),
        mb(fs::metadata(&wasm)?.len() as usize),
        mb(gz.len()),
        mb(data.len())
    );
    Ok(())
}
