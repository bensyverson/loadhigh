#!/bin/sh
# Regenerates the goldens of `ldh help std` under crates/ldh-help/tests/golden/
# (std.txt, std-<module>.txt, error-unknown-std-module.txt) from the embedded
# std sources. Run it after any change to crates/ldh-std/std/ or
# crates/ldh-help/text/std/, then read `git diff` on the goldens: a changed
# page is a changed expectation.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
golden="$root/crates/ldh-help/tests/golden"
ldh() { cargo run -q -p ldh --manifest-path "$root/Cargo.toml" -- "$@"; }
ldh help std > "$golden/std.txt"
for path in $(ldh help std --json | python3 -I -c 'import json,sys; [print(m["name"]) for m in json.load(sys.stdin)["result"]["modules"]]'); do
  name=${path##*.}
  ldh help std "$path" > "$golden/std-$name.txt"
done
ldh help std platfromer 2> "$golden/error-unknown-std-module.txt" || true
