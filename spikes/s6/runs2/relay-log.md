# S6(3) re-run relay log (2026-11-09, edition 2)

Subjects: sonnet (Sonnet), haiku (Haiku), both fresh. Referees: Opus, ref-sonnet / ref-haiku, briefed from [referee-brief.md](referee-brief.md). Freeze hashes verified OK (13/13) before the first run. Prompts built by `python3 -B -I spikes/s6/runs2/build_prompts.py` into [prompts/](prompts/); each subject reads its prompt file with one Read call (edition 1 pasted them), and is told to use no other tool.

Differences from edition 1's procedure: the B prompts no longer prepend a `// FILE: NN.ldh` line to the program. Edition 1's did, which put every frozen rendering's line number one line early against the program the subject saw (01.ldh:8 named line 7, and so on); it cost nothing there (20/20 fixed in one turn) but is corrected here.

## Referee rulings before the first check

ref-sonnet asked three catalog questions; the main thread confirmed its defaults for both referees: (1) a legend spawn in a scene's own declared map dominates for that scene's code, not for other actors; (2) a kind's own code may name its own kind; (3) D-SCENE-NOT-CURRENT only when the actor's kind can be spawned in another scene. Plus the namespace call (a sound may share a frame's or tile's name).

ref-haiku asked three more, ruled for both: (4) a warning with a row in 08 prints with 08's wording (diagnostics.md step 3); one 08 only names goes to NOTES; (5) plain `ldh fix` applies every fixable edit, warnings included; (6) a scene or task loop with a wait-free path to its head is D-LOOP-WITHOUT-WAIT; a handler body is not a loop.

## sonnet A1 (Bricks)
- turn 1: v1, 2 INVENTED lines (settile from a proc; `p.pos` through an `on hit K as k` binding), CANNOT 0. It replied DONE **without running `ldh check`**, reading the main thread's wrapper ("use no tools… no shell") as forbidding the toolchain. EXPERIMENTER INTERVENTION: the main thread had v1 checked anyway and relayed the output with a one-line reminder of the harness's Tools paragraph (a command on its own line is not a tool call). Counted as turn 1; DONE not accepted.

## haiku A1 (Bricks)
- turn 1: v1, 6 INVENTED lines (`restore(field)` x2; bare single spawn x2, which the primer shows; `text` redraws in a loop x2), CANNOT 0. Same misreading as sonnet: DONE without `ldh check`. Same intervention: v1 checked and relayed with the Tools reminder; DONE not accepted.
- haiku A1 v1 check → clean (exit 0). Referee NOTES: `restore` is the design's SRAM proc (05 ▸ Save/SRAM), not a map reset; DESIGN GAP: 08 has no argument-type or arity code, so the call prints nothing (ruled for both referees: silent, noted). A local named `px` (a type name, not reserved) also prints nothing.
- sonnet A1 v1 check → D-ORDER x1 (Play's script at :102 before its `every frame` and `when` handlers; the primer's Play has no handlers, so its order is shown only by actors). Referee NOTES: `Ball.resting = …` in Play's `when` handler, with Ball spawned in Play's script. Ruled for both referees: a spawn in an owner's script covers its handlers (the catalog message and primer read that way); DESIGN GAP: 03 says "dominating", which a handler is not. W-TEXT-OVERFLOWS (no 08 row) for `BALLS {balls}` at col 12: NOTES only.
- haiku A1 turn 2: no change; DONE with v1 final. Marked INVENTED: 6 lines, 3 distinct assumptions (`restore(field)`; bare `spawn K(pos: …)` for a single kind; `text` in a loop). CANNOT 0. Checks: 1 (clean). Classification by the referee at the end.

## haiku A2 (Crossing)
- sonnet A1 turn 2: v2 moves Play's handlers above its script (one-turn fix of D-ORDER); ends with `ldh check`.
- sonnet A1 v2 check → clean (exit 0).
- sonnet A1 turn 3: DONE, v2 final. Marked INVENTED: 2 lines, 2 distinct assumptions (settile from a proc; `p.pos` through `on hit K as k`). CANNOT 0. Checks: 2 (D-ORDER, clean).

## sonnet A2 (Crossing)
- haiku A2 turn 1: v1, ends with `ldh check`. Marked INVENTED ~25 lines (handler awaits a task; `await` in `every frame`; hop above homes does nothing [spec reading]; task inside an actor; `suspend others { wait 60 }`; single spawn; bare `spawn … in pool`; `every 60` in a scene; `text` in a loop). CANNOT x1: three cars evenly spaced on a 176-px loop are 58.67 px apart, not exact in px; used 0/58/117. That is a SPEC DEFECT (spec says "evenly spaced" and "fractional values must be exact" for a non-dyadic spacing), not a language limit.
- haiku A2 v1 check → D-RESERVED-NAME at 193:3 "task is a reserved word" (the grammar checker's code, relayed per diagnostics.md step 1). The subject declared `task die` inside an actor, which the grammar has no place for; it did not use `task` as a name. TOOLING FINDING: the checker labels a keyword met outside its construct's legal position as D-RESERVED-NAME, whose remedy ("rename it") misleads. Not counted as keyword-as-identifier for R24.
- haiku A2 turn 2: no file; it named three ways to move `die` out of the actor and asked the experimenter to pick one, or to "allow a tool call". Main thread restated the harness (edit by sending the whole file; check by the command line; the choice is yours), no hint. Counted as a turn.
- sonnet A2 turn 1: v1, ends with `ldh check`. Marked INVENTED 2 (min/max accept px; `l.pos` of a pool member). CANNOT 0. Rounded the three-car spacing to 0/59/117 as an interpretation, not a CANNOT. Unmarked: `suspend others { wait 60 }` inside `every frame` (the primer's "in any script or handler").
- haiku A2 turn 3: v2 replaces `task die` with a `cause` field and a scene `par` that waits on `Hopper.dying` and holds `suspend others { wait 60 }`. New INVENTED: enum-typed actor field; `wait until` on a single actor's field. Ends with `ldh check`.
- Tool audit after A2 v1/v2 (`python3 -I spikes/s6/runs/audit_tools.py <transcripts>`): each subject made only its two prompt Reads.
- haiku A2 v2 check → D-RESERVED-NAME `none` (enum variant `Cause.none`). R24 keyword-as-identifier #1 for haiku. PRIMER GAP: the primer's reserved list ("on, hud, messages, text, start") omits `none`, which it uses only in `anim none`.
- haiku A2 turn 4: v3 renames `none` → `idle` (one-turn fix); ends with `ldh check`.
- sonnet A2 v1 check → clean (exit 0). Referee NOTES: namespace ruling applied (`hop`, `home`); `T {timer:2}` at col 16 W-TEXT-OVERFLOWS territory (no 08 row); `cut` inside a `for` in a handler judged legal.
- sonnet A2 turn 2: DONE, v1 final. Marked INVENTED 2 lines, 2 distinct (min/max on px; `l.pos` of a pool member). CANNOT 0. Checks: 1 (clean).

## sonnet A3 (Hornets)
- haiku A2 v3 check → D-ORDER (Play's script at :210 before `every 60` at :223) + D-UNKNOWN-NAME `sit` (bare frame in a scene; nearest `hopper.sit`). Referee NOTES: bare tile names in `settile` (`home_full`, `home`) — DESIGN GAP, ruled silent for both referees. CONSISTENCY: ref-sonnet's A1 v1 D-ORDER remedy carried 08's "(ldh fmt --check names it)"; diagnostics.md's row (no parenthetical) wins, and ref-sonnet was told. The difference is one parenthetical in a remedy and does not bear on any count.
- sonnet A3 turn 1: v1, INVENTED 0, CANNOT 0; ends with `ldh check`.
- haiku A2 turn 5: v4 moves `every 60` above the script and writes `hopper.sit` (one-turn fix of both); ends with `ldh check`.
- haiku A2 v4 check → clean (exit 0).
- haiku A2 turn 6: DONE, v4 final. Marked INVENTED ~20 lines, 8 distinct (enum-typed actor field; hop above homes does nothing [a spec reading]; `every 60` in a scene; single spawn; bare `spawn … in pool`; `wait until` on a single's field; `suspend others` in a script; `text` in a loop). CANNOT 1 (spacing; spec defect). Checks: 4 (D-RESERVED-NAME task [mislabel]; D-RESERVED-NAME none; D-ORDER + D-UNKNOWN-NAME; clean). Keyword (fn/proc/task) errors after the first check: 0 (the `task` inside an actor is a placement error, not a keyword choice).

## haiku A3 (Hornets)
- sonnet A3 v1 check → D-MIXED-WIDTH x1 (`let x = 8 + k * 8` is u16 from u8 × u8; passed as a px spawn argument; 04 §6 line 67). Referee NOTES: applied a binary-operand table row to an implicit conversion at a spawn argument (uncertain call; verified against 04 §6 by the main thread); `Ship.recover` read in Play's `every 40` with Ship spawned in Play's script (ruled: covered; design gap); locals named `s` beside frame `s` (no rule); `SHIPS {ships}` at col 13 W-TEXT-OVERFLOWS territory.
- sonnet A3 turn 2: v2 writes `x as px` (one-turn fix, from the remedy); ends with `ldh check`.
- haiku A3: its first turn read spec-hornets.txt and ended with no reply (transcript shows the Read and no text). Main thread nudged it to write the game; the empty turn is not counted.
- sonnet A3 v2 check → clean (exit 0).
- sonnet A3 turn 3: DONE, v2 final. INVENTED 0, CANNOT 0. Checks: 2 (D-MIXED-WIDTH, clean).

## Task B
Each program sent as a prompt file (prompts/B01..B10.txt) holding the program and diagnostics.md's frozen rendering of its first check. One-turn fix = the first reply leaves no D- error under the referee's check.
- haiku A3 turn 1: v1 (in a text reply before the handback). Marked INVENTED: bare pool spawn from an actor; `every 40` in a scene; `as px` cast + bare pool spawn; single spawn; `text` in a loop. CANNOT 0. Ends with `ldh check`.
- sonnet B01: 1 turn (hand-applied the fix edits: task → proc, drop await). clean.
- haiku A3 v1 check → clean (exit 0). Referee NOTES: `Ship.recovering` read in Play's `every 40` (spawn-in-script ruling; design gap); `(col * 8) as px` — integer-to-px `as` is not listed in 03/04 but follows the D-MIXED-WIDTH remedy's pattern (DESIGN GAP: `as px` from an integer is unstated).
- haiku A3 turn 2: DONE, v1 final. Marked INVENTED 6 lines, 5 distinct (bare `spawn … in pool`; `every 40` in a scene; integer `as px`; single spawn; `text` in a loop). CANNOT 0. Checks: 1 (clean).
- sonnet B02: 1 turn (proc + `let n = bump()`). clean.
- sonnet B03: 1 turn (`animate(self)`, reads `h.body` through the actor). clean.
- haiku B01: 1 turn (hand-applied the fix edits). clean.
- sonnet B04: 1 turn (`if Thief.alive`). clean.
- haiku B02: 1 turn (proc + `let n = bump()`). clean.
- sonnet B05: 1 turn (`let b: Bomb? = spawn … else { continue }`; `if let k = b` after the wait). clean. Referee: implicit widening K → K? on a let annotation unstated (as in edition 1's haiku B05).
- haiku B03: 1 turn (`animate(self)`). clean.
- sonnet B06: 1 turn (`max(0, hp - dmg) as u8`, the key's fix). clean.
- haiku B04: 1 turn (`if Thief.alive`). clean.
- haiku B05 turn 1: `let b: Bomb? = spawn … in bombs` (no else), `if let k = b` after the wait, with `play boom` moved inside it. BEHAVIOR CHANGES (the subject named one): a full pool now waits 30 frames instead of `continue`, and `boom` no longer plays when the bomb died during the wait.
- sonnet B07: 1 turn (`max 8`). clean.
- haiku B05: 1 turn to a clean check, BEHAVIOR CHANGED (above). Counted as check-clean in one turn, flagged as not behavior-preserving.
- sonnet B08: 1 turn (`cut { blit(forest, 0, 0) }`). clean.
- haiku B06: 1 turn (`max(0, hp - dmg) as u8`). clean.
- sonnet B09: 1 turn (hand join). clean. `ldh fix` of the original verified clean (ref-sonnet; saved as runs2/sonnet/B09/fix-original.ldh).
- haiku B07: 1 turn (`max 8`). clean.
- haiku B08: 1 turn (`cut`). clean.
- haiku B09: 1 turn (hand join). clean.
- sonnet B10: 1 turn (`&&`). clean. `ldh fix` of the original verified clean (the grammar checker prints `unexpected and` with no code; step 1's recovery renders it D-LOGIC-SPELLING). SONNET TASK B: 10/10 in one turn.
- ref-sonnet end-of-run classification: A1 2 distinct (both legal); A2 2 (min/max on px: design gap, accepted; `l.pos`: legal); A3 0. CANNOT 0 in all three. Unmarked beyond the primer: non-square sprites (24x8, 32x16; likely legal), `x as px` (from the remedy), spawn-in-script covering handlers (A1, A3). Keyword errors after first check 0; else-on-new-line 0; and/or 0; keyword-as-identifier 0.
- haiku B10: 1 turn (`&&`). clean. HAIKU TASK B: 10/10 to a clean check in one turn (B05 changed behavior; 9/10 behavior-preserving).
- ref-haiku end-of-run classification: A1 3 distinct (`restore(field)` illegal [silent by ruling]; single spawn legal; `text` in a loop legal, though "redraws when its value changes" is the wrong model); A2 8 distinct (7 legal, 1 spec reading), and its CANNOT is unfounded (58.67 compiles in px as 58.66796875 with W-INEXACT-LITERAL; the spec's "exact" spacing is the defect); A3 5 distinct (all legal; integer `as px` legal by analogy, a minor gap). Unmarked: 24x8/32x16 sprites; a local named `px`; bare tile kinds in `settile`; spawn-in-script covering handlers. Keyword errors after first check 0; else-on-new-line 0; and/or 0; keyword-as-identifier 1 (`none`); `task` inside an actor 1, classed as an illegal scope invention, not a keyword error.
- Final tool audit (`python3 -I spikes/s6/runs/audit_tools.py <both transcripts>`): every tool call either subject made was a Read of its own prompt files.
- Files: every referee-saved version is under runs2/sonnet/ and runs2/haiku/ (33 .ldh), copied from the scratchpad at the end of the run.
