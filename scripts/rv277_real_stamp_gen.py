"""Review probe (rv277): a random stamp program over the platformer's real
sprite art, ending in a hash of the canvas, for `ldh test --on both`.
Usage: rv277_real_stamp_gen.py SEED [EXPECTED_HASH]"""
import random
import sys

seed = int(sys.argv[1])
want = sys.argv[2] if len(sys.argv) > 2 else "0"
r = random.Random(seed)
cw = r.choice([24, 40, 64, 72, 80])
ch = r.choice([24, 40, 64, 48])
st = []
for _ in range(14):
    sp, fr = r.choice([("hero", 6), ("walker", 3)])
    f = r.randrange(fr)
    x = r.choice([r.randrange(0, cw + 3), 250 + r.randrange(6), r.randrange(0, 5)])
    y = r.choice([r.randrange(0, ch + 3), 250 + r.randrange(6), r.randrange(0, 5)])
    st.append(f"  stamp(pad, {sp}, {f}, {x}, {y})")
body = "\n".join(st)
print(f"""game G {{ target: dmg, edition: 1 }}
canvas pad {cw}x{ch}
sprite hero 16x16 (idle, run1, run2, jump, fall, slain) {{
  run: [run1, run2] every 8
}}
sprite walker 16x16 (walk1, walk2, flat) {{
  walk: [walk1, walk2] every 8
}}
var h: u16 = 0
scene S {{
  fill(pad, {r.randrange(4)})
{body}
  for yy in 0..{ch} {{
    for xx in 0..{cw} {{
      h = (h * 7 + (ink_at(pad, xx, yy) as u16) + 1) % 4099
    }}
    wait 1
  }}
  loop {{ yield }}
}}
start S
test T "hash" {{
  tick 400
  expect h == {want}
}}
""")
