#!/bin/sh
# Review probe (rv277): real platformer art stamped at random, ROM vs
# interpreter, by a hash of the canvas. Usage: rv277_real_stamp.sh LDH WORKDIR FROM TO
ldh=$1
w=$2
export LDH_GBCLI=${LDH_GBCLI:-/Users/ben/git/gbcli/target/debug/gbcli}
here=$(dirname "$0")
mkdir -p "$w/assets/sprites"
cp "$here/../examples/platformer/assets/sprites/hero.png" "$here/../examples/platformer/assets/sprites/walker.png" "$w/assets/sprites/"
s=$3
while [ "$s" -lt "$4" ]; do
  python3 "$here/rv277_real_stamp_gen.py" "$s" > "$w/g.ldh"
  h=$("$ldh" test "$w/g.ldh" --on interp 2>&1 | sed -n 's/.*h is \([0-9]*\)$/\1/p')
  python3 "$here/rv277_real_stamp_gen.py" "$s" "$h" > "$w/g.ldh"
  r=$("$ldh" test "$w/g.ldh" --on both 2>&1 | tail -4)
  case "$r" in
    *"1 pass"*) echo "seed $s ok h=$h" ;;
    *) echo "seed $s FAIL h=$h: $r" ;;
  esac
  s=$((s + 1))
done
