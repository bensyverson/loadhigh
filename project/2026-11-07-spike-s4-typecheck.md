# Spike S4, part 2: the type-and-effect pass over the corpus (2026-11-07)

**Verdict: two of four criteria pass; two fail by the letter of the rules, and both failures point at design gaps rather than at the transcriptions.** The checklist was applied to every line of all twelve transcriptions (criterion vVf, PASS). Three transcription errors were found, each a clear rule broken. The rules that had to be added or changed to type the corpus as written number four, one more than the limit of three (rjE, FAIL by one). Every kernel signature types under the exclusivity rule with no D-EXCLUSIVITY workaround and no copy, which is the evidence R23 asked for; but one kernel *task*, `grid.slide`, cannot type for Sokoban's kinds under the across-a-wait rule's map-legend clause (oDy, FAIL on its first clause, PASS on its second). The corpus contains **no `emit` and no event handler** at all, so R13's list is empty (6vM, PASS, vacuously); the Tick originals had events, and the transcriber, like the design's own Pong, replaced them with waits.

This is a Wizard-of-Oz pass: no checker exists, so parts 3 and 4 of the design ([03-types.md](design/03-types.md), [04-semantics.md](design/04-semantics.md)), as amended by the [rulings](2026-11-07-rulings-design-review.md) through the eleventh round, were applied by hand. The pass ran on Claude Fable 5.1; the transcription (leaf OdINx8, [part 1](2026-11-07-spike-s4-transcription.md)) was dispatched on another model, as the leaf required. The rules as written are the rules; nothing was repaired. Job leaf J5Jrtp.

## Method and coverage

Every file in `spikes/s4/` was read whole, 3,232 lines (`cat spikes/s4/*.ldh | wc -l`; part 1 counted 3,237 before the corpus update), and the pre-registered checklist of [10-risks-spikes.md](design/10-risks-spikes.md) ▸ S4 was applied line by line. **Nothing was sampled.** The nine items, with what each means under the current rules:

| item | rule applied |
|---|---|
| callable keyword vs body | 03 ▸ Callables: a `fn` neither writes non-locals nor calls a proc, `rand`, `spawn` or `play`; a `proc` never reaches a wait; a `task` reaches one |
| proc call position | 03 ▸ Callables: a statement or the whole right-hand side of `let`/assignment; `rand` included |
| `inout` and actor arguments | 03 ▸ Parameters: `inout` on procs only, argument a place, Swift exclusivity against other arguments and against every global, scene or actor field the callee reads or writes, protocol iteration included |
| single-kind reads | 03 ▸ Single kinds: a dominating `spawn K` in the same owner or a `K.alive` guard |
| references across a wait | 03 ▸ Actor references and ▸ Parameters: a `Kind` lives across a wait only if never killed **and** not legend-spawned; a protocol-typed one needs that of every conformer |
| arithmetic result types and `as` | 04 §6's two tables, with the `-`, `*` and mixed-width rows |
| `while` bounded in `fn`/`proc` | 03 ▸ Callables and 04 §4: `max N`; in a task, the count resets at each wait (sixth round 3) |
| protocol conformance | 03 ▸ Protocols: every named field, same type |
| `menu targets` shape | 04 §9: an array of records with top-level `name: text` and `hp: u8` |

Per file, the surface this covered (`grep -cE "^\s*(fn|proc|task) "`, `grep -c inout`, `grep -n while`, `grep -n "menu targets"`, `grep -n emit` over `spikes/s4/*.ldh`):

| file | callables | `inout` params | `&` call sites | `while` | `menu targets` | protocol conformances | `emit` |
|---|---|---|---|---|---|---|---|
| pong | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| round3-respawn | 1 | 0 | 5 | 0 | 0 | 0 | 0 |
| round3-blocks | 5 | 2 | 12 | 1 | 0 | 0 | 0 |
| round3-battle | 9 | 3 | 2 | 4 | 3 | 0 | 0 |
| sokoban | 9 | 0 | 0 | 0 | 0 | 2 kinds | 0 |
| platformer | 4 | 0 | 5 | 0 | 0 | 0 | 0 |
| topdown | 9 | 0 | 2 | 0 | 0 | 0 | 0 |
| scroller | 4 | 0 | 6 | 0 | 0 | 0 | 0 |
| shmup | 5 | 0 | 0 | 1 | 0 | 0 | 0 |
| raster | 3 | 0 | 0 | 0 | 0 | 0 | 0 |
| blocks | 14 | 0 | 10 | 3 | 0 | 0 | 0 |
| rpg | 32 | 4 | 8 | 3 | 3 | 1 kind | 0 |

**What could not be checked.** Where a transcription calls a library form the design never gives a signature for (`grid.tile_at`, `grid.place`, `platformer.solid_at`, `platformer.step`'s report, `blocks.get/fits/fill_row/…`, `topdown.tile_ahead`, `aim`, `rotate`, `angle_between`, `bands.wave_table`, `use_raster`, `set_bgp`; part 1's G-numbered gaps), I took the keyword its use position implies and say so in the log; a call inside a `fn` body assumes a `fn`. The built-ins `abs`, `sign`, `min`, `max`, `clamp`, `rand`, `blit` and `text … at` have no stated parameter or result types in parts 3 and 4 either; where a finding depends on one, the log says which assumption. Test blocks were checked as programs where the rules reach them (arithmetic, calls, `inout` places); their observables (`shown`, `played`, `scx_on_line`, …) are part 1's G12–G49 and were not judged.

**Checklist totals.** Keywords: all 96 callables' keywords match their bodies where the body's calls have a stated or use-implied signature. Proc positions: every proc call (author procs, `rand`, `has_save`, `restore`, kernel procs, ring `push`/`pop`) is a statement or a whole right-hand side; no D-PROC-IN-EXPRESSION. `while`: 11 in the corpus; 6 in procs, all with `max`; 2 in tasks, both `max 8` and legal under the sixth round; 3 in handlers or actor scripts, each waiting on every path. Protocol conformances: 3, all complete. `menu targets`: 6, all over record arrays with top-level `name: text` and `hp: u8`. Single-kind reads: guarded in every program site (by `K.alive`, a handler `when K.alive`, or the owner's own `spawn`); unguarded only inside `test` blocks. References across waits: no local holds one; three task parameters do (sokoban `step`, topdown `interact`, rpg `arrive`), of which the first two meet the legend clause below. `emit`: 0.

Two assumptions I had to make to type anything, applied uniformly: **(A1)** an integer converts to `px` inside a `v2` tuple literal by the same rows that govern it as a binary operand (04 §6: `u8`, `i8`, `i16` convert; `u16`, `u32`, `i32` are D-MIXED-WIDTH), because the design states the conversion only for operands; **(A2)** an explicit `x as px` and `x as fx` exist for integers, because 04 §6's D-MIXED-WIDTH message offers `(x as fx)` as the remedy though the `as` table has no such row. Both belong in the rules.

## Criteria

| id | criterion | result | figure |
|---|---|---|---|
| vVf | checklist applied to every transcription, violation log by rule | **PASS** | 12 of 12 files, 3,232 lines, nine items each; log below: 3 transcription errors, 39 design-gap sites (9 distinct gaps), 32 notes |
| rjE | type-or-effect rules changed or added ≤ 3 across the corpus, each named | **FAIL** | 4 rules are required to type the corpus as written (1 changed, 3 added), plus 3 convenience rules the transcriber invented that a rewrite under existing rules could avoid; named [below](#rules-invented-or-changed) |
| oDy | zero kernel signatures fail to type, and none needed a D-EXCLUSIVITY workaround that costs a copy (R23) | **FAIL / PASS** | clause 1 fails: 1 of 12 used kernel signatures, the task `grid.slide(mover: Gridded, …)`, cannot type for Sokoban's legend-spawned kinds under 03's across-a-wait rule; clause 2 passes: 0 D-EXCLUSIVITY workarounds, 0 copies, in 50 `&` call sites and every actor argument; [table](#kernel-signatures-r23) |
| 6vM | the corpus's `emit` uses listed for R13 | **PASS** (vacuous) | 0 `emit` statements, 0 `on Event` handlers in 3,232 lines; the Tick originals' 3 event sites and what replaced them are [listed](#event-uses-r13) |

A FAIL here changes the design, per the spike's own rule: oDy's failure is a one-clause fix to 03 (gap 1 below); rjE's overshoot is three additions the corpus needs and one of them, equality on records, the design already uses in its own kernel text.

## How entries are classed

- **T** — a transcription error: the transcriber broke a rule that is clear as written.
- **D** — a design gap: the rules do not decide, or decide badly; the transcription is a reasonable reading. Every D is a site; the distinct gaps are numbered in [Design gaps](#design-gaps-that-need-a-ruling) as G-1…G-9 and referenced from the log.
- **N** — a note: legal as written, but a lint or warning the design names would fire, a built-in's unstated type decides it, or the rule's friction is worth seeing.

Each entry is `file:line`, the rule as part ▸ section, what is wrong.

## Violation log, by file

### pong.ldh (170 lines): 0 T, 0 D

- N :112–:166 — 03 ▸ Single kinds. Tests P3–P7 read `Ball.pos`, `Ball.vx` with no `Ball.alive` guard and no `spawn` in the test block. The rule names "the same owner"; a `test` is not an owner, so the rules do not say whether D-SINGLE-KIND-UNGUARDED fires in tests. Same in sokoban, platformer, topdown, shmup, scroller, rpg tests. Part of G-9.
- N :42 — 04 §6. `vx = -vx`: unary minus has no row; assumed the operand's type.
- Everything else types: :23 `px`; :44 `u8 % 4`, `vx += sign(vx)` in `i8`; :49–:50 `px += i8` compound; :60 `b` across `wait 60` and `wait until` is legal (Ball never killed, not legend-spawned); :67 `rand` as a whole right-hand side; :22 the guard the rule asks for.

### round3-respawn.ldh (72 lines): 0 T, 0 D

- `proc control(h: Hero)` (:29) writes through `&h.vel`, `&h.body`, `&h.pos`: a field of an actor parameter is a place (03 ▸ Parameters: "a variable, field, element or `self.field`"); three disjoint fields, no overlap. :41 `loop { control(self); yield }` waits. :51 `min(vel.y + 0.25, 4)` is `fx`; :52 `pos += vel`; :64 `clamp(pos.x + 8 - 80, 0, 128 * 8 - 160)` is `px` with a folded literal. The cut body (:60–:65) only writes.
- Coverage note: the excerpt has no scene that spawns `Hero`; it stands alone as part 1 says.

### round3-blocks.ldh (111 lines): 0 T, 1 D site

- D :57 — 04 §6 ▸ Rounding, the `as` rows. `(held.right as i8) - (held.left as i8)`: no row converts `bool` to an integer (part 1's G53). **G-7.**
- N :22 — `var field: Playfield` with no initializer; 03 says fields and parameters write their types and 04 says `var`s take their initializers at power-on; whether a `var` may omit one is unstated (also round3-battle:15–:16, rpg:64, :68).
- N :24, :25, :39 — `blocks.fits` is called inside two `fn` bodies and an `if`, so it must be a `fn`; `std.blocks` states no signature (G16). Assumed `fn` (it reads a `ram` map).
- N :7 — 03 ▸ Scopes. `use std.blocks { Playfield }` then `blocks.fits`: the rule says `use m { X }` brings `X`; whether `m.` stays usable is unstated (also sokoban:7, rpg:7). Part of G-9.
- Types: :27/:34 `inout` on procs, `while k < 3 max 3`; :60 `(das - DAS_FIRST) % DAS_REPEAT == 0` is `i16 % u8 → i16` compared, no `as` needed; :61–:75 `try_move(&p, …)` whole right-hand sides, `&p` a local; :94–:107 `blocks.settle(&field, …)`, `full_rows(field, &full)` (a read and a disjoint `inout`), the `wait 4`s hold no `inout`; :108 `u32 * u32 → u32`.

### round3-battle.ldh (164 lines): 0 T, 4 D sites

- D :34, :40, :59 — 04 §6 ▸ Result types. `act == Choice.Pick(index: 0)`: the table defines `==` for `bool`, enums, `text`, `v2`, `vel2`; 04 §9 grants `c == back` by example; `==` against a payload variant is undefined (G7). **G-2.**
- D :46 — 04 §6 ▸ Rounding, the `as` rows. `j as spells.Row`: no row converts an integer to an enum or a table row (G37); 03 ▸ Arrays says `arr.Index` casts exist and that `Index` "mirrors" `tbl.Row`, which implies this and does not state it. **G-7.**
- N :130–:131 — 03 ▸ Arrays. `order[j - 1]`: `u8 - u8` is `i16` under the subtraction rule, so the index is `i16`; 03 never states an index type, so this is legal, but the rule makes every `arr[i - 1]` a signed index (also rpg:204, :497).
- N :32 — 04 §9. `disabled [if potions == 0 { 2 } else { 4 }]` with 4 past the last item (G8): the rules do not say what an out-of-range `disabled` index does.
- Types: :73 `hurt` has its `as u8`; :92 `atk * 2 - def + r` is `u16`, then `i32` (signed one width up from `u16`), then `i32`; the `as u8` is present (03:18's "`atk * 2 - def` is `i16`" is stale under the current table, harmless); :143 `while i < 2 max 8` in a task is legal under the sixth round's rule 3; :155 `for k in 0..n` is not a `loop`/`while`, so loop-must-wait does not reach it; :35/:52/:60 `menu targets` over `Foe` and `Member` records with top-level `name`/`hp`.

### sokoban.ldh (229 lines): 0 T, 8 D sites

- **D :127 — 03 ▸ Actor references, applied through ▸ Parameters ("a task may take one and write it across waits, under the across-a-wait rule above").** `await grid.slide(h, d, 8)` inside `task step(h: Hero, d: Dir)` holds `h` across a wait. `Hero` is never killed, but it **is spawned from a map legend** (`'@': floor spawn Hero`, :18), and the rule counts a legend-spawned kind as killable because the streamer despawns map-spawned actors behind the camera. By the letter this is D-REF-ACROSS-WAIT. The reason does not hold here: 05 ▸ Spawn points says "in a one-screen map every point spawns at scene start", and no despawn exists on a one-screen map. The same clause condemns the kernel's own `grid.slide(mover: Gridded, dir, frames)` (05 ▸ std.grid, a task over a protocol): a `Gridded` held across its waits requires that no conforming kind is killed or legend-spawned, and both of Sokoban's kinds are legend-spawned. Also topdown:81/:146. **G-1.**
- D :117 — 04 §6 ▸ Result types. `any(Pushable, it.cell == ahead(from, d))` compares two `Cell` records; `==` on records is undefined. 05 ▸ std.grid writes `any(Pushable, it.cell == d)` itself. Also tests :175, :199–:202, :213. **G-2.**
- D :90 — 03 ▸ Asset handles ("compile-time names") and the ninth round's rule 2 (`LEVELS[level_no]` indexed once, in the scene's `map` declaration). `fn level() -> map { return LEVELS[level_no] }` returns a map handle at run time and :88/:118 pass it to `grid.tile_at` and `grid.push`. By the letter it does not type; but the scene's chosen map has no other name an author can pass to a kernel. Part 1 asked for this to be read as a finding about the ruling. Also scroller:82, topdown:98, and blocks:111 (`Playfield(source: well, …)`, a handle in a record field). **G-3.**
- D :88 — 03 ▸ Asset handles. `grid.tile_at(level(), c) == cells.target` compares a tile value to a tile name; tile names have no run-time type and no `==` (G13). Also topdown:127/:152, rpg:286/:293/:294, blocks:70/:233/:283. **G-4.**
- D :137–:138 — 03 ▸ Single kinds. `grid.place(Hero, m.from)`, `face(Hero, m.dir)`: the rule gives `K.field` and `K.alive`; a single kind's bare name as an actor-reference expression is not stated (G28). Also topdown:87, :148. **G-5.**
- N :7 — `use std.grid { Cell, Gridded, Pushable }` then `grid.push` (scoping, as round3-blocks:7).
- N :131, :134 — `Level.history.pop() else { return }` narrows the ring's `T?` as 03 requires; `grid.at` in an `if let` condition is assumed a `fn` (it only walks the protocol set).
- Types and effects that pass: :55/:63 both conformances complete (`cell: Cell`); :118 `grid.push(h, d, …)` passes exclusivity (`push` writes every `Pushable.cell`; `Hero` is `Gridded` and not `Pushable`, 05's own case); :82 `face` is a proc because it writes `h.frame`/`h.flip`; :96 `on press b { undo() }` a proc statement; :102 `wait until solved()` a `fn`; :112 `Level.moves` qualified from a top-level proc while `Level` is current; :140 `Level.moves -= 1` in `u16`.

### platformer.ldh (261 lines): 0 T, 0 D

- The kernel calls are 05's example verbatim: :69 `platformer.control(&vel, &body, HERO_BODY)` as a statement, :70 `let hit = platformer.step(&self.pos, &vel, &body, HERO_BODY, level)` as a whole right-hand side with three disjoint `inout` fields of `self`, :74 `animate(self)` alone (the D-EXCLUSIVITY example avoided as 05 says).
- :58 `on hit Walker as w when !dead && !w.squashed` writes `w.squashed` with no wait in the body; `Walker` is killed (:132) so no `Walker` reference may cross a wait, and none does. :73 `Level.won = true` from an actor is the qualified form; `Hero` only lives in `Level`. :77 the script's loop waits first. :85–:86 `fx` and `px += fx`. :138 `settile` on a `ram` map. `Hero` is legend-spawned and never killed, and no `Hero` reference is held across a wait (`animate` is a proc), so the G-1 clause does not bite here.
- N :107, :110 — `h.anim = none`, `h.anim != hero.run`: the `anim` field's type, and `none` on it, are unstated (G5; also topdown:113, rpg:279).

### topdown.ldh (306 lines): 1 T, 11 D sites

- **T :190–:196 — 03 ▸ Single kinds ("spawning a single kind a second time while its slot is live fails like a full pool") with 05 ▸ Spawn points ("in a one-screen map every point spawns at scene start").** `room1`'s legend spawns `Hero` (`'@'`, row 11 of the map) and `OldMan` (`'M'`, row 5), and `scene Room1`'s script also runs `spawn Hero(pos: arrive, facing: arrive_facing)` and `spawn OldMan(pos: (64, 40))`. Whichever spawn of each kind runs second fails silently (the statement form); under 05's wording the legend's points spawn with the map at scene start, so the script's spawn is the loser, `arrive` and `arrive_facing` never apply, and test A5's "arrives facing away" cannot pass. Either order is a transcription error: two spawn sources for one single kind leave the program's meaning to an order the author did not choose. The checker accepts the program; the rules decide the behavior. `Room2` is fine (its legend spawns nothing). A lint could catch this statically: a single kind spawned both by the scene's map legend and by a statement in that scene.
- D :84, :109 — 03 ▸ Enums. `Dir.none_held`: `Dir` is the built-in `{up, down, left, right}`; the member does not exist, so `current_dir` does not type. The transcriber flagged it (G34): a "no direction" value is needed, `Dir?` is refused (D-OPTIONAL-VALUE), and a user enum would lose `Dir`'s unit-`v2` arithmetic that :120 and :142 rely on. **G-6.**
- D :179 — `Dir.from(k)`, an integer to an enum (G37). **G-7.**
- D :163 — `c == Choice.Pick(index: 0)`, union equality. **G-2.**
- D :98 — `fn room_map() -> map`, a run-time map handle. **G-3.**
- D :81, :146 — `task interact(h: Hero)` holds `h` across `await talk_old_man()` and `await say`; `Hero` is legend-spawned in `room1`, so by the letter D-REF-ACROSS-WAIT, as sokoban:127. **G-1.**
- D :87, :148 — `OldMan` as an argument (`touches_after(self, d, OldMan)`, `faces_near(h, OldMan)`), under an `OldMan.alive` guard in the same `&&` or the enclosing block. **G-5.**
- D :127, :152 — `t == room_tiles.door_locked`, `t == room_tiles.sign`: tile values compared. **G-4.**
- N :89, :183 — `topdown.move(&self.pos, d, 1, room_map(), room_tiles)` extends 05's `move(&pos, level, props)` with a direction and a speed; the `inout` and the actor-free argument list pass exclusivity either way.
- Types that pass: :120 `h.pos + d` (`v2 + Dir`), :142 `h.facing * 4` (`Dir × int → v2`); :176–:178 `rand` as whole right-hand sides, `wait w` on a `u8`; :182 `repeat 32` with a `yield`, the outer `loop` always passing `wait w`; :197/:208 `Hero.alive && Hero.pos.y < 0` guarded in the expression; :200/:211 `cut fade 16 { goto Room2 }`, 05's own room-change form.

### scroller.ldh (294 lines): 0 T, 1 D site

- D :82 — `fn level() -> map`, passed at :136, :138, :162. **G-3.**
- N :185 — 04 §6 ▸ Result types. `vel = (sign(dx) * 0.5, sign(dy) * 0.5)` with `dx: i16`: if `sign` returns its operand's type, `i16 × fx` is D-MIXED-WIDTH (only `i8` mixes with `fx`); if it returns `i8` (its range is −1…1), it types. `sign`'s result type is stated nowhere. Part of G-8.
- N :184 — `max(abs(dx), abs(dy)) * 2` is `i32` under the `*` widening rule (`i16` × literal), so `repeat steps` takes an `i32` count; no rule restricts `repeat`'s count type.
- N :182 — 04 §4 loop-must-wait. `loop { repeat 2 { … repeat steps { pos += vel; yield } … } }`: the only waits are inside a `repeat` with a non-constant count, which a conservative path analysis treats as possibly zero iterations. How a non-constant `repeat` counts toward "a primitive wait on every path to the head" is unstated. Dynamically `steps ≥ 64` for every legend lift.
- Passes: :132 `proc control(h: Hero)` with :134 `if let l2 = l { platformer.ride(&h.pos, l2) }` (an `inout` field and a distinct `Lift`), :135–:136 control/step as in the platformer; :145 `lift_under` returns a pool element that is used within the tick (Lift is legend-spawned in a streamed map, so a `Lift` may not cross a wait, and none does); :204 `every frame when Hero.alive { … Hero.pos.x … }` uses the handler guard as the single-kind guard; :212 `spawn Hero(pos: START)` once, no `'@'` in the legend; Walker killed, never held across a wait.

### shmup.ldh (379 lines): 0 T, 0 D

- N :135–:136 — 03 ▸ Single kinds. `if !Ship.alive { return }` then `Ship.pos`: an early-return guard. 03 lists four narrowing forms (`let … else`, `if let`, `match`, `if s != none { … }`) and says `K.alive` is "flow-typed within one block like a `Kind?` test"; TS-style flow typing accepts early return, the list does not name it. Part of G-9.
- N :151, :164, :183 — 03 ▸ Numbers, L-COUNTER-WRAP. `on hit Shot as s { kill s; hp -= 1 }` on a `Dart` with `hp: u8 = 1`: two shots overlapping it in one phase 4 wrap `hp` to 255 and the dart becomes nearly immortal. This is exactly the bug class the lint is named for (shmup/T:138 in 03), reproduced in the transcription; the lint, not the type, catches it.
- N :248 — `star_y -= 1` on a `u8` is an *intended* wrap (a 256-pixel scroll); the same lint would flag it. A lint that accepts a marked wrapping form would avoid the false positive.
- N :193–:195 — `56 * age` with `age: u16` is `u32` (the comment says `u16`; the design's example had a `u8` age); `/ 120` stays `u32`; `as px` is assumption A2. Types.
- N :255 — `for x in [24, 48, 72, 96, 120] { spawn Dart(pos: (x, -16), x0: x) … }`: a `u8` into a `v2` component and a `px` field, under assumption A1.
- N :188 — `pal = if flash > 0 { flash_pal } else { none }`: `none` as a palette value (G44), type unstated.
- Passes: :74 the `on press a` loop waits every iteration; :81–:84 `kill b` through the hit binding; :86–:91 `fx` conditionals, `clamp(pos.x + dx, 0, 144)` in `px`; :111/:137 `spawn … else { return }` inside procs (a proc may spawn; a `fn` may not); :155 `x0 + sin(age, 120) * 24` is `px + fx`; :200 `speed * dir` is `fx × i8 → fx`; :228 `{HEARTS[lives]}` in a template shown at once; :239 `text "PAUSE" … on win` at row 9 under a top HUD, the second window segment of 04 §7; `Boss`/`Ship` singles spawned once each.

### raster.ldh (191 lines): 0 T, 0 D

- N :38 — 04 §7, D-BAND-NOT-TABLE ("`line` only as an index, not in open arithmetic"). `WAVE[(line + t) & 31]`: index arithmetic on `line`. The rule's own allowed example is `sin(line + t, 32)`, so `line + t` as an index is in; whether `& 31` on it still is, the boundary does not say. The intent (no per-line multiply) is met.
- N :85 — `actor Rival 8x8 {` with no `sprite` (a logic-only actor): no rule says a kind needs one.
- N :70, :117, :134 — `acc as px`, `lo as px`, `LAP as px`: assumption A2 (integer to `px` by explicit `as`).
- Passes: band expressions are pure (they read `t`, `curve`, `sky_x`); :63 a per-frame conditional over two tables indexed by `line`; :66 a `fn` with a `for` over a table (bounded); :80 `(curve as fx) * car_speed / 8` is `fx` and `pos.x -= fx` compound; :113 `proc show_rival(a: Actor, …)` writes `visible` and `pos` through the root protocol (no `let` fields) and reads the `rivals` pool, which the `self` argument is not in; :118 `96 * 20 / (max(d, 0) + 20)` folds to `px ÷ px`, defined and costed; :124–:126 `u32` arithmetic; :138 `(sky as i16) as! u8` explicit; :43/:141 full-screen `blit` in the scene's first tick, inside the implicit cut.

### blocks.ldh (407 lines): 1 T, 6 D sites

- **T :261 — 04 §6 ▸ Result types, the `*` row and the mixed-width `px` row, under assumption A1.** `b.pos = (112 + c.x * 8, 16 + c.y * 8)` with `c.x: u8`: `u8 * 8` is `u16` (the next width up), `112 + u16` is `u16`, and `u16` with `px` is D-MIXED-WIDTH ("`u16` ≥ 32,768 can't convert"). Eight lines earlier (:253) the transcriber did it right: `(Play.px + (c.x as i8) + 1) * 8` is `i16`, which converts. Fix: `(c.x as i8) * 8`, or `as px`. The rule is clear; the trap is that `*` widens `u8` past what `px` accepts, so an author must think about width on every multiplied coordinate.
- D :254, :262 — 03 ▸ Asset handles. `b.frame = Play.kind as u8`: a frame name is a sprite-scoped compile-time name; assigning an integer to `frame` is undefined. The spec needs seven frames chosen by piece kind. **G-4.**
- D :70, :233, :283 — `tile_of(k) = (k as u8) + 3`, `blocks.get(…) != 0`: tiles as numbers (G13). **G-4.**
- D :111 — `Playfield(source: well, …)`: a map handle as a record field value. **G-3.**
- N :63 — 03 ▸ Arrays, W-INDEX-UNCHECKED. `shapes[(k as u8) * 4 + rot]`: the `*` rule makes the index `u16`, and a non-constant `u16` index into an array ≤ 256 long earns the warning; `as u8` on the sum (interpreter-checked) silences it. The same at rpg:229. A design consequence worth knowing: every table-row computation of the form `kind * N + offset` warns unless cast.
- N :117–:118 — 03 ▸ Scopes. Scene fields named `px` and `py`, where `px` is a type name (the type was renamed from `pos` to dodge `pos: pos`); whether types and values share a namespace is unstated. Nothing in the file uses the type `px`.
- N :104 — `let c = await menu …` with `c` unused (a lint); :7 scoping as above; :233/:283 `blocks.get` assumed a `fn` (called in `fn` bodies).
- Passes: :132–:147 DAS as `press` handlers above the `every frame` lock check (the S4 list's named case), their `while` loops waiting on every path; :197 `while i > 0 max 6` in a proc; :198 `bag.rand(0, i)` as a whole right-hand side; :193/:211 `next_kind`/`spawn_piece` are procs (`rand`, scene writes) called as whole right-hand sides; :227 `fits` is a pure `fn` reading `Play.field`; :244 `(Play.rot + dr) % 4`; :246 `Play.px - 1` is `i8` (same signedness); :253 `i16` into `v2`; :277/:279/:298–:306 `blocks.set/commit/fill_row/…(&Play.field, …)` with a scene-field place and value arguments, no `inout` across the `wait 4`s; :308–:310 `u32`, `as u16`, `as u8` explicit; T1's `1 << (k as u8)` in `u8`.

### rpg.ldh (648 lines): 1 T, 8 D sites

- **T :454–:455 — 04 §6 ▸ Result types (`-` on two unsigned operands) and 03 ▸ Numbers (D-NARROWING).** `let r = rand(0, n - 1)` with `n: u8`: `n - 1` is `i16`, so `r` is `i16` under any reading of `rand`'s signature, and `nth_living_member(r)` takes `k: u8`. Fix: `rand(0, (n - 1) as u8)`. This is the subtraction rule doing what it was designed to do, on a line that cannot underflow.
- D :317, :554; tests :588–:590 — union equality (`Choice`, `Fighter`). **G-2.**
- D test :612 — `hero_cell == Cell(x: 9, y: 4)`, record equality. **G-2.**
- D :286, :293, :294 — `here == world_tiles.grass` etc., tile values. **G-4.**
- D :536 — `blit(foe_kinds[f.kind].art, 1 + (i as u8) * 6, 2)`: `(i as u8) * 6` is `u16`; if `blit`'s column is `u8` this is D-NARROWING. `blit`'s parameter types are unstated. Part of G-8 (would be a T under a stated `u8`).
- N :229 — `foe_names[(k as u8) * 3 + seen[k as u8]]`: `u16` index, W-INDEX-UNCHECKED (as blocks:63).
- N :204, :497 — `order[j - 1]`, `XP_NEXT[m.level - 1]`: `i16` indexes (as round3-battle:130).
- N :160 — `proc heal(inout m: Member, n: u8) { m.hp = min(m.max_hp, m.hp + n) as u8 }`: `+` on two `u8` does not widen (only `-` and `*` do), so `m.hp + n` can wrap before `min` sees it; with the spec's values (hp ≤ 60, n ≤ 30) it cannot. The asymmetry is by design; it is worth one line in 04 §6 saying so.
- N :525–:527 — `hud bottom 4` with `messages rows 3 at row 11`: a message box *above* a bottom HUD, both on the window. 05 ▸ HUD lays out a box after a *top* HUD's rows; the bottom case (WY moves up to 88 while the box is open) is not described. Layout, not type.
- N :535–:537 — three 48×48 `blit`s in `Battle`'s first tick: 3 × 6 rows × (6 + E = 5) = 198 byte-equivalents, over B = 170 (tenth round 3). Legal only because a scene's first tick runs inside the implicit cut (04 §7); a blit added after the first `wait` would be D-WRITES-EXCEED-BUDGET.
- N :64, :68 — `var party: Member[2] saved`, `var foes: Foe[3]` with no initializer (records holding `text`).
- Passes, and the S4 list's named cases: :75–:82 `Fight(target: foes.Index)`; :158 `hurt(&foes[t].hp, d)` (:394, :400) with an element-field place; :356/:372/:380 `menu targets foes`/`party` over records with top-level `name`/`hp`; :465 `while i < 2 max 8` legal under the sixth round; :201/:204 bounded `while`s in a proc; :245 `task msg(t: text)` and every template passed to it (:395, :401, :410, :419, :433, :440, :456, :515, :520) has only addressable holes (fields, element fields, locals, parameters), as 03 ▸ Templates requires of a stored template; :260–:274 `Hero` is **statement-spawned** (:335) and never killed, so `await grid.slide(self, …)` and `await arrive(self)` are legal, unlike Sokoban's; :266 `grid.push(self, …)` passes exclusivity (no `Pushable` kind exists); :406 `match a` covers all six variants; :431/:438 `heal(&party[target], 20)`; :476/:519 `build_order(&order)`, `level_up(&party[i])` as whole right-hand sides; :330 `every frame when Hero.alive`; :548–:563 `has_save`, `restore` as whole right-hand sides, `await menu […]` as a statement.

## Rules invented or changed

The criterion counts type-or-effect rules that had to be *changed or added* for the corpus to type. I separate the rules the corpus **requires** (no spelling under the existing rules does the job) from the rules the transcriber **invented for convenience** (a rewrite under existing rules would do, at some cost in lines).

**Required: 4** (1 changed, 3 added):

1. **Changed: the across-a-wait rule's map-legend clause** (03 ▸ Actor references). As written, a legend-spawned kind counts as killable. Sokoban cannot call its own kernel task `grid.slide(self, …)` under it, nor can topdown's `interact(h: Hero)`; and 05's `grid.slide` signature is itself untypable for any game whose `Gridded` kinds come from a legend. The fix that matches the reason: a legend-spawned kind counts as killable **only when the map is larger than the screen** (streamed, which is where 05's despawn lives); in a one-screen map every point spawns at scene start and nothing despawns. Sites: sokoban:127, topdown:81/:146; the kernel: 05 ▸ std.grid `slide`, ▸ std.topdown `talk`.
2. **Added: `==` and `!=` on records**, field by field, when every field is itself comparable. Sokoban's `it.cell == …` (which 05 ▸ std.grid writes), and the tests' `Hero.cell == Cell(…)`, `hero_cell == Cell(…)`. Sites: sokoban:117, :175, :199–:202, :213; rpg:612.
3. **Added: a name for the scene's chosen map that an author can pass to a kernel** (03 ▸ Asset handles, ninth round 2). The transcriptions wrote `fn level() -> map { return LEVELS[level_no] }`, a run-time handle, which the rules refuse; nothing in the rules names the map `map LEVELS[level_no]` picked. Either handles become run-time values (a ROM pointer; `blit(foe_kinds[k].art, …)` at rpg:536 wants the same for pictures) or the scene's map gets a name (`map` bare inside the scene, `Level.map` outside, like scene fields). Sites: sokoban:90, scroller:82, topdown:98, blocks:111.
4. **Added: asset names as run-time values, at least tiles and frames by index.** Blocks needs `frame` chosen by piece kind (7 frames) and tiles `bI…bL` by kind; Sokoban, topdown and the RPG compare a read tile to a tile name, which needs tile names to be a comparable value type (this one is entangled with G6, since the tile read itself is unspecified and its return type decides). Sites: blocks:70, :233, :254, :262, :283; sokoban:88; topdown:127, :152; rpg:286, :293, :294.

**Convenience: 3** (a rewrite under existing rules avoids each):

5. **Integer to enum or table row** (`Dir.from(k)` topdown:179; `j as spells.Row` round3-battle:46): a `match` over the integer does it in four arms.
6. **`bool` to integer** (`held.right as i8` round3-blocks:57): an `if` does it.
7. **A "none" member on `Dir`** (`Dir.none_held` topdown:84/:109): an author enum plus a conversion to `Dir` at the one place arithmetic needs it does it, at the cost of the `Dir` arithmetic shortcut.

Also the **two assumptions** above (A1 tuple-component conversion, A2 explicit `as px`/`as fx`), which are restatements the rules imply rather than additions, and **union equality** (round3-battle:34/:40/:59, topdown:163, rpg:317/:554/:588–:590), which `match` and `is` already cover for every site and which I therefore count under neither heading; if Ben wants `==` on union values, it belongs with rule 2.

**Verdict on rjE: 4 > 3, FAIL by one.** If rule 4 is read as a library-signature matter (the return type of the still-unspecified tile read, G6) rather than a type rule, the count is 3 and the criterion passes at its limit; I do not think that reading survives blocks' `frame = kind as u8`, which is a type question with no library in it.

## Kernel signatures (R23)

Every kernel signature of 05 the corpus uses, checked against 03 ▸ Parameters and ▸ Exclusivity at each call site. "Copy" means a D-EXCLUSIVITY workaround that copies a record to split an overlap.

| signature (05) | keyword | call sites | types? | D-EXCLUSIVITY workaround / copy |
|---|---|---|---|---|
| `platformer.control(&vel, &body, cfg)` | proc | platformer:69, scroller:135, respawn:30 | yes | none / none |
| `platformer.step(&pos, &vel, &body, cfg, map) -> report` | proc | platformer:70, scroller:136, respawn:31 | yes (report shape invented, G29) | none / none |
| `platformer.ride(&pos, lift)` | proc | scroller:134 | yes (an `inout` field and a distinct `Lift`) | none / none |
| `platformer.solid_at`, `tile_at` | invented (G30, G6) | platformer:122, scroller:162, tests | assumed `fn` | — |
| `grid.push(mover: Gridded, dir, map, props) -> bool` | proc | sokoban:118, rpg:266 | yes; the protocol-iteration check (`push` writes every `Pushable.cell`) passes: neither mover is `Pushable` | none / none |
| **`grid.slide(mover: Gridded, dir, frames)`** | **task** | sokoban:127, rpg:268 | **rpg yes; sokoban no**, by 03's legend clause (G-1): `Hero` and `Crate` are legend-spawned, so no `Gridded` may be held across `slide`'s waits | none / none (the failure is a lifetime rule, not exclusivity) |
| `grid.at(cell) -> Gridded?` | unstated; `fn` by use | sokoban:134 | yes | — |
| `grid.face(mover: Gridded, dir)` | unstated; proc by use | rpg:278 | yes | none / none |
| `grid.place`, `grid.tile_at` | invented (G27, G6) | sokoban:134, :137, :88; rpg:285 | assumed | — |
| `topdown.move(&pos, map, props)` (+ dir, speed in the corpus) | proc | topdown:89, :183 | yes | none / none |
| `topdown.talk(npc: Talkable)` | task | unused (G32) | would fail as `slide` does: `OldMan` is legend-spawned | — |
| `shmup.flicker()` | proc | shmup:249 | yes | — |
| `shmup.offscreen(a: Actor) -> bool` | `fn` by use | shmup:127 | yes | — |
| `blocks.set(&field, x, y, t)`, `blocks.commit(&field)` | proc | blocks:277, :279, :299, :302, :306; round3-blocks:94–:107 | yes; `&Play.field` is a scene-field place, other arguments values | none / none |
| `battle.turn_order(&order, fighters)`, `battle.damage` | proc | unused (the RPG writes its own `build_order`) | `fighters`'s type is unstated | — |
| `menu targets arr` (built-in, 04 §9) | task | round3-battle:35, :52, :60; rpg:356, :372, :380 | yes, all six over records with top-level `name: text`, `hp: u8` | — |
| the author's `inout` procs: `hurt`, `heal`, `level_up`, `build_order`/`by_speed`, `try_move`, `try_rotate` | proc | 9 sites | yes; places are locals, elements, element fields | none / none |

The S4 list's named cases all type: `while i < 2 max 8` (under the sixth round), `Fight(target: foes.Index)`, `hurt(&foes[t].hp, d)`, `menu targets foes`, `map well … ram double` with the panel on the background, DAS as a `press` handler above the lock check, `Crate: Gridded, Pushable`. **R23's own question, whether `inout` with exclusivity is expressive enough without aliasing workarounds, has a clean answer from this corpus: 50 `&` call sites and every actor argument pass with zero workarounds and zero copies.** The one kernel failure is the reference-lifetime rule (G-1), which exclusivity does not touch.

## Event uses (R13)

**Observed: zero `emit` statements and zero `on Event(…)` handlers in the corpus** (`grep -n emit spikes/s4/*.ldh` and `grep -nE "^\s*on [A-Z]" spikes/s4/*.ldh` both print nothing; 3,232 lines). This could have been non-zero: the language has `emit`, and the Tick originals used it. In the Tick-notation originals (`grep -rnE "\bemit\b|^\s*on [A-Z]" project/bakeoff --include="*.tick"`):

| original | event | what the transcription does instead |
|---|---|---|
| pong.tick:31–32 `emit Scored(cpu_side = …)`, :53 `on Scored(cpu_side)` | the ball reports a point | the scene script's `wait until b.pos.x <= -8 \|\| b.pos.x >= 160`, then scores inline (pong.ldh:71–:72); this is 01-language.md's own Pong, which made the same replacement |
| shmup.tick:237 `on Start:`, rpg.tick:260 `on Start:` | a button, not an event | `on press start` |
| sokoban.tick:62–63 `on B:`, `on Select:` | buttons | `on press b`, `on press select` |

The Rules-notation originals used events more (`emit Hurt`, `Died`, `Coin`, `DoorOpens`, `Commit`, `Arrived` in shmup, platformer, scroller and rpg `.rules`); every one became a `wait until` on a flag (`wait until body.hurt || killed`, `wait until hit`, `wait until won`) or a direct proc call (`take_coin`, `exit_level`). So the corpus gives R13 **no evidence either way**: the risk row's "transcriptions' event uses listed" is met by an empty list, and S2's event-order case (an `emit` from one handler entering a second that waits and resumes in its own slot) remains R13's only test. A fair reading is also a learnability note for S6: given waits, neither the design's author nor the transcriber reached for an event in twelve programs.

## The arithmetic rules in practice

The corpus is the first body of code written under 04 §6's widening rules, so what they did is worth recording beside the violations:

- **The subtraction rule caught one real error** (rpg:454) and made three indexes signed (`arr[j - 1]`, round3-battle:130, rpg:204, :497), which the rules allow but a reader may not expect. It never produced a false positive in the corpus: every `hp - d` and `max(0, …)` had its `as u8`.
- **The multiplication rule caught one real error** (blocks:261, `u16` into `px`) and produced two W-INDEX-UNCHECKED warnings on table-row arithmetic (blocks:63, rpg:229), one `i32` loop count (scroller:184), and one possible D-NARROWING at a built-in whose signature is unstated (rpg:536). The pattern `small_enum * constant + offset` as an index is common in table-driven games and will warn every time; `ldh fix` could offer the `as u8` since the bound is provable from the enum's size.
- **Addition does not widen** (rpg:160), so `a + b` on two `u8` wraps where `a - b` would have been widened; the asymmetry is deliberate (counters) but deserves a sentence in 04 §6, since an author who has learned the `-` rule will assume `+` matches.
- **Mixed `fx`/`px` arithmetic never needed an `as`** anywhere an `i8` or a literal was the integer side (18 sites), which is what the design intended; the two places that needed a cast (raster:70, :134 `u16 as px`) had one.
- **L-COUNTER-WRAP** would fire on shmup:151/:164/:183 (a real bug, the design's cited class) and on shmup:248, raster:42 (intended wraps): the lint needs a way to say "wrapping is meant".

## Design gaps that need a ruling

Each is one question a non-specialist can answer; the recommendation is mine.

- **G-1. Should an actor that a one-screen map's legend placed count as "might disappear" for the rule that forbids holding it across a wait?** Today the rule says yes for every legend, because big scrolling maps remove actors that fall behind the camera; but a map that fits on the screen never removes anything, and the rule as written stops Sokoban from calling its own `grid.slide`. *Recommend:* only maps larger than the screen count. Sites: sokoban:127, topdown:81/:146; 05 `grid.slide`, `talk`.
- **G-2. May two records be compared with `==`?** Sokoban asks whether a crate's cell equals a target cell, and the design's own kernel text writes it that way; the rules define `==` only for numbers, booleans, enums, text and vectors. *Recommend:* yes, field by field, when every field is comparable; leave unions to `is`/`match` (and `c == back` as the one granted shorthand). Sites: sokoban:117 and tests; rpg:612; union sites in 4 files.
- **G-3. How does an author name the map the scene chose, to hand it to a kernel?** The scene declares `map LEVELS[level_no]`, but `grid.push(hero, dir, ???, props)` has no word for "that one"; three games wrote a function that returns the map, which the rules forbid because maps are compile-time names. *Recommend:* a bare `map` expression inside the scene and `Level.map` outside, like scene fields; no run-time handles. Sites: sokoban:90, scroller:82, topdown:98, blocks:111.
- **G-4. May a tile or a sprite frame be picked by number?** Falling blocks has seven piece frames and seven tile colors chosen by the piece's kind; the rules make tile and frame names compile-time words with no numeric form, and comparing a read tile to a tile name is likewise undefined. *Recommend:* a tileset and a sprite's frame list are arrays of their names, indexable by a checked `u8` (`field_tiles[k as u8]`, `block.frames[k]`), and a tile name is a comparable value of its tileset's type; the tile read itself (G6) then returns one. Sites: blocks:70, :233, :254, :262, :283; sokoban:88; topdown:127, :152; rpg:286–:294.
- **G-5. May a single kind's bare name (`Hero`) stand for the actor itself, so it can be passed to a procedure?** The rules allow `Hero.pos` and `Hero.alive` but never say whether `Hero` alone is a reference. *Recommend:* yes, under the same `Hero.alive` guard that `Hero.pos` needs; it is what the undo code and the top-down game both wrote. Sites: sokoban:137–:138, topdown:87, :148.
- **G-6. What does a game write for "no direction is held"?** `Dir` has only the four directions, optionals are for actor references only, and a home-made enum loses the `pos + dir` arithmetic. *Recommend:* allow `Dir?` as the one optional value type (`Dir` is already special-cased as a unit vector), or add a `none` member to `Dir` that arithmetic rejects. Sites: topdown:84, :109.
- **G-7. Are the small casts allowed: an integer to an enum or table row (checked), and a boolean to 0/1?** Each has a longer spelling with `match`/`if`, so this is convenience. *Recommend:* allow `k as spells.Row` (interpreter-checked, like `arr.Index`) since 03 already says `Index` mirrors `Row`; refuse `bool as i8`. Sites: topdown:179, round3-battle:46, round3-blocks:57.
- **G-8. Not a ruling, a chore for the design:** one table of the built-ins' parameter and result types (`abs`, `sign`, `min`, `max`, `clamp`, `rand`, `sin`, `aim`, `blit`, `text … at`, `settile`, `repeat`'s count, an array index). Three findings turned on it (scroller:185, rpg:536, round3-battle:130).
- **G-9. Three small rule clarifications, no decision needed, just a sentence each:** whether a `test` block counts as an owner for the single-kind guard (every test reads singles bare); whether early return (`if !K.alive { return }`) narrows like the four listed forms (shmup:135); whether `use m { X }` also brings `m.` (three files assume it).

## Smaller notes for the design (no ruling)

- 03:18 still says `atk * 2 - def` is `i16`; under 04 §6's table it is `i32` (signed one width up from the `u16` product). Harmless, stale.
- 04 §7's D-BAND-NOT-TABLE boundary: `sin(line + t, 32)` is allowed by example, `WAVE[(line + t) & 31]` (raster:38) is the same cost; say "an index expression of `line` with `+`, `&`, `%` by a constant" or similar.
- 04 §4: say how a non-constant `repeat n` counts in the loop-must-wait path analysis (scroller:182).
- 05 ▸ HUD: the bottom-HUD-plus-message-box window layout (rpg:525–:527).
- 03 ▸ Scopes: whether a field may be named after a type (`px`, blocks:117).
- A lint, from topdown:190–:196: a single kind spawned by both a scene's legend and a statement in that scene (W-SINGLE-KIND-DOUBLE-SPAWN, say).
- A lint variant, from shmup:248 and raster:42: a marked intended wrap so L-COUNTER-WRAP stays quiet.
- A `fix`, from blocks:63 and rpg:229: offer `as u8` on a `u16` index whose bound is provable from an enum's size.

## What this changes in the spike's accounting

- **R23:** evidence favorable. Exclusivity and `inout` needed no workaround in 50 `&` sites and every actor argument; the fallback (dynamic exclusivity in the interpreter) is not called for.
- **R13:** no corpus evidence; S2's event-order case is the only test. Recorded as such, not as a pass.
- **R9 (keyword burden):** of 96 callables, the transcriber's keywords matched their bodies in every case I could decide; the undecidable ones are library forms with no signature. That is one data point on the design's own author, not on a fresh agent; S6 measures the real thing.
- **oDy** fails on G-1 alone; with the recommended one-clause change it passes.
- **rjE** fails by one; with rule 4 ruled as library (G6) it passes at the limit.

## Reproduce

- Line count: `cat spikes/s4/*.ldh | wc -l` → 3232.
- Coverage table: `grep -cE "^\s*(fn|proc|task) " spikes/s4/*.ldh`; `grep -c inout spikes/s4/*.ldh`; `grep -oE "\(&|, &" spikes/s4/*.ldh | sort | uniq -c`; `grep -n while spikes/s4/*.ldh`; `grep -n "menu targets" spikes/s4/*.ldh`.
- Events: `grep -n emit spikes/s4/*.ldh` (nothing); `grep -nE "^\s*on [A-Z]" spikes/s4/*.ldh` (nothing); `grep -rnE "\bemit\b|^\s*on [A-Z]" project/bakeoff --include="*.tick"` (7 lines, tabled above).
- Every `file:line` above is against the corpus as committed at `da1181d` (the files are dated 19:20 on 2026-11-07 in the checkout); the parse is part 1's `uv run --no-cache scripts/ldh_grammar_check.py --conflicts spikes/s4/*.ldh`.
