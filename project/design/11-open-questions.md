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



### 987. Should a menu clear a say's ▼ from the box's last row? (found 2026-11-20, leaf `ZDgMee`, review rv213 F4)

04 §9 ▸ `menu` says a menu "blanks each row of the message box its items take before drawing them, so a say's leftover letters never stand beside its items"; a row the items do not take is left as it is. A finished say leaves its last page in the box, ▼ in column 19 of the box's last row, so a menu of fewer items than the box has rows, which is the common case after a say (the adventure's three-item room menus and two-item YES/NO in a four-row box), shows a stale ▼ under its items, which reads as "press A to go on". Both executors agree (`ldh run --shot` after the adventure's gate say and its menu; the ROM's screen compare of A6's `a2-menu-ja.png`, owned tiles' pixels included, passes). A game can only work around it: `clear(fixed)` before the menu (ROM0 the adventure is short of, and it clears a HUD too), or a menu as tall as the box.

- **(a) As built:** a menu blanks only its items' rows; ▼ stays until the next say.
- **(b) A say's wait ends by blanking its ▼** (one cell, both executors): the box keeps the last page's letters, the leftover a menu blanks, but no marker that asks for a press no longer awaited.
- **(c) A menu in a box scene blanks every box row**, not only its items': no leftover letters at all beside a menu.

**Recommendation: (b)**, since ▼ means "A goes on" and that is false once the say has ended, whatever runs next (a menu, a `text`, a wait); it costs one cell's write, and leaves 04's menu rule as it is.

### 990. How does `ldh fix --rev` name the file it guards? (found 2026-11-20, leaf `RMwCla`)

07 ▸ Verbs writes `fix [path] … [--rev h]`, and 07 ▸ Revisions says `fix` and `fmt` "accept `--rev` per file and refuse with exit 3 only for a file that changed". A bare hash names no file: in a game folder ldh cannot tell which file the agent read at that rev, and a folder is how `ldh fix` is mostly run (one file of a game checked alone is refused for the names the other files declare). Built as (a), the conservative reading: a file the agent did not name is not guarded, and any guarded file that changed stops the whole run with nothing written.

- **(a) `--rev FILE=h-…`, repeatable, or a bare `h-…` when PATH is one file**, as built; a rev naming no file of the game is exit 2, a changed file exit 3 (`rev_mismatch`, gbcli's code) and nothing is written.
- **(b) A bare `h-…` only, matched against every file**: refused unless some file has it now; it cannot say which file changed, and it guards nothing in the others.
- **(c) As (a), but a changed file only drops its own edits**, the others written: closer to "refuse … only for a file that changed", but a fix's edits can span files (D-TASK-NEVER-WAITS deletes the `await` at each call), so a change half in a guarded file would have to be dropped whole.

**Recommendation: (a)**, and `ldh fmt --rev` (not built) the same when it is.

### 991. When does a fix "introduce a new error"? (found 2026-11-20, leaf `RMwCla`)

08 ▸ `ldh fix` refuses "a fix whose re-check introduces a new error". An edit moves every span after it, and a message that cites a line (`declared at :5`) changes when an edit adds a line, so errors cannot be matched by place or by message. Built as (a): with the change, some file has more errors of some code than it had without it.

- **(a) More errors of a code in a file**, as built: an edit that removes one D-X and adds another D-X in the same file passes unnoticed, a case no fix in the catalog is known to make.
- **(b) Any error whose code and message, with line numbers taken out, is new**: catches (a)'s miss, at the cost of a message-shaped key that a reworded catalog row can move.
- **(c) Any error at all after the fix in a span the fix touched**: closest to "the fix's own fault", but a fix that leaves an unrelated error standing beside it would be refused.

**Recommendation: (a)** until a fix is found that trades one error for another of its code.
