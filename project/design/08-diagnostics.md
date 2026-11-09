# LoadHigh: diagnostics, lints, fixes and formatting

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Every item in the catalogs cites the bake-off mistake it is grounded in (file:line under `project/bakeoff/`; `S` = `strain.md`, `T` = the `.tick` file). The goal is testable: **an agent fixes a diagnosed error in one turn** (spike S6's criterion).

> **Revision 1 (2026-11-07).** The draft cited "the mistake inventory gathered for this design" and the index counted "54 concrete mistakes". No such file exists in the repo (review F24); the count and the word are withdrawn, and each catalog row stands on its own file:line citation, which is the evidence. The reviewer spot-checked 34 of those citations and found them to hold, with rpg/S:45 a loose fit for L-SHARED-CURSOR (it is about rendering state; the shared cursor is rpg/S:133 alone, now cited so).

## Style guide for messages

1. **Name the thing by its path, say what happened, say the next command or edit.** `rpg.ldh:234 in task walk: calling task arrive() with await adds no tick, but arrive never waits. Declare it proc (ldh fix --only D-TASK-NEVER-WAITS).`
2. **Show the value, not the type name alone.** For arithmetic: `0.05 is not exact in fx; using 0.05078125 (13/256). Neighbors: 0.046875 (12/256).`
3. **One diagnostic per cause.** Error recovery suppresses cascades: an unresolved name reports once and types as `error`, which unifies with anything.
4. **Every code has a remedy string, and a test enumerates the catalog** asserting each remedy is non-empty and each example message renders byte-for-byte (gbcli does the same for its error codes). **A second test greps the design and the code for any code not in the catalog** (review F21).
5. **Machine-applicable fixes are marked** `fixable` and carry the edit (range + replacement) in `--json`; `ldh fix` applies them. A fix must never change meaning silently: fixes that change behavior (saturating add, making a `var` a scene field) are *suggestions* an agent applies with `--only CODE`.
6. **Positions are `file:line:col`** plus the enclosing item (`in actor Hero, handler on hit Walker`), because agents navigate by item name more than by line.
7. **Warnings go to stderr as `warning:` lines; `--json` puts them in `warnings`.** stdout stays the API. Warnings never change an exit code without `--deny-warnings`.
8. **One prefix per severity, and the catalog is the only source of codes:** `D-` error (won't compile), `W-` warning (compiles; probably wrong), `L-` lint (compiles; style or risk); `note` is context attached to another diagnostic and has no code. (**Revision 1:** the draft mixed `W-` codes with `D-… (warning)`; review F21.)

## Diagnostics catalog (starter)

Codes are stable identifiers; a code is never reused. `fixable` means `ldh fix` applies it.

| code | message (example) | remedy | grounded in |
|---|---|---|---|
| D-TASK-NEVER-WAITS `fixable` | `task arrive never reaches a wait on any path` | `declare it proc; call it without await` | rpg/S:42, shmup/T:191-200 |
| D-TASK-WITHOUT-AWAIT `fixable` | `step is a task; calling it without await discards its waits` | `write await step(d), or make step a proc` | sokoban/T:61-62 |
| D-AWAIT-NOT-TASK `fixable` | `await on proc control(), which cannot wait` | `drop the await` | round3/respawn.tick:9 |
| D-PROC-WAITS | `proc hurt reaches wait at :3 via say` | `declare it task and call it with await` | — |
| D-FN-IMPURE `fixable` when every call is a statement or a whole right-hand side | `fn score_text writes field msg at :2` (when a call sits inside an expression: `…; not fixable: score_text() is called inside an expression at :9`) | `make it a proc, or return the value; a proc call must be a statement or a whole right-hand side: let t = score_text()` (**Revision 5 (2026-11-08):** the proc-call note is new, so the remedy does not lead to a second error, D-PROC-IN-EXPRESSION; S6 review) | blocks/T:174-178 |
| D-PROC-IN-EXPRESSION `fixable` | `rand(0, 1) is a proc call inside the expression if rand(0, 1) == 0 { … }` | `let r = rand(0, 1) on the line before (fix hoists it); a proc is a statement or a whole right-hand side` | check m2; 01 Pong |
| D-INOUT-IN-TASK | `task slide takes inout cell: Cell; a task would hold the caller's address across a wait` | `take the value, or pass the actor itself` | check m3 |
| D-LOOP-WITHOUT-WAIT | `loop in scene Play can run forever within one tick: the path if leading { … } reaches the loop head without a wait` | `add yield on that path, wait until …, or bound it with max N` | blocks/T:442-466, survey ▸ Céu |
| D-LOOP-UNBOUNDED | `while in proc find_target has no bound` (also `loop in proc scan has no bound`) | `write while c max 8 { }` | round3/battle.tick:47 (review F5); check m5 |
| D-RACE-BRANCH-NEVER-WAITS | `race branch 2 contains only every frame, which does not block; the race would end at once` | `move the handler outside the race, or wait until … in the branch` | platformer/S:25 |
| D-RECURSION | `task walk calls itself via step` | `use a loop with a bound, or a ring` | 03-types |
| D-LITERAL-RANGE | `144 does not fit fx (max 127.996) in vel.x` | `use px, or a smaller value` | topdown/S:98, shmup/S:19 |
| D-NARROWING | `assigning i16 (hp - d) to u8 field hp loses bits` | `write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be negative: max(0, …) as u8` | shmup/S:86, rpg/S:251, battle.tick:35 |
| D-MIXED-WIDTH | `u16 ticks with fx 0.5: fx holds ±127.996` | `(ticks as fx) * 0.5 (interpreter-checked), or use px` | review F3 |
| D-MATCH-NOT-EXHAUSTIVE `fixable` | `match on Action misses Heal, Run` | `add the arms (fix inserts them with empty bodies)` | ruling 1 |
| D-PATTERN-MISSING-PAYLOAD `fixable` | `pattern Heal matches no value: Action.Heal carries a payload (target: party.Index)` | `write Heal(_) to ignore it, or Heal(target) to bind it (fix writes Heal(_), one _ per field)` | 03 ▸ Unions (**Revision 7 (2026-11-08, thirteenth round 3):** new); S6 catalog's `Heal(_)`; `ldh_grammar_check.check_tree` is this check where it can be decided without types (the union is declared in the same file, and for a bare name no payload-free variant or enum member there shares it; `Action.Heal` is caught too; with no fix text when two unions give the name different arities), and negative tests pin it |
| D-OPTIONAL-UNCHECKED | `w may be none here (spawn in walkers can fail)` | `use spawn … else { }, or if let w = …` | shmup CANNOT, scroller/T:147 |
| D-OPTIONAL-VALUE | `u8? is not a type; only actor references and Dir are optional` | `use a union or a sentinel` | — (**Revision 4:** `Dir?` allowed, rulings ▸ Twelfth round 6) |
| D-REF-ACROSS-WAIT | `w: Walker is held across wait 30, and Walker can be killed (level.ldh:88)` (or `… is spawned from map level2's legend, and level2 is larger than the screen, so the streamer can despawn it`; **Revision 4:** a one-screen map's legend no longer counts, rulings ▸ Twelfth round 1) | `declare it Walker? and narrow after the wait` | review F16; check m6 |
| D-SINGLE-KIND-UNGUARDED | `Ball.pos.y read (or Ball.rest written) in actor Paddle, which neither spawns Ball nor tests Ball.alive` | `wrap it in if Ball.alive { … }, or spawn Ball in this owner first` | review F16; check C2, m6; **Revision 9 (2026-11-09, fourteenth round 1):** writes too, 03 ▸ Single kinds |
| D-NOT-SINGLE-KIND | `Paddle.pos: Paddle has pool paddles, so there is no single slot` | `iterate the pool, or use paddles.first` | check m6 |
| D-PROTOCOL-FIELD-MISSING | `actor Crate conforms to Pushable but has no field cell: Cell` | `add the field, or drop the conformance` | rulings ▸ Third round 1 |
| D-CONST-SPELLING | `const is not a declaration in LoadHigh` | `write let SPEED: fx = 1.5` (fixable) | rulings ▸ Ninth round 1 |
| D-LET-REASSIGNED | `x is a let constant; this assigns it` (also a field of a `let`-bound record) | `declare it with var` (fixable) | rulings ▸ Seventh round |
| D-SCENE-NOT-CURRENT | `Coin can be spawned in Bonus, where Level.won does not exist` | `move the field to a program-wide var, or read it only from Level's own code` | rulings ▸ Sixth round 2 |
| D-PROTOCOL-FIELD-READONLY | `npc.name is read-only through Talkable (declared let)` | `write it through the concrete kind, or drop let from the protocol` | rulings ▸ Fifth round 2 |
| D-TARGETS-SHAPE | `menu targets party: record Member has no hp: u8 field` | `give the record name: text and hp: u8, or build the menu from texts` | check C3; review F14 |
| D-PARAM-READONLY | `body is a read-only parameter of step; it writes body.grounded` | `declare it inout body: State and call step(&body, …)` | review F2 |
| D-EXCLUSIVITY | `step(&party[i], &party[j]): two inout arguments may alias` (also `animate(self, self.body): self is written by animate, and self.body is passed beside it`; **Revision 5**) | `pass one, or split the call` | rulings ▸ 7 |
| D-SHADOWS-FIELD | `local cpu shadows field cpu` | `rename one` | calibration ▸ Tick name clash |
| D-SHADOWS-BUILTIN | `let ticks = 0 shadows the built-in ticks` | `rename it` | 02-grammar |
| D-UNKNOWN-FRAME `fixable` when exactly one name is nearest | `sprite hero has no frame jmup; nearest: jump` (**Revision 5:** was `run3; nearest: run1, run2`, two nearest names, for which the fix has no single edit) | `use jump, or add the frame to the sheet` | 09-assets |
| D-UNKNOWN-NAME | `hurt is not declared; nearest: hurt_t, Hurt` | `declare it, or fix the spelling` | round3/respawn.tick:11 |
| D-AMBIGUOUS-NAME | `step: std.grid.step and std.platformer.step both imported` | `write grid.step or platformer.step` | cli-design |
| D-TEMPLATE-HOLE-NOT-ADDRESSABLE | `template stored in msg has hole {atk * 2}, which has no address` | `let d = atk * 2 first` | rpg/S:154 |
| D-WAIT-ZERO | `wait 0 waits nothing` | `delete it, or yield` | — |
| D-EVENT-CYCLE | `emit Hit → on Hit emits Hit` | `break the cycle` | 04-semantics |
| D-FINALLY-EFFECT | `finally block calls goto` | `finally may only write; move the goto after the race` | review N5 |
| D-ROM-WRITE | `foe_kinds.SLIME.hp is in ROM` | `copy the row into a record first` | shmup/S:69, topdown/S:81 |
| D-WRITES-EXCEED-BUDGET | `blit title_pic writes 360 bytes in 18 entries = 360 + 18 × E in one tick; the budget is B outside a cut` (B and E are the measured constants, 04 §7; a scene that runs `animtiles` adds `, plus 69 on its worst animtiles tick`, **Revision 5**; **Revision 6 (2026-11-08, twelfth round 26):** was `plus 90 when its animtiles step together`, before declarations were staggered) | `wrap it in cut { }, declare the map double, or opt in with allow tear { }` | scroller X7, rpg blit, review F1, rulings ▸ Second round 1; check C7 |
| D-LABEL-SPELLING `fixable` | `Stats(hp = 1): arguments are labeled with :, = assigns` | `ldh fix rewrites it to hp: 1` | rulings ▸ Second round 2 |
| D-MAP-NEEDS-STORAGE | `map level is written by settile at :40 but declares neither ram nor edits` | `map level … ram (80 bytes) or … edits 64` | review F1 |
| D-DOUBLE-WINDOW-ROWS | `map arena is double and 28 rows tall; with hud top 1 and messages rows 4 the window needs 5 more rows than the map's 32` | `shrink the map, or draw the panel on the background or with sprites` | review F1; rulings ▸ Third round 3 (replaces D-DOUBLE-WITH-WINDOW, withdrawn; check m9) |
| D-LINK-TWICE | `link called twice in tick: handler on press a at :12 and script at :30` | `one link exchange per tick; move one into the other` | 04 §10 (link is backlog; the code ships with it; check n3) |
| D-BAND-NOT-TABLE | `band lines 48..144 computes curve * (line - 48) * (line - 48) / 256 per line (≈ 10k M-cycles)` | `precompute into a table and index it by line` | raster/S:33, review F8 |
| D-WRAM-OVERFLOW | `scene Level1 needs 9,120 bytes; 8,192 available. Largest: pool walkers 1,536 (6 × 256)` (a slot never exceeds its 256-byte page, 06 ▸ Data layout; check n4) | `shrink a pool, or move fields to var` | — |
| D-ROM-OVERFLOW | `bank 3 overflows by 1,200 bytes: map level2 (9,000) …` | `put the map in its own bank group (bank level2_data), or split the scene` | scroller banks (**Revision 4:** `bank` takes a named group, rulings ▸ Twelfth round 20, R5) |
| D-ASM-UNDECLARED-ACCESS | `asm present_road writes wCamX, not in writes []` | `add it to writes` | NESFab employs |
| D-ASSET-MISSING | `sprite hero: assets/sprites/hero.png not found` | `add the file, or from "path"` | 09-assets |
| D-ASSET-FRAME-COUNT | `hero.png has 4 frames; the declaration names 5` | `match the declaration to the sheet` | 09-assets |
| D-ASSET-PATH | `picture title_pic: assets/pictures/title.png is not in assets/bg/, assets/sprites/ or assets/tiles/` | `move it to assets/bg/title.png` | gbcli 2efed71 (09 ▸ The pipeline) |
| D-PALETTE-NAME | `palette Red: a palette name is lowercase letters, digits and _ (and not dmg)` | `rename it red` | gbcli 2efed71 (09 ▸ The pipeline) |
| D-ORDER | `handler on press a at :12 comes before field hp at :14` | `fields, then handlers, then the script (ldh fmt --check names it)` | 02-grammar |
| D-LOGIC-SPELLING `fixable` | `and is spelled && in LoadHigh` | `ldh fix rewrites it` | rulings ▸ 6 |
| D-COND-SPELLING `fixable` | `a if c else b is spelled if c { a } else { b }` | `ldh fix rewrites it` | rulings ▸ 6; pong/T:56, battle.tick:33 |
| D-ELSE-ON-NEW-LINE `fixable` | `else must share a line with the } before it` (also `with`) | `ldh fix joins them` | 02-grammar; `ldh_grammar_check` names it (**Revision 9 (2026-11-09):** it had reported `else is a reserved word`), as it names D-CONST-SPELLING for `const` |
| D-MAP-EDITS-OVERFLOW (interpreter, run time) | `map level1 recorded 65 edits; capacity 64` | `map … edits 128` | 05-runtime |
| D-SCENE-SETTING-IN-ACTOR | `hud top 1 is a scene setting; actor Hero cannot declare it` (also `map`, `messages`) | `move it to the scene that shows this actor` | rulings ▸ Twelfth round 19 (the toolchain never silently ignores parsed input); `ldh_grammar_check` and its negative test |
| D-RESERVED-NAME | `proc hud: hud is a reserved word (it opens a scene's HUD declaration, hud top 1)` (also a field `messages: u8`, a local `var on: bool`; any reserved word written as a name, 02 ▸ Lexical rules) | `rename it: draw_hud` | **Revision 9 (2026-11-09, fourteenth round 1):** new, with `hud` and `messages` reserved; S6 finding ▸ Design gaps 8 (`spikes/s6/runs/sonnet/A1/v1.ldh:41`, `proc hud()` called in a scene body), grammar review 2026-11-08 (`messages: u8 = 0` refused); `ldh_grammar_check` names the word where the lexer read it as a scene declaration's keyword, and negative tests pin it. Not `fixable`: the new name is the author's choice, as for D-SHADOWS-FIELD |
| D-ASM-TARGET-TWICE | `asm proc present_road has two gb bodies (the first at line 12)` | `delete one, or tag it for its own target` | **Revision 9 (2026-11-09):** new; grammar review 2026-11-08 (two `gb` bodies parsed and one was ignored, against principle 6); rulings ▸ Twelfth round 20 (R2); `ldh_grammar_check.check_tree` and its negative test |
| D-SPRITE-TARGET-TWICE | `sprite boss names an override for dmg twice ("b.dmg.png", "b2.dmg.png")` | `delete one` | **Revision 9 (2026-11-09):** new; grammar review 2026-11-08 (the same, for `sprite … dmg "a" dmg "b"`); rulings ▸ Twelfth round 20 (R6); `ldh_grammar_check.check_tree` and its negative test |
| D-CALLABLE-NOT-TOP-LEVEL | `task die is declared inside another declaration; fn, proc and task are top level only` (in an actor's or scene's body, or in another callable's) | `move it out, and pass the actor or values it needs as parameters: task die(h: Hopper)` | **Revision 10 (2026-11-09, leaf `umO2Wx`):** new; S6 re-run finding ▸ What the checker caught (Haiku's `task die(…)` inside actor Hopper got D-RESERVED-NAME, whose "rename it" misdescribes a placement error). `ldh_grammar_check` reports it where `fn`, `proc` or `task` starts a member and a name follows; followed by anything else the word is still D-RESERVED-NAME. Negative tests pin both. Not `fixable`: what the moved callable takes as parameters is the author's choice |
| D-MAP-OUTSIDE-SCENE | `bare map in actor Crate names no map: it is the current scene's map only inside a scene's body` (also a top-level `fn`, `proc`, `task` or `let`) | `name the scene, Level.map, or pass the map in as a parameter` | **Revision 9 (2026-11-09):** new; grammar review 2026-11-08 (`let m = map` at the top level parsed); 03 ▸ Asset handles, rulings ▸ Twelfth round 3; 05's `grid.push(self, Dir.right, Level.map)`; `ldh_grammar_check.check_tree` and its negative test |
| W-SEAMLESS-LAG | `goto Level seamless at :41 costs 19,800 M-cycles to change scenes, more than a frame (17,556): the screen holds for 2 frames` | `drop seamless (the change then runs with the display off), or shrink Level's initialization` | rulings ▸ Twelfth round 23 (corrected: a warning, against the full frame), 25; 06 ▸ Budgets |
| W-SEAMLESS-MAY-EXCEED | `goto Shop seamless at :88 fits a frame alone (6,200 M) but may not with the rest of its tick (upper bound 21,900 M)` | `check with ldh measure, or drop seamless` | rulings ▸ Twelfth round 23, 25; the upper bound is loose (S5) |
| W-TICK-OVERRAN | `ldh measure: scene Level, tick 412 took 18,940 M-cycles, over the frame (17,556); the previous frame showed twice` | `see the tick's top statements in the report` | rulings ▸ Twelfth round 25; `ldh measure` only |
| D-KEYS-OPPOSING | `key script holds left and right together at tick 12; phase 1 reads that as neither` (a `test` block's `press`/`hold`, or `--keys`) | `release one before pressing the other` | S0 Qf7 (`s0-mash`); rulings ▸ Twelfth round 16; 04 §3 |
| D-PLATFORMER-CELL-SIZE | `platformer.step reads map level2, which is cell 16; std.platformer needs cell 8 in edition 1` | `declare the map cell 8 (the hero's size is free)` | rulings ▸ Twelfth round 11 (PG-4) |
| D-GRID-CELL-SIZE | `grid.push is passed map world, which is cell 8; std.grid needs cell 16 in edition 1` | `declare the map cell 16` | rulings ▸ Twelfth round 13 (GG-5) |
| D-GRID-MAP-OPEN | `map level2 row 0, column 4 is not solid and Hero can reach it; grid.push would walk off the map` | `make the edge cell solid in the map's tileprops` | rulings ▸ Twelfth round 13 (GG-4) |
| D-TILE-AT-TILESETS | `tile_at(m, …): m can hold level1 (tiles forest) and level2 (tiles cave); a tile kind needs one tileset` | `split the set, or use props_at, which needs none` | rulings ▸ Twelfth round 4, 8 |
| D-RASTER-TARGET | `raster road scroll.z: a band moves scroll.x or scroll.y` | `name one of the targets listed` | rulings ▸ Twelfth round 20 (R3) |
| D-UNKNOWN-TARGET | `sprite boss: nez is not a target; nearest: nes` (also an `asm` body's tag) | `use a target name: dmg` | rulings ▸ Twelfth round 20 (R2, R6) |
| D-ASM-NO-BODY-FOR-TARGET | `asm proc present_road has no body for target nes (it has gb)` | `add a nes """…""" body, or build for dmg` | rulings ▸ Twelfth round 20 (R2); portability audit B20 |
| D-TARGET-ONLY | `reg is in std.hw.gb; this build targets nes` | `move the access into a gb-only asm body, or build for dmg` | rulings ▸ Twelfth round 20 (R1); portability audit C1 |
| D-ANIMTILES-TILESET | `animtiles falls (fall1, fall2, lava1): lava1 is a kind of tileset cave, and fall1 of tileset forest` | `take every frame from one tileset (add lava1's art to forest's strip)` | 04 §7 ▸ Background tile animation (**Revision 5, 2026-11-08**); one tileset also fixes the frames' size, so no separate size check exists |
| D-ANIMTILES-FRAME-PLACED | `map level1's legend places water2, which is frame 2 of animtiles waves; only its base, water, is in video memory` (also `settile`, `tileprops`, `tilepal`, or a second `animtiles`, naming a frame after the base) | `place the base water; it shows each frame in turn` | 04 §7 ▸ Background tile animation (**Revision 5**) |
| D-ANIMTILES-UNEQUAL-LISTS | `animtiles cascade: (falls_top, …) has 2 frames and (falls, …) has 3; the lists step together, so each needs the same count` | `write the common length out, (a, b, a, b, a, b) (c, d, e, c, d, e), or make them two declarations, which the compiler staggers` | 04 §7 ▸ Background tile animation (**Revision 6 (2026-11-08, twelfth round 26)**); `ldh_grammar_check.check_tree` is this check, and a negative test pins it |
| D-ANIMTILES-BASE-TWICE | `water heads a frame list of animtiles waves and of animtiles pond; two schedules would write one tile` (also twice in one declaration) | `merge them into one declaration, or give one a base of its own` | 04 §7 ▸ Background tile animation (**Revision 6**); the rule "a base heads one declaration" was stated with no code |
| D-ANIMTILES-OVER-BUDGET | `scene Cave runs animtiles falls every 4, lava every 5 and gate every 7 (cell 16 each); their rates share no factor, so all three step on one tick once every 140 ticks whatever the offsets: 3 × (64 + E) = 207, over B = 170` (also a group whose one step is over B, and the reset tick of a scene entered by `goto X seamless`: `every base's frame 0 is written at once`) | `give two of them rates with a common factor (falls every 4 and lava every 6 never meet once staggered), drop one, or make one an 8x8 kind (16 + E)`; for the reset, `goto X` with its cut | 04 §7 ▸ Background tile animation (**Revision 5**; **Revision 6 (2026-11-08, twelfth round 26):** was `falls, lava and gate (cell 16 each); all three step together every 24 ticks`, which the stagger now spreads: three every-24s step at s ≡ 0, 23, 22 (mod 24), worst tick 69) |
| D-LOOP-BOUND-NOT-CONSTANT | `while in proc touch has max span_cells(k.box_h), and k is not known at the call at :70` | `pass a top-level let, or write a literal bound` | rulings ▸ Twelfth round 11; 03 ▸ Callables |

**Warnings** (`W-`, compile; `--deny-warnings` promotes): W-INEXACT-LITERAL `fixable` (`0.05 is not exact in fx; using 0.05078125 (13/256); neighbor 0.046875 (12/256)`; raster/S:21,36,65), W-SHIFT-SIGNED-DIVIDE (raster/S:14; not raised for a `fn` whose whole body is one shift, the accepted floor-division spelling, and silenceable at the site, a form the design has not specified yet; rulings ▸ Twelfth round 10), W-TEXT-OVERFLOWS (rpg/S:250), W-INDEX-UNCHECKED, W-OAM-OVERSUBSCRIBED, W-RAW-REGISTER, W-MIXED-U32, W-UNREACHABLE (a statement after `goto`, `return` or `break` in the same block; `goto` diverges, 04 §3, check m4), W-PALETTE-COLORS-MERGE (two colors of a palette are one color in RGB555, which gbcli reaches by truncation; 09 ▸ The pipeline), W-SCENE-INHERITS-SCREEN (a scene with no `map` that writes no background in its first tick shows what the previous scene left; 04 §3 ▸ Lifecycle, rulings ▸ Eleventh round 2). Each has an entry in the same table format in the catalog file; they are listed here by name so the grep test has one place to look.

## Lint catalog (starter)

Lints are on by default at `lint` severity; `--deny` promotes one to an error in CI.

| code | finds | grounded in |
|---|---|---|
| L-VAR-NEVER-MUTATED | `var x is never written after its initializer` (fixable: `let`) | rulings ▸ Seventh round |
| L-COUNTER-WRAP | `-=` on an unsigned field in a handler with no guard (`hp -= 1` while `when hp == 0` is waiting) | shmup/T:138-140 |
| L-KILL-AFTER-AWAIT | `kill` after an `await` in a `when`/`on hit` handler: the trigger keeps firing meanwhile | shmup/T:155-157 |
| L-HANDLER-WAITS | an `on hit`/`on press` handler that waits: triggers during the wait are dropped | shmup/S:27, topdown/S:63 |
| L-HIT-EDGE-WANTS-LEVEL | `on hit` where the body re-checks an invulnerability timer: sustained overlap won't re-fire | shmup/S:28 |
| L-EVERY-AWAIT-CADENCE | `every N { await t() }` where `t` waits M: the effective period is N (not N+M); informs | shmup/T:162 |
| L-LINK-NOT-FIRST | a `link` call in a handler that isn't the owner's first (link is backlog; the lint ships with it) | blocks/T:498-500 |
| L-VAR-RESET-IN-SCENE | a `var` assigned at a scene's start and read only in that scene | blocks/T:479-489, platformer/S:66 |
| L-WAIT-IN-LOOP-NO-GUARD | `wait N` inside a scene loop while a `suspend others` task exists elsewhere (the author may want `suspend`) | topdown/S:22 |
| L-SPAWN-ORDER-DEPENDENCE | two actor kinds whose handlers read each other's `pos` in the same phase | scroller/S:27 |
| L-DIVIDE-IN-LOOP | non-constant `/` or `%` in `every frame` | cost (06) |
| L-SHARED-CURSOR | two `menu` results assigned to one field | rpg/S:133 |
| L-SAVE-WITHOUT-HAS | `restore` with no `has_save` check in the scene | rpg/S:274 |
| L-TEXT-ON-BG-SCROLLING | `text … on bg` in a scene with a moving camera; points at `on fixed` and the second window segment (was `on win`; rulings ▸ Twelfth round 20, R4) | shmup/S:20 |
| L-HARDCODED-MAP | an actor passing a map literal where its scene has a current map | topdown/T:153 |
| L-INEXACT-DEFAULT-FIELD | a field default that is an inexact fx literal (W-INEXACT-LITERAL at a declaration) | raster |
| L-LONG-FILE | a module over 400 lines | house principle |
| L-UNUSED | unused fields, consts, frames, sfx, tests never referenced | — |
| L-MAGIC-NUMBER | the same non-trivial literal three times in one module | strongly typed principle |

Style lints such as L-SATURATE-SCORE are backlog (ruled).

## `ldh fix`

- **Fixes** are the `fixable` diagnostics and lints: each carries an edit; `ldh fix` applies all (or `--only CODE`), re-checks, and refuses to apply a fix whose re-check introduces a new error (reported as `skipped: would introduce D-…`). Output: one line per edit, `file:line code → replacement`. `--dry-run` prints the diff. `--rev` guards against concurrent edits, per file (07-toolchain).
- **What fix never does:** change a numeric result without a `--only` opt-in, delete code, or reorder handlers (order is meaning).
- **Editions.** `game { edition: 1 }` is required and pins the language version; a program is compiled under its own edition. Migrations between editions (`fix --edition N`, Go-fix style) are backlog until an edition 2 exists (ruled).

## `ldh fmt`: one canonical form

- 2-space indentation; one statement per line (the formatter splits `a; b`); `{` on the same line; `} else {`, `} with {` and `} finally {` joined (the grammar requires it, 02-grammar); one blank line between items, none inside handlers shorter than 8 lines; aligned table columns (right-aligned numbers, left-aligned names); map literals untouched; a trailing comma kept in a multi-line argument list and removed from a single-line one; spaces around binary operators and after commas; `&&`/`||` never wrapped before the operator; a line over 100 columns is wrapped after the lowest-precedence operator or after a comma.
- Comments are preserved in place; a comment on its own line stays on its own line.
- Field, handler and script order inside an actor is *not* reordered (handler order is semantic), but the formatter errors (`fmt --check` exit 1 with D-ORDER) when fields follow handlers, since the checker requires fields first.
- The formatter is idempotent and golden-tested on the example games; `fmt --check` is part of `ldh test --std`.

## Error recovery and "fix in one turn"

The learnability spike (S6) measures: given a program with k injected errors, how many `ldh check` → edit turns a fresh agent needs. The design target is one turn for any single diagnostic in the catalog and ≤ 2 for a file with five. What makes that plausible: positions name the item, remedies are concrete, cascades are suppressed, and `--json` hands the agent the exact edit.
