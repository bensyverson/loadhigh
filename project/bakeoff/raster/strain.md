# Game 9 (raster effects): where each notation strained

Four versions of section 9, written from the primers only: [raster.tick](raster.tick), [raster.rules](raster.rules), [raster.ts](raster.ts), [raster.c](raster.c). Hardware facts are from Pan Docs ▸ Rendering, ▸ STAT, ▸ Interrupts and ▸ Scrolling (gbdev.io/pandocs, read 2026-11-07). One figure, HALT wake-up latency (about 1 M-cycle), is from memory: Pan Docs ▸ halt doesn't give it. It doesn't change any conclusion, because the budget below already allows 5 M for the instruction in flight.

**Bottom line.** No primer gives any way to run code at a scanline. common.md lists `reg.scx` as writable but says "how code runs at a given scanline is the notation's business", and none of the three notation primers takes that up. So all three high-level versions say `CANNOT` for Q3/Q4 and use the same escape hatch. Each notation computes a 144-entry table per frame, one SCX value per line, and a 20-line asm module plays the table out in HBlank. C needs the same escape hatch: a C interrupt handler starts too late.

## Resolutions (spec gaps, resolved identically in all four files)

| gap | resolution |
|---|---|
| "Below screen line 96" | lines 96–143 ripple; 0–95 are still |
| `2 × sin(...)` is fx; scroll is whole pixels | truncate toward zero (common.md's integer rule), then wrap mod 256. Values per phase: 0,0,0,1,1,1,1,1,2,1,… |
| sign of "scroll = offset" | SCX = offset mod 256, so Q2's "scroll equals offset(120)" is a register value: curve +3 → 60, curve −2 → 216 (−40) |
| `/256` on negatives | toward zero (−40), not floor (−41). Any `>> 8` implementation fails Q2 on left curves |
| "1/4 the road's curve drift" | drift = curve × speed / 8 px/f (the car's), sky += drift / 4 per frame. Sign: + curve moves the car left and slides the mountains left (SCX up) |
| road edges | invented art fact: road half-width 48 px at line 136 (the car's middle row); on road ⇔ \|car center − (80 − offset(136))\| ≤ 48 |
| rival perspective | invented: bottom edge at line 48 + 1920 / (ahead + 20), which is 144 at 0 ahead, 96 at 20 and 72 at 60; x at the road center on that line |
| rival start, visibility | they start 30 and 70 ahead; "ahead" is (rival − player) mod 1000; not drawn at ≥ 300 ahead |
| car limits | x clamped to 0..128; Left/Right add ±1 px/f before the drift |
| "lap time" vs "total time" | status bar shows the current lap's time; FINISH shows the total; both saturate at 9'59"98 so the minute stays one digit (Q1) |
| 0.05 and 0.02 aren't fx | written as 13/256 and 5/256 exactly (`0.05078125`, `0.01953125`) |
| order within a frame | curve at current distance → throttle → off-road cap → steer + drift → advance → lap check |
| curve changes | a step at each segment boundary, as written (no easing) |
| when a table shows | the table built from frame N's state is shown during frame N+1 (double-buffered) |
| status bar | background rows 0–1 in an SCX = 0 band, not `hud(top, 2)`, because the escape hatch owns the STAT interrupt and the runtime's hud split would need it too |
| FINISH | written into the status bar rows. Text on rows 6–17 would be scrolled by the road's per-line offsets |

## Feasibility on hardware

- **Q3 is barely feasible, and only in asm.** HBlank is 87–204 dots (Pan Docs ▸ Rendering: mode 3 is 172–289 dots; each object adds 6–11, SCX % 8 adds up to 7). A line with 10 objects can leave just 87 dots, about 21 M-cycles. Interrupt entry costs 5 M for dispatch plus up to 5 M for the instruction in flight. A handler that does `push af; ldh a,[hNext]; ldh [rSCX],a` lands its write at about 20 M (80 dots), but only if those three instructions sit *in the STAT vector itself*: the vector's 8 bytes at $48 hold exactly them plus a `jp`. Putting a `jp` first, as GBDK's `ISR_VECTOR` does, makes it 24 M (96 dots), which misses on 10-object lines. A C handler behind GBDK's `add_LCD` dispatcher starts around 40–60 M (my estimate from reading GBDK's crt0, not measured). This race can produce 10-object lines: the car is 4 objects in 8×16 mode, a near rival is 4 more, so 12 objects compete for 10 slots on lines 128–143.
- **Q3's wording is stricter than the hardware.** SCX's fine bits are read at the start of mode 3 (Pan Docs ▸ Scrolling), so a write that slips into the *next line's mode 2* doesn't tear anything. The real criterion is "no SCX write during mode 3". As written, Q3 fails runs that look perfect.
- **Per-line values must be precomputed.** The title's values could be computed inside the interrupt (`wave[(LY+1+t) & 31]` costs about 4 M more), but the road's could not. `curve × (line−48)² / 256` costs one 16-bit multiply per line; the SM83 has no MUL, and SDCC's multiply runs well over 100 M, so 96 lines come to roughly 14k M (estimate). That's most of a 17,556 M frame, when the per-line handler already takes 52 M × 144 = 7,488 M (43%). The road lines depend only on `curve`, which takes three values, so every version rebuilds them when `curve` changes. A compiler could instead store three 96-byte ROM tables.
- **Tables need double buffering.** If the frame logic rewrites the table while the interrupt is reading it, one frame can show half the old values and half the new ones, which breaks Q2 and Q4 ("in every frame"). The escape hatch swaps pages in VBlank, and only if the copy finished (`hReady`).
- **DMG STAT-write quirk** (Pan Docs ▸ STAT): writing STAT can raise a spurious STAT interrupt. That interrupt would write line 1's value onto line 0, so the module writes STAT once, inside VBlank, and clears IF.STAT before returning.
- **Global constraints the escape hatch needs:** nothing may hold IME=0 during lines 0–143 (no `di` sections, no other interrupt handlers), and the runtime's VBlank work must return before line 0's HBlank, about 1,200 M.
- **Q5 is deterministic, but sensitive to literal rounding.** With Up held and no steering, 0.05 rounded to 13/256 gives **2070 frames (0'34"50)**; truncated to 12/256 it gives **2084 frames (0'34"73)**. The car is off the road for 1,534 of those 2,070 frames, so Q5 mostly measures the off-road cap. Tool: the sim in the appendix (`python3 -I q5.py`).
- **Likely spec error: the road bends at the wrong end.** offset is 0 at the horizon (line 48) and largest at the bottom: 90 px at the car's line on curve +3. So the near road swings out from under the car and the far road stays put, which is the opposite of usual pseudo-3D. With step curves, the near road jumps 90 px in one frame at each segment boundary. It's implemented as written. `(143 − line)²` would anchor the road at the car instead.

## Per notation

### Tick ([raster.tick](raster.tick))

1. **INVENTED (5):** `image name WxH`; `extern "file"` with `fn` / `isr stat =` / `vblank first =`; const table of records plus `for s in TRACK:`; array type `u8[144]`; `int(x)`. **CANNOT (1):** Q3, Q4 and Q2's per-line delivery. Time moves only at `await`, in whole frames.
2. **Strain.** The table is the giveaway. `for l in WATER_TOP..LINES: scx[l] = …` followed by `raster_present(scx)` is a hand-built frame buffer in a language whose whole point is that time is implicit. The one-frame display latency appears nowhere in the code. `Rival`'s `every frame:` reads `dist` and `curve` correctly only because scenes run before actors (the primer's order rule). Nothing in the file shows that dependency. `for a..b` doesn't say whether `b` is included; I read it as exclusive.
3. **Strongest.** The race's control flow: `while lap < LAPS: … yield`, then `text("FINISH")`, `await Start`, `goto Title` reads exactly like the spec. The title is 9 lines.
4. **Confidence: 3/5.** Frame logic is unambiguous. `extern`, array semantics, range exclusivity and fx→int conversion are not.

### Rules ([raster.rules](raster.rules))

1. **INVENTED (5):** `image`; `extern "file" { … }`; array type `u8[144]`; range binding `line L in a..b` (inclusive; fires once per value, like `Ball b`); `int(x)`. **CANNOT (1):** same as Tick. There is no scanline trigger.
2. **Strain.** No tables and no functions. The spec's segment table turns into `END1..END4` and a 5-way ternary (`curve = dist < END1 ? 0 : dist < END2 ? -2 : …`), so editing one segment length means editing several constants. `offset()` appears four times in three shapes (`curve * CAR_D2 / 256`, and `(r.yb - 49)` three times for the rivals). Correctness depends on line order: the `curve != road_curve, line L in 48..143` rule must come before the `road_curve = curve` rule, and only file order enforces that.
3. **Strongest.** The per-line binding. `Title: frame, line L in 96..143 => scx[L] = … sin(L + t, 32) …` is the closest of the four to the spec's sentence, because Rules already means "fire once per binding". Bands are separate rules over separate line ranges. This is the strongest hint for the construct below.
4. **Confidence: 3/5.** Open questions: whether `frame` rules fire on the `enter` frame, whether `Race:` rules fire in the same pass that sets `scene = Race`, and how pos compares with ints in a ternary.

### Elm-TS ([raster.ts](raster.ts))

1. **INVENTED (5):** asm module import plus `isr: {stat, vblankFirst}` in `game()`; `FixedArray<T, N>`; `images` / `v.image`; `pad(n, w)`; `Math.trunc` in the subset. **CANNOT (1):** same, since `view` describes one screen per frame.
2. **Strain.** The arithmetic isn't TypeScript's. In real TS, `/` gives fractions and fx products don't round to 1/256, so a plain-TS reference run gets Q2 wrong (60.75, not 60) and drifts on Q5. I wrapped every integer result in `Math.trunc` (ten call sites). The fx products (`curve * speed / 8`) still silently depend on the subset's rounding. The table is derived screen state, but it lives in the *model*: `view` can't keep the curve cache. `rasterPresent(m.scx)` is a side effect inside a "pure" view. `clock()` builds a string, so the no-runtime-strings rule forces it to be inlined.
3. **Strongest.** The semantics fit. "Line L shows f(L, model)" *is* a view, and view's timing (after update, describing the next screen) is exactly the one-frame latch the escape hatch implements. TRACK stays a table, and `offset`/`curveAt` are ordinary functions.
4. **Confidence: 3/5.** The subset's numeric rules carry everything, and the primer doesn't state them.

### C ([raster.c](raster.c))

1. **INVENTED (0).** **CANNOT (1):** Q3 in C proper. The escape hatch is in the file: 8 bytes at `__at(0x48)` plus a `__naked` asm tail. It depends on a crt0 that leaves $48 to the program.
2. **Strain.** About 70 of its ~250 lines are raster plumbing unrelated to the game: page swap, ready flag, IF clear, HRAM `__sfr __at`, WRAM pages at `__at(0xD000)`. The idiomatic GBDK paths (`add_LCD`, `ISR_VECTOR`) are both *too slow* for the worst-case line. `FX(0.05)` truncates to 12/256 and silently changes Q5. `(int16_t)(c * (d * d)) / 256` is correct only because SDCC's `int` is 16 bits and |curve| ≤ 3.
3. **Strongest.** It's the only file where Q3 is actually met by code written in it, and every cycle is counted where it's spent.
4. **Confidence: 4/5.** It would build with GBDK given the vector arrangement. Unchecked details: the asm symbol spelling, `%02u` in GBDK's `sprintf`, and reserving $D000–$D1FF from the linker.

The `INVENTED (proposal only)` comments at the end of each high-level file preview the construct below. They aren't counted above.

## Focus: where the boundary is

**What a high-level notation should say** is *what each line shows*, never *when to write it*: "while line L is drawn, register R holds f(L, s)". Here f is pure, and s is the game state latched at the end of a frame's logic and shown on the next frame. Bands are just ranges of L where f doesn't depend on L. All of Q1–Q4 fit that sentence:

- Q1 is a constant band.
- Q2 and the sky are bands over `curve` and `sky`.
- Q4 is a band over `t`.
- Q3 is the compiler's obligation, not the author's.

**What must stay hand-timed, or be refused:**

- writes that must land *within* a line (mode 3: mid-line palette or raster-bar tricks, SCY bitplane desync on pre-CGB-D)
- effects keyed to cycles rather than lines
- per-line logic that reads hardware back (LY/STAT polling, feedback between lines)
- more writes per line than the worst-case HBlank allows. One write is guaranteed on a 10-object line; about four fit on a sprite-free line (HBlank ≥ 197 dots).

The compiler must report that last one rather than silently tear.

**What the compiler owns:** the STAT vector (merging its own `hud()` split with the author's bands); which mechanism to use (an LYC interrupt at each band boundary for constant bands, the HBlank table player for per-line bands); where to evaluate f (ROM tables when f depends only on a small-domain variable, like `curve` ∈ {−2, 0, 3}; otherwise a per-frame back buffer); double buffering; the DMG STAT quirk; and a budget report (CPU %, worst-case write time per band, the number of objects per line that breaks the guarantee).

**Proposed construct, the smallest that covers Q1–Q4:**

```
raster scx:                         # one block per register (scx scy wx wy bgp)
  lines 0..15:   0                  # constant band  -> LYC split
  lines 16..47:  int(sky)           # constant band, state-dependent
  lines 48..143: curve * (line - 48) * (line - 48) / 256   # per-line -> HBlank table
```

It means: for every frame after this frame's logic, line L's register equals the expression, with `line` bound to L and state read as of the end of logic. Lines outside every band keep the register's frame value. Each notation would spell it in its own way: as Tick/Rules declarations (Rules can reuse its range binding: `raster scx: Race: line L in 48..143 => …`) and as `v.raster("scx", from, to, line => …)` in Elm-TS's view, where the arrow function doesn't escape and is compiled to a table. `hud(top, rows)` then becomes sugar for a WY/LCDC band.

**Next such effect: Elm-TS, with `v.raster`.** A per-line register table is a function of the model describing the screen. That is what `view` already means, and view's timing is the one-frame latch the hardware needs. Elm-TS also keeps tables and helper functions, which Rules lacks, and keeps the latch out of the script flow, where Tick would hide it. Two conditions: its numeric semantics (integer `/`, fx rounding, literal rounding) must be written down first, and until the construct exists, C is the only notation in which the effect lives in the file.

## Appendix: Q5 sim

Reproduces the Q5 figures above: `python3 -I q5.py` (Up held, no steering; all values in 1/256 units with C-style truncation).

```python
def tdiv(a,b): q=abs(a)//abs(b); return q if (a>=0)==(b>=0) else -q
def run(accel, coast):
    SEG=[(300,0),(200,-2),(150,0),(250,3),(100,0)]; LAP=1000*256
    def curve_at(d):
        e=0
        for n,c in SEG:
            e+=n*256
            if d<e: return c
    def off(line,c): return tdiv(c*(line-48)**2,256)
    spd=0; d=0; lap=0; x=64*256; frames=0; offroad=0
    while True:
        c=curve_at(d)
        spd=min(spd+accel,4*256)
        if abs((x>>8)+16-(80-off(136,c)))>48: spd=min(spd,256); offroad+=1
        x+=-tdiv(c*spd,8); x=max(0,min(128*256,x))
        d+=spd; frames+=1
        if d>=LAP: d-=LAP; lap+=1
        if lap==3: return frames, offroad
for a in (12,13):
    f,o=run(a,5); print(a, f, f"{f//3600}'{f//60%60:02}\"{(f%60)*100//60:02}", o)
```
