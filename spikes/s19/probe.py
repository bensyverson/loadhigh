"""Writes spikes/s19/bake.ldh: the S18 bake loop, in LoadHigh, driven by a scene.

Run: python3 -B -I spikes/s19/probe.py

The question this answers is the leaf's: how do compiled LoadHigh cycles compare
with S18's hand-written routine, for the same work? The program is S18's loop
shape in LoadHigh: a 256-entry i8 sine table, a 1,276-entry u16 quarter-square
table, two 16-bit phase accumulators a voice, the quarter-square multiply, two
ADSR ramps a voice with `amp = level^2 >> 8` and `idx2 = ((idx*level)>>8)*2`,
the quantizer and the two-levels-a-byte packing.

`voices` and `ctrl` are top-level vars so one ROM can be measured at 1 or 2
voices and Ctrl 1, 8 or 16 by `gbcli poke`, as S18's RunCase/RunCtrl were
patched. A task renders a slice of SLICE samples and then waits, so a span
measured through the loop body never crosses the wait. The envelope's step
and remainder are the ones for Ctrl 8 (`ramp`); a real bake computes them once
a phase from `ctrl`, as S18 does, so at Ctrl 1 and 16 the ramp is a
constant-cost stand-in.
"""

import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))

SLICE = int(os.environ.get("S19_SLICE", "64"))   # samples a tick; the span is measured inside it
CAR = 2143       # the lead's C4 carrier step (65536 * 261.63 / 8000)
MOD = 2143
CTRL = 8         # the Ctrl the ramp's step and remainder are computed for
ATTACK = 1920    # the pad's amplitude attack at the production stretch 0.4

PREAMBLE = """
// The model's envelope phases; the probe steps a ramp and does not enter
// decay, sustain or release (see the finding).
enum Phase { attack, decay, sustain, release, done }

var buf: u8[2700]           // the packed 4-bit levels, two a byte
var pend: u8 = 255          // the high nibble waiting for its byte, or 255
var ptr: u8 = 0             // the next byte of buf (the backend takes a one-byte index)
var voices: u8 = 2          // 1 or 2, S18's RunCase's voice count
var ctrl: u8 = 8            // samples between envelope steps, S18's RunCtrl

// A simple 1-D table past 256 entries cannot take a u16 index (a backend
// refusal), but a chain into a 2-D array can, so the quarter-square table is
// 5 rows of 256 indexed `QUAD[q >> 8][q & 255]`.  `q` is `x + 638`, 0..1275.
fn square_at(x: i16) -> i16 {
  let q = (x + 638) as u16
  return QUAD[q >> 8][q & 255] as i16
}

// a*b mod 65536 through the quarter-square table, as S18's MulQS.
fn product(a: i16, b: u16) -> i16 {
  let bb = b as i16
  return square_at(a + bb) -% square_at(a - bb)
}
"""

VOICE_VARS = """
// Voice {v}: the two phases, the steps, the modulator's index, and the two
// derived levels, then two envelopes' ramp state (level, remainder, step,
// remainder step, phase length).
var cp{v}: u16 = 0
var mp{v}: u16 = 0
var car{v}: u16 = {car}
var mod{v}: u16 = {mod}
var idx{v}: u8 = 128
var idx2_{v}: u16 = 300
var amp_{v}: u8 = 200
var alv{v}: u8 = 0
var aac{v}: u16 = 0
var ap{v}: u16 = {ap}
var ar{v}: u16 = {ar}
var ad{v}: u16 = {atk}
var ilv{v}: u8 = 0
var iac{v}: u16 = 0
var ip{v}: u16 = {ip}
var ir{v}: u16 = {ir}
var id{v}: u16 = {iatk}
"""

VOICE_FN = """
// One sample of voice {v}: m = Sine[hi(mp)]; the modulator pushes the carrier
// by m*idx2; c = Sine[hi(p)]; the sample is c*amp >> 8. S18's VOICE_SAMPLE.
proc voice{v}() -> i16 {{
  let m = SINE[(mp{v} >> 8) as u8] as i16
  let p = cp{v} +% (product(m, idx2_{v}) as! u16)
  let c = SINE[(p >> 8) as u8] as i16
  cp{v} +%= car{v}
  mp{v} +%= mod{v}
  return product(c, amp_{v} as u16) >> 8
}}

// Voice {v}'s envelope step: S18's RAMP for each of the amplitude and index
// envelopes, then amp = level*level >> 8 and idx2 = ((index*level)>>8)*2
// (`<< 1`: `* 2` lowers to a 16-bit multiply; see the finding).
proc env{v}() {{
  aac{v} += ar{v}
  if aac{v} >= ad{v} {{
    aac{v} -= ad{v}
    alv{v} +%= (ap{v} + 1) as u8
  }} else {{
    alv{v} +%= ap{v} as u8
  }}
  amp_{v} = (product(alv{v} as i16, alv{v} as u16) >> 8) as! u8
  iac{v} += ir{v}
  if iac{v} >= id{v} {{
    iac{v} -= id{v}
    ilv{v} +%= (ip{v} + 1) as u8
  }} else {{
    ilv{v} +%= ip{v} as u8
  }}
  idx2_{v} = (((product(idx{v} as i16, ilv{v} as u16) >> 8) as! u16) << 1)
}}
"""

TAIL = """
// (v + 136) >> 4, clamped to 15, as S18's quantizer (the model's
// quantize(signal, "round")).
fn quantlev(v: i16) -> u8 {{
  let q = (v + 136) >> 4
  if q > 15 {{ return 15 }}
  if q < 0 {{ return 0 }}
  return q as u8
}}

// Two 4-bit levels a byte, high nibble first (S18's pack).
proc put(x: u8) {{
  if pend == 255 {{
    pend = x << 4
  }} else {{
    buf[ptr] = pend | x
    ptr +%= 1
    pend = 255
  }}
}}

// A slice of {slice} samples, then one tick's wait: a tick is {slice} samples,
// and a span through the loop body never crosses the wait.
task bake() {{
  var n: u16 = 0
  while n < {slice} max {slice} {{
    var s = voice0()
    if voices == 2 {{
      let t = voice1()
      s = (s +% t) >> 1
    }}
    put(quantlev(s))
    if n & ((ctrl as u16) - 1) == 0 {{
      env0()
      if voices == 2 {{ env1() }}
    }}
    n += 1
  }}
  wait 1
}}

scene Render {{
  loop {{ await bake() }}
}}

start Render
"""


def ramp(length: int) -> tuple[int, int]:
    """S18's SETUP_ATTACK step and remainder: p = M/D, r = M mod D, M = 255*Ctrl."""
    m = 255 * CTRL
    return m // length, m % length


def table_lines(name: str, ty: str, values: list[int]) -> list[str]:
    lines = [f"let {name}: {ty} = ["]
    for i in range(0, len(values), 16):
        lines.append("  " + ", ".join(str(v) for v in values[i : i + 16]) + ",")
    lines.append("]")
    return lines


def quad_lines(name: str, values: list[int]) -> list[str]:
    """A 1-D table as rows of 256, so a u16 index can reach every entry."""
    rows = [values[i : i + 256] for i in range(0, len(values), 256)]
    lines = [f"let {name}: u16[{len(rows)}][256] = ["]
    for row in rows:
        row = row + [0] * (256 - len(row))
        lines.append("  [")
        for i in range(0, 256, 16):
            lines.append("    " + ", ".join(str(v) for v in row[i : i + 16]) + ",")
        lines.append("  ],")
    lines.append("]")
    return lines


def main() -> int:
    sine = [round(127 * math.sin(2 * math.pi * i / 256)) for i in range(256)]
    squares = [(x * x // 4) & 0xFFFF for x in range(-638, 638)]
    ap, ar = ramp(ATTACK)
    lines = [
        "// S19 probe: the S18 bake loop in compiled LoadHigh, driven by a scene.",
        "// Generated by probe.py; edit that, not this.",
        "",
        "game Bake { target: dmg, edition: 1 }",
        "",
    ]
    lines += table_lines("SINE", "i8[256]", sine)
    lines.append("")
    lines += quad_lines("QUAD", squares)
    src = "\n".join(lines) + "\n" + PREAMBLE
    for v in range(2):
        src += VOICE_VARS.format(
            v=v, car=CAR, mod=MOD, ap=ap, ar=ar, atk=ATTACK, ip=ap, ir=ar, iatk=ATTACK
        )
    for v in range(2):
        src += VOICE_FN.format(v=v)
    src += TAIL.format(slice=SLICE)

    path = os.path.join(HERE, "bake.ldh")
    with open(path, "w") as f:
        f.write(src)
    print(f"wrote {path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
