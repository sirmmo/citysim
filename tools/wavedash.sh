#!/bin/sh
# Builds citysim's browser version for Wavedash (https://wavedash.com) and uploads it as a new
# build:
#   sh tools/wavedash.sh [citysim]
# wavedash.toml (at the root) says where: _wavedash/, filled with the browser build the way the
# Pages workflow makes site/play/ (`cargo run -p xtask -- web-dist`), without the offline copy
# (sw.js: the page plays on without it). It builds in the pinned dev container (scripts/dev.sh),
# or with the cargo on PATH in CI (GITHUB_ACTIONS set) or with WAVEDASH_NATIVE=1. With the
# `wavedash` CLI on PATH it then runs `wavedash build push` (WAVEDASH_TOKEN from the
# environment); without it, or with WAVEDASH_DRY_RUN=1, it only says what it would push.
# The build id the CLI
# prints ("Build ID: <id>") goes to $WAVEDASH_BUILD_ID_FILE (if set) and, in GitHub Actions, to
# $GITHUB_OUTPUT as build_id; WAVEDASH_PUBLISH=1 then publishes it (`wavedash publish <id> --yes`,
# retried while Wavedash still processes the build; WAVEDASH_SUMMARY is the release summary if set).
# The game id: WAVEDASH_GAME_ID_CITYSIM or WAVEDASH_GAME_ID, else game_id in wavedash.toml.
set -e
cd "$(dirname "$0")/.."
GAMES="citysim"
only=${1:-all}
case " all $GAMES " in
  *" $only "*) only=citysim ;;
  *) echo "unknown game '$only': citysim (the only one), or all" >&2; exit 2 ;;
esac

# Every relative path the build's pages and scripts name must be in it; none may start at /.
check() {
  b=$1
  [ -f "$b/index.html" ] || { echo "$b/index.html is missing" >&2; exit 1; }
  bad=$(find "$b" -type f \( -name '*.html' -o -name '*.js' -o -name '*.css' \) ! -path '*/vendor/*' ! -name '*.min.js' |
    while read -r f; do
      d=$(dirname "$f")
      { grep -oE '(src|href)="[^"]*"' "$f" | sed -E 's/^(src|href)="//; s/"$//'
        grep -oE "(from|import\\() *['\"]\\.{1,2}/[^'\"]*['\"]" "$f" | sed -E "s/^(from|import\\() *['\"]//; s/['\"]\$//"
      } | while read -r r; do
        case $r in '' | '#'* | *'://'* | '//'* | data:* | mailto:* | javascript:* | *'$'* | *'{'*) continue ;; /*) echo "$f: $r starts at /"; continue ;; esac
        p=${r%%[?#]*}
        [ -z "$p" ] || [ -e "$d/$p" ] || echo "$f: $r is not in the build"
      done
    done)
  [ -z "$bad" ] || { echo "$bad" >&2; exit 1; }
}

# The variable that holds a game's id, and the id: game_id <game> <folder of its wavedash.toml>.
id_var() { echo "WAVEDASH_GAME_ID_$(echo "$1" | tr 'a-z-' 'A-Z_')"; }
game_id() {
  eval "id=\${$(id_var "$1"):-}"
  [ -n "$id" ] || [ "$only" = all ] || id=${WAVEDASH_GAME_ID:-}
  [ -n "$id" ] || id=$(sed -n 's/^game_id *= *"\([^"]*\)".*/\1/p' "$2/wavedash.toml")
  echo "$id"
}

# Uploads one build: push <game> <folder of its wavedash.toml> <its upload_dir>.
push() {
  slug=$1 conf=$2 build=$3
  check "$build"
  id=$(game_id "$slug" "$conf")
  msg=${WAVEDASH_MESSAGE:-"$slug $(git rev-parse --short HEAD 2>/dev/null || echo local)"}
  size=$(du -sh "$build" | cut -f1)
  if command -v wavedash >/dev/null 2>&1 && [ -z "${WAVEDASH_DRY_RUN:-}" ]; then
    case $id in '' | SET-ME) echo "$slug: no Wavedash game id: set $(id_var "$slug") or game_id in $conf/wavedash.toml" >&2; exit 1 ;; esac
    [ -n "${WAVEDASH_TOKEN:-}" ] || echo "$slug: WAVEDASH_TOKEN is not set; the CLI uses its own login, if any" >&2
    echo "$slug: pushing $build ($size) to Wavedash game $id"
    log=$(mktemp)
    # (Not piped through tee: sh has no pipefail, and a failed upload must fail the script.)
    if ! (cd "$conf" && WAVEDASH_GAME_ID=$id wavedash build push -m "$msg") > "$log" 2>&1; then
      cat "$log"; rm -f "$log"; echo "$slug: wavedash build push failed" >&2; exit 1
    fi
    cat "$log"
    # The CLI prints "Build ID: <id>" once the upload is done (docs.wavedash.com/tutorials/ci-cd).
    bid=$(sed 's/\x1b\[[0-9;]*m//g' "$log" | sed -n 's/^ *Build ID: *\([A-Za-z0-9_-]*\).*/\1/p' | tail -n 1)
    rm -f "$log"
    [ -n "$bid" ] || { echo "$slug: no 'Build ID:' line in the CLI's output" >&2; exit 1; }
    echo "$slug: build $bid"
    [ -z "${WAVEDASH_BUILD_ID_FILE:-}" ] || echo "$bid" >> "$WAVEDASH_BUILD_ID_FILE"
    [ -z "${GITHUB_OUTPUT:-}" ] || echo "build_id=$bid" >> "$GITHUB_OUTPUT"
    published=no
    if [ "${WAVEDASH_PUBLISH:-0}" = 1 ] || [ "${WAVEDASH_PUBLISH:-}" = true ]; then
      echo "$slug: publishing build $bid"
      # Wavedash processes a build after the upload: "Only completed builds can be published" until
      # then. Retry every 20 s for up to WAVEDASH_PUBLISH_WAIT seconds (default 15 minutes).
      waited=0; limit=${WAVEDASH_PUBLISH_WAIT:-900}
      while :; do
        if [ -n "${WAVEDASH_SUMMARY:-}" ]; then
          out=$(cd "$conf" && WAVEDASH_GAME_ID=$id wavedash publish "$bid" --summary "$WAVEDASH_SUMMARY" --yes 2>&1) && rc=0 || rc=$?
        else
          out=$(cd "$conf" && WAVEDASH_GAME_ID=$id wavedash publish "$bid" --yes 2>&1) && rc=0 || rc=$?
        fi
        echo "$out"
        [ "$rc" = 0 ] && break
        if echo "$out" | grep -q -i "only completed builds" && [ "$waited" -lt "$limit" ]; then
          echo "$slug: build $bid still processing, retrying in 20 s ($waited s so far)"
          sleep 20; waited=$((waited + 20))
          continue
        fi
        exit "$rc"
      done
      published=yes
    fi
    [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "- $slug: Wavedash build $bid (published: $published)" >> "$GITHUB_STEP_SUMMARY"
  else
    echo "$slug: would push $build ($size) to Wavedash game ${id:-SET-ME}: cd $conf && wavedash build push -m \"$msg\""
    if [ "${WAVEDASH_PUBLISH:-0}" = 1 ] || [ "${WAVEDASH_PUBLISH:-}" = true ]; then
      echo "$slug: then would publish it: wavedash publish <BUILD_ID> --yes"
    fi
  fi
}

build='cargo build --locked --release --target wasm32-unknown-unknown -p opencity && rm -rf _wavedash && cargo run --locked -q -p xtask -- web-dist _wavedash'
if [ -n "${GITHUB_ACTIONS:-}" ] || [ -n "${WAVEDASH_NATIVE:-}" ]; then
  sh -c "$build"
else
  scripts/dev.sh sh -c "$build"
fi
rm -f _wavedash/sw.js
push citysim . _wavedash
