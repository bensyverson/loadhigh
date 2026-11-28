# Report: the language — MusicBox

Date: 2026-11-27
Game: `musicbox.ldh` + `song.ldh`

The language is pleasant for the shape of this app. Scenes, a script that
waits, top-level state, records and arrays of records, saved vars, `menu`,
`say`, and the sequencer's `Clock`/`Track`/`Part`/`Key`/`Inst` all did what I
needed. The papercuts below are the places where I had to read the
implementation through `--state`, work around a backend difference, or write
outside the documented API to stay inside a frame.

## Papercuts

### 1. A top-level `proc` cannot read a scene field

Tried a natural layout: the parts/tracks/clocks and the drawing procs together,
with the engine as fields of `scene Studio`.

```
proc build_part(v: u8, b: u8) {
  ...
  sequencer.blank(&parts[p])
}
```

Saw:

```
musicbox.ldh:198:20 in proc build_part: error[D-UNKNOWN-NAME]: parts is not declared
  remedy: declare it, or fix the spelling
```

The same for `clk`, `trks`, `insts`, `key`, `prev`, and every field used by a
drawing proc. `ldh help scripts` says a `proc` "writes fields and vars", which
reads as if a proc can see the current scene's fields. It cannot: a top-level
proc has no scene. I had to move the engine state to top-level vars, which then
worked. Later the linter told me some of that state belonged back in the scene
(see #12).

Expected: either a sentence in `ldh help scripts` that a proc sees only
top-level names, or a way to pass the scene as context, or field access spelled
explicitly (`Studio.parts`, which is only legal while Studio is current per
`ldh help scenes`).

### 2. `Clock.tempo` is not BPM

`ldh help std.sequencer` lists:

```
record Clock { tempo: u16 = 0, size: u8 = 0, playing: bool = false, ... }
```

and separately:

```
let TICKS: u16[13]
  Ticks a step, in 256ths: round(59.7275 * 60 / 4 * 256 / bpm) for bpm = 60, 70, ... 180
```

Nothing says how they meet. I set `clk.tempo = 120` and stepped every tick.
`ldh run --state` showed, at 120 ticks:

```
scene_fields.clk.at 7
scene_fields.clk.span 1
scene_fields.clk.step 8
scene_fields.clk.tempo 120
```

and running one tick at a time:

```
tick 1:  at 0  span 1  step 1
tick 2:  at 1  span 1  step 2
...
tick 16: at 15 span 1  step 0
tick 17: at 0  span 1  step 1
```

One step per tick — a 16-step bar in 16 ticks, about four bars a second. That is
not what "tempo 120" should mean.

Then I set `clk.tempo = sequencer.TICKS[6]` (the 120 BPM entry, 1911) and saw:

```
tick 1:  at 0 frac 119 left 6 span 7
tick 8:  at 1 frac 238 left 6 span 7
tick 15: at 2 ...        span 8
```

i.e. about 7.5 ticks per step, as expected for 120 BPM sixteenths.

Conclusion: `Clock.tempo` is the 256ths-per-step value, not a BPM. Expected:
either `tempo` is BPM and the sequencer looks up `TICKS`, or the field is named
`ticks`/`period` and the help says "set it to `TICKS[bpm_index]`". This cost me
the most time of any single item in the run.

### 3. `Clock.at` and `Clock.step` are not documented

With a correctly set tempo, `clk.at` is the current step in the bar and
`clk.step` appears to be the *next* step (`at + 1`, wrapping at 16). I inferred
this from `--state`:

```
tick 1:  at 0  step 1
tick 2:  at 1  step 2
...
tick 16: at 15 step 0
```

`span`, `left`, `frac`, `fresh` and `size` are likewise undocumented. I used
`clk.at != lastAt` to detect a new step, `clk.at == 0 && lastAt != 0` to detect
a bar wrap, and `size = 16` to make a bar. It works, but a worked example of a
two-bar song would have saved the experiment. The help's type listing is a
reference, not a tutorial.

### 4. `text <text variable> at` draws on the interpreter and not on the ROM

This was the only real interpreter/ROM divergence. The game had:

```
proc draw_hud() {
  text "MUSIC BOX" at (0, 0)
  let sn = scale_name(scale)
  text sn at (10, 0)
  ...
}
```

and

```
let nn = note_name(key, low, p, voice)
text nn at (8, 12) on bg
```

with `scale_name`/`note_name` returning `text` (a template such as
`"{nm}{oct}"`, or a literal in an `if`).

`ldh test . --on both` reported:

```
T2 diverged "A writes a note"
  rom: at tick 2, the tile data of map cell $9C0A (tile 0) is $88 88 D8 D8
  A8 A8 A8 A8 88 88 88 88 88 88 00 00 on the interpreter and $00 00 00 00 00
  00 00 00 00 00 00 00 00 00 00 00 00 on the ROM
```

The interpreter shot had `MUSIC BOX MAJOR` and `STEP 00 NOTE A 5`; the ROM shot
had the same layout with "MAJOR" and the note name missing. Static literals
(`text "MAJOR" at ...`) and numeric templates (`text "NOTES {count:2}" at ...`)
drew correctly on both. Only the `text` value held in a local/returned from a
`fn` failed on the ROM.

`ldh help text` explicitly promises this pattern works:

> A text in a local or parameter is copied as the glyphs it shows when stored,
> so `fn greet(n: text) -> text { return "HI {n}" }` works.

It does on the interpreter. On the ROM it is silently blank (no warning, no
error), which is the worst failure mode. Workaround: I replaced both with
static branches (`if scale == 0 { text "MAJOR" ... }`, a `draw_pitch` with one
`text` per letter) and the shots now match. This should be fixed in the backend
or refused by `check` on `target: dmg`; silently dropping text is a trap.

### 5. Every `text ... at` goes to the fixed layer when the scene has a HUD

With `hud top 2`, my first grid draws (rows 3-10) produced:

```
text at row 3 is on the fixed layer, outside the rows scene Studio declares
(rows 0 to 1), so it never shows
  remedy: declare row 3 in the HUD's overlay, hud top 2 overlay 3,
  or draw the text on bg
```

`ldh help text` does say "Text goes to the fixed layer when the scene has one
(hud, messages), else to the background", so this is documented. Still, the
default is surprising for rows outside the declared HUD; I had to add `on bg`
to every grid, info and help draw. The diagnostic and remedy are excellent.
The same applies to `messages`: `center` is the exception (it always draws on
the background), which the help also says.

### 6. A fixed-layer template hole is expensive enough to blow a strike tick

`ldh measure` attributed a large share of an over-frame tick to
`textfixed.asm:42 fixed hole` (~1.5k M-cycles for a `text "STEP {clk.at:02}"`
draw) and `queue.asm` (12 calls). Drawing the step number, the playhead and the
bar letter on the same tick that four `sequencer.perform` calls struck notes
pushed a 13k tick to 19.3k. Deferring those small draws to the next mid-step
tick removed the overruns.

The cost model in `ldh help hardware` talks about 170 bytes of background
writes (`n + 5`), but not about the M-cycle cost of a fixed-hole template. A
line in the help ("a fixed hole costs about X M-cycles; a step counter every
step is not free") would make this obvious before measuring. The byte budget
alone does not predict it: 20 bytes was enough to matter.

### 7. `sequencer.put` cannot be used in a hot edit tick

The documented ways to write a note are `put`, `clear`, `repitch`, `resize`,
`tap`. The first edit design used `put` on every A press. `ldh measure` showed
`sequencer.cover` at 3,644 own / 9,645 inclusive and `div_u8.asm:1 byte
division` at 6,253 for 50 calls, all from one `put` (plus `save`). That tick
was 31,310 M-cycles (178.3%) against 17,556.

The `Part.steps: Step[16]` fields are public and writable, so I wrote
`parts[pn].steps[s].note = p + 1` and `.len = 1` directly, and used `blank` +
direct fields in `build_part` (on the exempt scene-start tick). That is
outside the documented note API. It works, but it bypasses `room`/`cover`
clamping: I had to choose a fixed one-step note length so overlaps cannot
happen. A music app that wanted legato would have to reproduce that logic or
pay the cost.

Expected: a `put` that does not run ~50 byte divisions for a 16-step part, or a
documented note that `Step` may be written directly when the caller owns the
part, or a `put_fast` for the common "one step, length 1" case.

### 8. A bar is at most 16 steps; chaining is manual

`sequencer.bar(size)` says "1 to 16, and 0 is 16", so a 32-step song is two
Parts and switching them by hand. I used `clk.at` wrapping to 0 to toggle
`playBar` and passed `parts[v * 2 + playBar]` to `perform`. It works and I
tested it (`T8`), but there is no `Chain`/`Song` type and no worked example of
two bars in `ldh help std.sequencer`. I expected either a `size` up to 32 (with
a 32-step Part) or a short chaining example.

### 9. `else` on a new line is an error, not a formatting choice

Tried:

```
if p == 1 { text "SNARE" ... }
else if p == 2 { ... }
```

Saw:

```
musicbox.ldh:266:7: error[D-ELSE-ON-NEW-LINE]: else must share a line with the } before it
  remedy: write } else { on one line (ldh fix joins them)
```

`ldh fix` did join them. Clear, but an unusual thing to make an error; Rust and
Go both allow the newline, and the formatter could just join it. As an error it
interrupts a compile for style.

### 10. `on` is a reserved word and `i` shadowing is an error

Two ordinary-looking names:

```
let on = is_on(idx)
```

→ `error[D-RESERVED-NAME]: on is a reserved word` (it is in the long list in
`ldh help scripts`, easy to miss). Renamed to `lit`.

```
for i in 0..128 { ... }   // inside a branch that already had a loop i
```

→ `error[D-SHADOWS-LOCAL]: local i hides the outer local i`, with suggestion
`i → i2`. I renamed it. Both messages are clear; the `on` one is just a papercut
of the event syntax. (`on` is central to `on press`, so I would not change it.)

### 11. `check` on one file of a multi-file game does not see its siblings

Covered in `report-cli.md`; from the language side, the names are shared when
the folder is the unit, but not when a file is. A game that is split for the
400-line lint threshold is therefore awkward to check one file at a time. The
lint itself says "split it into modules by topic and use them"; the README says
"`use FILE` is no use". These two statements pull in opposite directions.
Splitting into `.ldh` files in one folder works (`check .`), but the lint's
word "use" is misleading.

### 12. The linter's `L-VAR-RESET-IN-SCENE` advice can conflict with proc scope

Before I moved the scene-only fields, `ldh lint` said:

```
song.ldh:24:1: lint[L-VAR-RESET-IN-SCENE]: var started is set at scene Studio's start and read only in Studio
  remedy: make it a field of scene Studio, which starts at its default each time Studio does
  suggestion: song.ldh:24 delete var started: bool = false\n; musicbox.ldh:49:1 insert   started: bool = false\n
```

This is good advice for `started`, `lastAt`, `head` and `stepDirty` (their only
readers are in the scene), and moving them cleared the lint. But the same
advice would be wrong for `playBar`, `saveWait`, `pvWait`, `redrawWait` and
`oldVoice`/`oldCursor`: top-level procs read those, and moving them into the
scene would produce the `D-UNKNOWN-NAME` of #1. The linter knows the readers
are "only in Studio" but not that a proc cannot see a field; a note in the
remedy, or a pass that recognizes a proc's reach, would prevent a loop.

### 13. No cheap way to draw a row of changing glyphs

A step grid wants 16 cells that change independently. Strings are literals and
templates, never built at run time, so the only way is 16 `text` calls (or, as
I did, draw a full row of dots once and redraw only changed cells). That works
because the grid starts empty and edits change one cell; a row that changed
many cells in one tick would need 16 draws (96 bytes and many cycles). A
`text` from a `u8` array of glyphs, or a way to fill a row from a byte buffer,
would suit a sequencer. This is a request, not a blocker.

### 14. Bitwise operators are not documented

`ldh help numbers` lists `+ - * / %`, shifts (`>>`), comparisons and fixed-point
operations, but not `&`, `|`, `^`. I packed the note byte with arithmetic
(`p + 1 + 128`, and decoded with `% 128` and `>= 128`) so I would not depend on
an operator whose support I could not confirm. If bitwise operators exist,
documenting them would make packed data natural; if they do not, arithmetic is
a fine fallback.

### 15. `save` of an array works; the cost is real

`var cell: u8[128] saved` saved and restored correctly on both machines
(`T6`). The measured cost of the 131-byte record was about 4.5k M-cycles
(2,399 + 2,109 in the profile), so I defer it to a quiet tick. `ldh help
saving`'s "about 2,900 with one small var" is a good guide; the per-byte cost is
roughly 12 cycles. No complaint, just a confirmation.

## What I deliberately left out

- Notes are one step long (16th notes). The language's `put`/`room` supports
  longer notes, but the hot path uses direct `Step` writes (#7). Making note
  length editable would need a second editor mode (hold a note while moving)
  and the `hold`/`lift`/`tap` procs; I chose a simple toggle so the whole app
  stays within the frame and the tests stay deterministic.
- No `Trick` (arp/echo/swing/bend/sync), no `Part.timbre` editing, no per-voice
  instrument editor. The sequencer exposes them; the app uses defaults so the
  screen has room for the grid. The four voices are lead, harmony, bass and
  drums with fixed registers (`low` 36/24/12/default) and one-step notes.
- No noise beyond the four voices, no song assets (`.uge`/`.song`). The app is
  a runtime sequencer only, which is what `std.sequencer` is for.
- One save slot, no slot picker. `save_slots: 1`; the title auto-restores.
- No undo/redo. `std.grid`'s `ring` could hold an undo log; I did not use it.
- The playhead is one tick late by design (deferred draw), and the step number
  likewise; at 60 fps this is invisible.

## Requests, in priority order

1. Document `Clock.tempo` (or make it BPM) and `Clock.at`/`step`/`span`; add a
   two-bar chaining example.
2. Fix `text <text variable> at` on the ROM (or reject it in `check` with a
   diagnostic); it is silent data loss today.
3. Document that a top-level `proc` cannot see scene fields, and make the
   `L-VAR-RESET-IN-SCENE` lint aware of it.
4. Say in `ldh help hardware`/`std.sequencer` that a fixed template hole is a
   measurable cost, and give a rough figure. A byte budget is not enough.
5. Make `put` cheaper for the one-step case, or bless direct `Step` writes for
   a caller-owned Part.
6. A `check FILE` that includes its folder's siblings (or a diagnostic naming
   the folder).
7. A way to build a line of glyphs from an array, or a cheap 16-cell update.
8. `ldh measure --profile TICK` / `--top N` so an in-frame tick can be
   inspected without making it overrun.
9. `--scene` on `ldh run --on rom --shot` (for screenshots of a menu or editor).
10. A `// lint: allow CODE` comment, for the rare correct exception.
