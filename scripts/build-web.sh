#!/bin/sh
# Builds the browser player's wasm in release and copies it beside the page:
# web/ldh_web.wasm. Needs `rustup target add wasm32-unknown-unknown`.
#
# The release profile is set here, for this build only: size-leaning
# (opt-level "z" was 1.2 MiB gzipped against 1.8 for 3 in the wasm32 spike,
# project/2026-12-01-wasm32-spike.md), LTO, and abort on panic.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

: "${LDH_WEB_OPT_LEVEL:=z}"
export CARGO_PROFILE_RELEASE_OPT_LEVEL="$LDH_WEB_OPT_LEVEL"
export CARGO_PROFILE_RELEASE_LTO=true
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_PANIC=abort

libdir=$(rustc --print target-libdir --target wasm32-unknown-unknown 2>/dev/null || true)
if [ -z "$libdir" ] || [ ! -d "$libdir" ]; then
    echo "build-web: the wasm32-unknown-unknown target is not installed for $(command -v rustc)." >&2
    echo "  run: rustup target add wasm32-unknown-unknown" >&2
    exit 1
fi

cargo build --release --target wasm32-unknown-unknown -p ldh-web
cp target/wasm32-unknown-unknown/release/ldh_web.wasm web/ldh_web.wasm
ls -l web/ldh_web.wasm
