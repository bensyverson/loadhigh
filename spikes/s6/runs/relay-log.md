# S6(3) relay log (2026-11-08)

Subjects: sonnet (subj-sonnet), haiku (subj-haiku). Referees: Opus, ref-sonnet / ref-haiku. Freeze hashes verified OK (13/13) before the first run.

## sonnet A1 (Bricks)
- turn 1: v1, 169 lines, 9 INVENTED comments (tileprops custom prop; top-level var; play x6; Paddle.pos assign; Ball.field write; center interp). check → parse error 142:6: `hud()` call in a scene body parses as the `hud top N` setting (proc named hud). Referee: keyword-as-identifier; design has no code refusing `proc hud` itself.

## haiku A1 (Bricks)
- turn 1: v1, 19 INVENTED listed (tileprops flags; top-level var; pos.x assign x4; actor fields x3; play x7; spawn at (x,y); spawn single; center interp). CANNOT 0.
- haiku A1 turn 1 check → parse error 110:16 `spawn Paddle at (68, 128)` (invented spawn-at form). Relayed with backticks restored (referee had dropped them).
- sonnet A1 turn 2: v2 renamed proc hud → draw_hud (one-turn fix of the parse error).
- haiku A1 turn 2: v2 reads the primer's "after spawn K there" as a statement form `spawn K there` (PRIMER AMBIGUITY: "there" meant "in that owner"). Paddle places itself via a started flag. No explicit `ldh check` line; treated the reply as a check request (it says it needs a check).
- haiku A1 turn 2 check → parse error 112:16 unexpected `there`. Referee: PRIMER GAP, no spawn-with-arguments form shown (design has `spawn K(pos: …)`; errors/05 uses it).
- sonnet A1 turn 2 check → D-SINGLE-KIND-UNGUARDED x3 (Paddle.pos read in Ball). Referee: writes to single kinds follow the read guard rule (design states reads only); one finding per statement.
- sonnet A1 turn 3: v3 wraps Ball's body in `if Paddle.alive` → clean (exit 0). Checks: 3 (parse, D-SINGLE-KIND x3, clean).
- haiku A1 turn 3: v3 bare `spawn Paddle`/`spawn Ball` → parses; check → D-SINGLE-KIND-UNGUARDED x3 + D-WRITES-EXCEED-BUDGET (refill loop 72 settiles = 432 outside cut). Referee kept the statement's own figure, not the tick's 467.
- sonnet A1 DONE (v3 final). INVENTED: 11 marked lines, 6 distinct assumptions (custom tileprops name; top-level var; `play sfx` x6 lines; assign single actor pos from scene; write another kind's field; center interpolation). CANNOT 0. Referee: all six are legal under the design (correct guesses); the primer never shows `sfx`/`play`. Keyword errors: 0. R24: 1 keyword-as-identifier (`hud`).
- haiku A1 turn 4: v4 guards Paddle reads, refill in `cut {}` inside a handler → clean (exit 0). Checks: 4.
- haiku A1 DONE (v4 final). INVENTED: 22 marked lines, 9 distinct assumptions (tileprops flags; top-level var; actor fields "in scene field form"; pos = start assignment; pos.x/pos.y component assignment; `play sfx`; `cut {}` in a handler; bare `spawn K`; center interpolation). CANNOT 0. All legal under the design; three (actor fields, pos assignment, bare spawn) are things the primer shows or states, so they are over-marking rather than gaps. Keyword errors 0. R24: 0. Note: the subject never wrote the `ldh check` line in turns 2–4, only said it needed a check.

## sonnet A2 (Crossing)
- turn 1: v1. CANNOT x1: SCORE/LIVES/TIME on row 0 don't fit in 20 columns. That is a SPEC DEFECT (main thread's specs.md: "SCORE 0 LIVES 3 TIME 30" is 23 chars), not a language limit. INVENTED marks: top-level var/fx mult; TIME moved to row 17; px += fx; &pos.x as inout (x3); play (x4); field writes through a narrowed handle (x10); single actor pos assign; center interp.
- sonnet A2 turn 1 check → parse error 180:11 `var on: bool` (`on` reserved): R24 keyword-as-identifier #2 for sonnet.
- sonnet A2 turn 2: v2 renames on → riding.

## haiku A2 (Crossing)
- turn 1: v1. CANNOT x2: (a) row-0 HUD width (SPEC DEFECT, as for sonnet); (b) "pool members take no start position from spawn", so lanes can't be spaced. That is expressible (`if let k = spawn K in ks { k.pos = … }`, which sonnet used), so it's a PRIMER GAP (no spawn-with-arguments form, no example of writing through a narrowed handle). Haiku used one kind per lane (Car1, Car3, LogA, LogB). Wrote the `ldh check` line this time.
- sonnet A2 turn 2 check → parse error 247:16: `if let k = spawn Car in cars {` doesn't parse (spawn only as a statement or a whole let/= right side). GRAMMAR/PRIMER finding: the primer's "let k = spawn K in ks is K?, narrowed by if let" invites the combined form, which the grammar lacks.
- sonnet A2 turn 3: v3 uses `let k = spawn K in ks else { goto Title }` (one-turn fix).
- NOTE: the grammar checker (not in the frozen set) gained D-PATTERN-MISSING-PAYLOAD at 369552a mid-run; referees told to keep it out of OUTPUT.
- haiku A2 turn 1 check → D-UNKNOWN-NAME `sit` at 194:20 (frame name outside its actor; primer says hero.stand outside). Referee DESIGN GAPS: props_at/settile coordinate parameter types unstated (i32/u16 args not called narrowing); sfx vs frame vs tile-kind namespaces (`hop`, `home`) unstated.
- haiku A2 turn 2: v2 `Hopper.frame = hopper.sit` → clean (exit 0). Checks: 2.
- sonnet A2 turn 3 check → clean (exit 0). Checks: 3. Referee gaps: W-TEXT-OVERFLOWS has no 08 example (LIVES at col 13 could run to col 21); frame/sfx namespace (`hop`); settile coordinate types.
- haiku A2 DONE (v2 final). INVENTED: ~45 marked lines; distinct assumptions ~11 (tileprops flag; top-level var; lane y set in code; px ± fx; pos assignment/wrap; actor fields; play; bare spawn; suspend others in a script; writing another actor's fields from the scene; center interpolation). CANNOT 2: row-0 HUD (spec defect) and pool start positions (primer gap; expressible). Keyword errors 0; R24 0.
- sonnet A2: awaiting DONE.

## Task B
Each program sent as a file (B01..B10.txt in scratchpad/s6) containing the program and diagnostics.md's frozen rendering of its first check. One-turn fix = first reply leaves no D- error.
- sonnet A2 DONE (v3 final). INVENTED: 22 marked lines, 7 distinct assumptions (top-level var + fx*fx; TIME on row 17 [spec workaround]; px += fx; &pos.x as inout; play; field writes through a spawn handle; single-actor pos assign; center interpolation). CANNOT 1 (row-0 HUD, spec defect). Keyword errors 0. R24 keyword-as-identifier: 1 (`on`), plus the `if let … = spawn` grammar gap.
- haiku B01: 1 turn (hand-applied the fix edits). clean, behavior unchanged.
- sonnet B01: 1 turn (hand-applied). clean, behavior unchanged.
- haiku B02: 1 turn (proc without return, test Play.hits after). clean, unchanged.
- sonnet B02: 1 turn (proc + let n = bump()). clean, unchanged.
- haiku B03: 1 turn. clean, unchanged.
- sonnet B03: 1 turn. clean, unchanged.
- haiku B04: 1 turn. clean, unchanged.
- sonnet B04: 1 turn. clean, unchanged.
- haiku B05: 1 turn (let b: Bomb? = spawn … else { continue }; if let after wait). clean. Referee DESIGN GAP: implicit widening K → K? on a let annotation is unstated (treated as legal).
- sonnet B05: 1 turn (drop else, count guard, if let b = b). clean, unchanged. Referee: if-let rebinding shadowing a local not in the catalog.
- haiku B06: 1 turn (max(0, hp - dmg) as u8, the key's fix). clean.
- sonnet B06: 1 turn (clamp). clean.
- haiku B07: 1 turn (max 8). clean, unchanged.
- sonnet B07: 1 turn (max 8). clean, unchanged.
- haiku B08: 1 turn (cut around 2nd blit). clean.
- sonnet B08: 1 turn (cut). clean.
- haiku B09: 1 turn (hand join). clean. ldh fix of the original verified to pass.
- sonnet B09: 1 turn (hand join). clean. ldh fix of the original verified to pass.
- haiku B10: 1 turn (and → &&). clean. ldh fix of original verified. HAIKU TASK B: 10/10 in one turn.
- sonnet B10: 1 turn. clean. ldh fix of original verified. SONNET TASK B: 10/10 in one turn.
- Cross-check: each referee re-checks the other subject's final A1/A2 fresh.
