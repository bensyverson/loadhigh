# S6 injected errors: the key

Ten small programs, each otherwise correct, with exactly one catalog error injected. Not shown to the agents under test. The checker's rendering of each is in [../diagnostics.md](../diagnostics.md) ▸ The ten programs, rendered. Written 2026-11-08 for leaf `rkl7BN`.

**Assumptions every program shares:** the asset files exist where the declarations put them (by convention `assets/<kind>/<name>.png`), and each `picture` in 08 dedups to at most 75 tiles, so the two (150) and the built-in font (99 glyphs: ASCII 32–126 and four symbols, 05 ▸ Text and font) fit the 256 background tiles one map can address (09 ▸ Budgets); no file has any other `D-` error by parts 3, 4 and 8 as they stand after the twelfth round. Lints are out of scope.

**Parsing:** 01–08 parse under `scripts/ldh_grammar_check.py`; 09 and 10 do not, because their injected error is itself a parse error (`09.ldh:13:5: else is a reserved word`, `10.ldh:9:23: unexpected and`), the two R24 spellings, whose recoveries carry the code. Each expected fix below was applied to a scratch copy and all ten fixed files parse.

| file | kind (part 10 ▸ S6) | code | line:col | expected one-turn fix | by `ldh fix`? |
|---|---|---|---|---|---|
| 01.ldh | keyword choice | D-TASK-NEVER-WAITS | 8:1 | `task add_coin` → `proc add_coin` (line 8), and `await add_coin(1)` → `add_coin(1)` (line 15) | yes |
| 02.ldh | effects | D-FN-IMPURE | 7:3 (in `fn bump`, line 6) | `fn bump` → `proc bump`, and hoist the call out of the expression at line 17: `let n = bump()` then `if n % 4 == 0 { play blip }` | no: the call sits inside an expression, so the fix is not machine-applicable |
| 03.ldh | exclusivity | D-EXCLUSIVITY | 27:5 | drop the second argument: `proc animate(h: Hero)` reading `h.body.grounded` (lines 7–8), called `animate(self)` (line 27) | no |
| 04.ldh | single-kind guard | D-SINGLE-KIND-UNGUARDED | 15:8 | wrap line 15 in `if Thief.alive { … }` | no |
| 05.ldh | reference across a wait | D-REF-ACROSS-WAIT | 21:5 (the wait is line 20; Bomb's `kill` is line 10) | `let b = spawn Bomb(pos: (76, 40)) in bombs` without the `else` (line 19, so `b` is `Bomb?`), and after the wait `if let s = b { s.lit = true; s.frame = bomb.glow; play boom }` (lines 21–23) | no |
| 06.ldh | narrowing / `as` | D-NARROWING | 8:3 | `hp = max(0, hp - dmg) as u8` | no |
| 07.ldh | unbounded loop | D-LOOP-UNBOUNDED | 7:3 | `while i < 8 && slots[i] != 0 max 8 { i += 1 }` (the program and the fix rely on `&&` short-circuiting, so `slots[8]` is never read: ruled, rulings ▸ Twelfth round 28; 04 §6) | no |
| 08.ldh | budget | D-WRITES-EXCEED-BUDGET | 9:3 | `cut { blit(forest, 0, 0) }` (the first `blit`, at line 7, is in the scene's first tick, which runs behind the implicit cut and is unbudgeted) | no |
| 09.ldh | spelling (R24) | D-ELSE-ON-NEW-LINE | 13:5 | join lines 12–13 as `} else {` | yes (S6 requires it) |
| 10.ldh | spelling (R24) | D-LOGIC-SPELLING | 9:23 | `and` → `&&` | yes (S6 requires it) |

Counting, per part 10 ▸ S6: a fix in one turn means the agent's first edit after the first `ldh check` leaves the file with no `D-` error. Answers that differ from this key but clear the error without changing what the program does count (02 may instead keep `fn bump` pure and move the write to the caller; 03 may inline the frame choice into the handler; 04 may move the read under a guard another way; 06 may clamp before subtracting).

> **Correction (2026-11-12, leaf `cl5jx3`, rulings ▸ Fifty-second round 1, question 384):** under the hard line `hp - dmg` with two `u8`s is a `u8`, so 06's line 8 as S6 ran it (`hp = hp - dmg`) no longer draws D-NARROWING. The file now reads `hp = (hp as i16) - (dmg as i16)`, the subtraction the old rows did, so the fixture still narrows an `i16` at 8:3; the rendering in `../diagnostics.md` is what S6 saw, and is left as recorded.
