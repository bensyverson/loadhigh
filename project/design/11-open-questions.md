# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). This file lists only what is open: new questions go here with options and a recommendation, and a question once ruled, decided, settled or withdrawn moves whole to [11-answered-questions.md](11-answered-questions.md), its ruling recorded in the [rulings doc](../2026-11-07-rulings-design-review.md). Numbers are shared between the two files and never reused. `python3 -I scripts/question_refs.py` checks the numbers and the links into both files.

## Open

### 925. How does `ldh test --on rom` judge a test that reads an element of an array? (found 2026-11-20, leaf `h22o4w`) — ruled 2026-11-20

> **Ruled 2026-11-20** ([rulings ▸ Hundred-eighteenth round](../2026-11-07-rulings-design-review.md)): (a), array leaves traced where the layout places some; an unplaced element read refused by name.

The music app's M6 reads `sequencer.sounding(tracks[0])`, an element of `var tracks: sequencer.Track[4]`, and is skipped on the ROM side ("an element of var tracks, which the trace does not carry"); Stage 4's gate wants every reference program's tests on both. [Question 247](11-answered-questions.md) was ruled (a) (rulings ▸ Forty-eighth round 16): the trace gains `name[i]` array leaves "when a program the oracle runs first stores one", and the music app is that program; but 06 ▸ Data layout (Revision 750) and 06 ▸ Trace format still say the record has no form for an array, and nothing traces one: ldh-interp trace.rs ▸ `flatten` leaves arrays out, and ldh-lower composite.rs marks every array leaf untraced. **A related hole, found here:** ldh-interp rom_reads.rs refuses an element read only when the array is a var itself (`tracks[0]`, `log[1]`); an element below a var's field (`piece.patterns[0].parts[1].resting`, `piece.lineup[0]`) is admitted, though it is no more traced, so those `expect`s are judged on the interpreter's state alone while the test reports a ROM pass. The music app's M1, M4, M7, M10, M11, M13 and M14 each read such an element (`crates/ldh-interp/tests/it/rom_reads.rs` ▸ `an_element_below_a_vars_field_is_refused`, an ignored red probe); the per-tick comparison of their other state still runs, so a ROM that gets the song wrong is caught only where it shows in a traced field. Options:

- **(a) Apply question 247 (a) whole:** every array leaf traced in every record, `vars.tracks[0].note`, `vars.piece.patterns[0].parts[1].resting` (the lowering's existing leaf paths), on both sides; the layout places each, and a test's write of an element becomes a poke. The oracle then compares the song and the tracks every tick. Costs: the music app's `piece` alone is 1,211 bytes (06 Revision 750), each a `read` of each boundary's request (ldh-oracle plan.rs reads byte by byte), and every `ldh trace` of a program with an array grows, so any frozen trace or golden whose program keeps an array changes.
- **(b) Read an element beside the record**, as `played`, `shown` and a map cell are read (ldh-interp observe.rs): the interpreter hands the companion each element a test's condition reads, with its value, and the ROM side reads its bytes at the address the layout gives for the leaf (listed, but not compared every tick). Cheap, and no record or frozen trace changes; a divergence shows only where a test reads it, not at the tick it began.
- **(c) As built, with the hole closed:** rom_reads.rs refuses every element read, below a field or not, and the gate waits. M1, M4, M7, M10, M11, M13 and M14 become skipped.

**Recommendation: (a)**, as question 247 ruled, gated on the record's shape as `maps` and `stream` already are (`TraceShape::from_layout`: the interpreter traces array leaves only where the layout places some), so `ldh trace` and every frozen trace keep their bytes, and with the boundary's reads batched into a memory range per contiguous run of leaves if the byte reads cost more than the music test's pre-release budget allows; (c)'s refusal for any array the layout does not place either way. Until ruled, as built: M6 is skipped by name, and the hole is a red probe.

### 131. What is an actor's `pal`, and what does it do on the DMG? (found 2026-11-10, leaf `0qr9f8`) — held by Ben on 2026-11-10 until the GBC build

03 lists `pal` among an actor's built-in fields and 09 says "sprites take `pal` per actor", but no part gives its type (`palette`? `palette?`, with `none` for the sheet's own?) or says what a DMG build does with it (OBP0 or OBP1, a shade map as `bg.pal` is, or nothing). 09 Revision 17 says only that it "is not changed by this revision". The help pages leave `pal` unexplained. **Recommendation:** decide with the GBC build; until then say in 03 that `pal` is a `palette?` that edition 1 checks and the DMG ignores. **Update (2026-11-13, Seventy-third round, ballot ▸ Already settled, stale or held):** the type is ruled, `palette?`, where `none` means the sprite's own palette (rulings ▸ Sixty-seventh round 4 (4)), and reading it on a kind with no sprite is an error (Sixty-first round 2); what a DMG build does with it stays held for the GBC build.

### 960. Does a copied text local past 128 glyphs need a refusal by name, and is 129 bytes a copy the right price? (found 2026-11-20, leaf `jhPZgQ`)

The Hundred-fifteenth round ruled that the ROM copies a text local's or parameter's glyphs when a template is stored, "up to 128 glyphs per copied text value", and that "a text that can run longer is refused by name". Built as 04 Revision 1133: the copy is cut before the first piece that would pass 128, which a run can see only past a debug check, since the template then shows more than 128 glyphs and the interpreter stops it (`text_too_long`). Two things the ruling did not weigh: (1) no pass bounds the glyphs a text local or parameter can hold (03 Revision 301: W-TEXT-OVERFLOWS is not built), so "can run longer" is undecidable without one, and refusing every copy whose bound is unknown would refuse `proc greet(name: text) { said = "HI {name}" }`; (2) a text value's size is the program's widest template's copies (06 ▸ text layout), so one such template makes every text place 131 bytes, a `text[20]` 2.6 KB, and a template copying two texts makes every text place 261 bytes, past a page, so any callable with a text parameter is refused ("a callable whose frame passes one page"). Options:

- **(a) The cut stands, no static refusal**, as built: a divergence only past a debug check; the RAM cost stands until a game meets it.
- **(b) Build a glyph bound** (W-TEXT-OVERFLOWS's maximum expansion) and refuse a copy whose bound passes 128 or is unknown: closer to the ruling's words, but it refuses the common parameter case.
- **(c) Keep copies out of line**: a text value holds a pointer into a pool of copied glyphs, so a text place stays small and only copies cost RAM; a larger runtime change (a pool's lifetime and reuse are new design).

**Recommendation: (a)** until a real program meets the page limit or the RAM cost; then (c).

### 983. What ends a path for D-NO-RETURN besides a `goto`, the trail's own `kill` and a loop with no exit? (found 2026-11-20, leaf `QQybPJ`)

Rulings ▸ Hundred-twenty-first round 5 names three ways a path cannot reach a callable's end. D-NO-RETURN is built on the flow walk's judgment of what leaves, the one D-ELSE-MUST-LEAVE makes (08 Revision 1215), and two shapes fall between the ruling's words and that walk, both of which cannot fall off their end: (1) a call of a callable that always stops the trail, `proc f() -> u8 { if ok { return 1 } fail() }` with `proc fail() { goto Over }`; (2) a `repeat 3 { … }` or `for i in 0..4 { … }` (or over an array) every pass of which leaves, which surely runs a pass. Built as the conservative reading: a callable whose body holds a call or `emit` that *may* stop the trail (the effect pass's `stop_nodes`, at any depth) is not judged at all, and a loop of (2) ends the path. So (1) also leaves unjudged a callable that calls a conditional `goto` helper and falls off. D-ELSE-MUST-LEAVE still refuses both shapes in an `else` (`else { fail() }`), so the two rules part there. One shape the walk reads as completing stays judged, though it cannot fall off: `if true { return 1 }` with no `else`.

- **(a) Keep the conservative reading** as built: no false refusal; a fall-off behind a may-stop call goes unreported (the interpreter stops it as a checker defect, `ldh_interp::NO_RETURN`).
- **(b) Judge a call by whether its callee can return** (its own end or a `return` reachable, closed over its callees): a call of a callable that never returns ends the path, for D-NO-RETURN and D-ELSE-MUST-LEAVE alike, so the two rules stay one judgment and the may-stop exemption goes. A pass over the call graph, callees first.
- **(c) Judge only the ruling's three**: a call never ends a path and every `repeat` and `for` may run no pass; `fail()` then needs a `return 0` after it, which no warning flags as unreachable.

**Recommendation: (b)**, the precise rule both codes can share; (a) until a program meets it.

### 984. Does D-NO-RETURN cover a `task` with a result? (found 2026-11-20, leaf `QQybPJ`)

The ruling says "a proc or `fn` with a result type", and Ben's words "a proc or function with a return type". A `task` declares a result the same way (`task choose(m: party.Index) -> Action` in examples/rpg/rpg.ldh), and one that reaches its end without `return` had the same fault: `let x = await t()` bound a value of no type, which the interpreter met only later as a mistyped value. Built as (a), since it refuses nothing that cannot reach its end (08 Revision 1215); every example game and std module still checks clean.

- **(a) Yes, a task is judged as a proc is**, as built.
- **(b) No**: a task's result needs some other rule (a default value at its end), and D-NO-RETURN skips tasks.

**Recommendation: (a).**
