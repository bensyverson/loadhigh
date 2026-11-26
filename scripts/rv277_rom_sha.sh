#!/bin/sh
# Review probe (rv277): build every example with the new and the old ldh
# and compare ROM SHA-1s. Usage: rv277_rom_sha.sh NEW_ROOT OLD_ROOT OUT_DIR
new=$1
old=$2
out=$3
export LDH_GBCLI=${LDH_GBCLI:-/Users/ben/git/gbcli/target/debug/gbcli}
mkdir -p "$out"
for f in "$new"/examples/*/*.ldh; do
  n=$(basename "$f" .ldh)
  d=$(basename "$(dirname "$f")")
  "$new/target/debug/ldh" build "$f" --out "$out/$d-new.gb" >/dev/null 2>&1
  rn=$?
  "$old/target/debug/ldh" build "$old/examples/$d/$n.ldh" --out "$out/$d-old.gb" >/dev/null 2>&1
  ro=$?
  a=$(shasum "$out/$d-new.gb" 2>/dev/null | cut -d' ' -f1)
  b=$(shasum "$out/$d-old.gb" 2>/dev/null | cut -d' ' -f1)
  if [ "$a" = "$b" ]; then s=same; else s=DIFF; fi
  echo "$d exit=$rn/$ro $s $a"
done
