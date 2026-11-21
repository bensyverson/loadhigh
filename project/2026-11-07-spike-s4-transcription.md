# Spike S4, part 1: the corpus transcribed and parsed (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spikes are retired; the paths below moved (`spikes/s4/<game>.ldh` is `examples/<game>/<game>.ldh`, its art `examples/<game>/assets/`; S7's hand ROMs are `fixtures/roms/s7/`), and `spikes/s7/s7.py` and its scripts are gone (git history holds them, at the commit before 4bdefc0f).

**Verdict: part 1 passes.** All twelve programs parse under `scripts/ldh.lark`, and the strict build is conflict-free. Every acceptance behavior of games 1–9 is a `test` block, except T6 and A6, which are deferred. One surface decision was amended: a rule of 02 ▸ Lexical rules, counted against a limit of 3. No construct needed `asm`. The transcription log below lists 50 gaps. Most are library forms and test observables. Six are design questions that only a design edit can answer, listed in [Design changes this needs](#design-changes-this-needs). The type-and-effect half of S4 is job leaf J5Jrtp, done by a different agent on a different model. I did not grade my own typing, but I wrote every program to type under parts 3 and 4 as I read them.

Method: [10-risks-spikes.md](design/10-risks-spikes.md) ▸ S4, pre-registered. The language is design parts 01–05 under the [rulings](2026-11-07-rulings-design-review.md), read at worktree commit 176a87b. I also read the main checkout's later changes: protocol `let` fields, and the `double` map that puts the window's rows at the top. Job leaf OdINx8.

## The corpus

| file | source | lines | tests | deferred |
|---|---|---|---|---|
| [spikes/s4/rpg.ldh](../spikes/s4/rpg.ldh) | specs ▸ 7 | 648 | R1–R7 | |
| [spikes/s4/blocks.ldh](../spikes/s4/blocks.ldh) | specs ▸ 8 | 408 | T1–T5, T7 | T6 (link) |
| [spikes/s4/pong.ldh](../spikes/s4/pong.ldh) | specs ▸ 1; the program is 01-language.md's block, unchanged | 170 | P1–P7 | |
| [spikes/s4/sokoban.ldh](../spikes/s4/sokoban.ldh) | specs ▸ 2 | 233 | S1–S6 | |
| [spikes/s4/platformer.ldh](../spikes/s4/platformer.ldh) | specs ▸ 3 | 261 | F1–F8 | |
| [spikes/s4/topdown.ldh](../spikes/s4/topdown.ldh) | specs ▸ 4 | 306 | A1–A5, A7 | A6 (GBC) |
| [spikes/s4/shmup.ldh](../spikes/s4/shmup.ldh) | specs ▸ 5 | 379 | H1–H8 | |
| [spikes/s4/scroller.ldh](../spikes/s4/scroller.ldh) | specs ▸ 6 | 294 | X1–X7 | |
| [spikes/s4/raster.ldh](../spikes/s4/raster.ldh) | specs ▸ 9 | 191 | Q1–Q5 | |
| [spikes/s4/round3-battle.ldh](../spikes/s4/round3-battle.ldh) | bakeoff/round3/battle.tick | 164 | — | |
| [spikes/s4/round3-blocks.ldh](../spikes/s4/round3-blocks.ldh) | bakeoff/round3/blocks.tick | 111 | — | |
| [spikes/s4/round3-respawn.ldh](../spikes/s4/round3-respawn.ldh) | bakeoff/round3/respawn.tick | 72 | — | |

There are 3,237 lines in all (`wc -l spikes/s4/*.ldh`) and 60 test blocks (`grep -c "^test " spikes/s4/*.ldh`): 62 behaviors less the 2 deferred. Each game is one file, not a directory with a `game.ldh` manifest (01 ▸ The shape of a program). The brief asked for that, and it keeps the parse command to one file per game. Each round-3 excerpt carries just enough declarations to stand alone, so the typing pass can check it. A game's `.ldh` file reaches 648 lines (rpg), past the ~400-line comfort ceiling. That is acceptable for a corpus. A real game would split it into modules.

## Criteria (OdINx8)

| id | criterion | result | figure |
|---|---|---|---|
| TII | all twelve parse; strict build conflict-free | **PASS** | 12/12 parsed; strict build conflict-free; 0 resolutions logged |
| AF4 | every construct needed has a production; log in this doc | **PASS**, with caveats | 2 grammar edits (E1, E2), each with a test; 4 forms were wanted but worked around ([below](#forms-wanted-but-worked-around)) |
| uGC | surface decisions overturned ≤ 3, each named | **PASS** | 1: E2 amends 02 ▸ Lexical rules ▸ Newlines terminate statements |
| 465 | every acceptance behavior a `test` block, except T6 and A6 | **PASS** | 60 of 62; T6 and A6 deferred with a comment in place |
| TwD | no construct required `asm` outside the raster probe | **PASS** | 0 `asm` items in the corpus, the raster probe included (its effects are all `raster` bands) |
| x7b | R14: the shmup's OAM and VRAM under 8×16 | **reported** | [below](#r14-the-shmups-oam-and-vram-budget-under-the-8x16-rule) |

Reproduce:

```
python3 -m venv <scratch>/venv && <scratch>/venv/bin/pip install lark==1.3.1 interegular==0.3.3
<scratch>/venv/bin/python -I scripts/ldh_grammar_check.py --conflicts spikes/s4/*.ldh
  → lalr conflicts resolved by lark: 0
  → grammar: conflict-free (strict build)  files: 12  blocks: 12  parsed: 12  failed: 0
<scratch>/venv/bin/python -I scripts/ldh_grammar_check.py --conflicts      # the design's own blocks
  → grammar: conflict-free (strict build)  files: 12  blocks: 10  parsed: 10  failed: 0
PYTHONDONTWRITEBYTECODE=1 <scratch>/venv/bin/python -I -m unittest discover -s scripts
  → Ran 49 tests … OK   (47 before, plus one test per edit)
```

`uv run --no-cache scripts/ldh_grammar_check.py --conflicts spikes/s4/*.ldh` (uv now installed) printed the same two lines when I ran it. The checker already accepted `.ldh` paths, so it needed no new file mode.

The parse is a first-error check: Lark stops at a file's first error. Each file was rerun to green after every fix, so a zero means no error remains, not just no first error.

## Grammar edits

- **E1. A legend entry may name the tile under a spawn:** `'*': target spawn Crate in crates`. Sokoban's `*` is a crate on a target, and `+` a player on a target. The grammar allowed only a tile *or* a spawn, so a crate on a target had no form. The edit is `legend_entry: CHAR ":" (IDENT | IDENT? "spawn" …)`. The test is `test_legend_entry_names_the_tile_under_a_spawn`, which I watched fail first. The strict build stays conflict-free. This adds a form and overturns no decision. Still open: what tile lies under a bare `spawn`, such as the design's `'@': spawn Hero`? See G23.
- **E2. The `>` that closes a `ring<…>` type ends a line.** `history: ring<Move, 64>` at the end of a line did not terminate. The newline rule continues a line after a binary operator, and `>` is one. So the next line, `on press b { … }`, was read as more of the field. Any `ring` field or var written last on its line hits this, so it is not a corner case. The fix is in the postlexer, `terminate()`: it counts `ring <` openers, and a `>` that closes one is not an operator for the newline rule. The test is `test_the_angle_closing_a_ring_type_ends_a_line`, which I watched fail first. **I count this as the one overturned surface decision.** It amends 02 ▸ Lexical rules ("a line continues after a binary operator") with an exception, even though the rule still looks only at the token before the newline. It could also be read as a clarification, but I counted it to be safe. Limit: a nested `ring<ring<T, 2>, 3>` lexes `>>` as one token. No corpus game nests rings.

## Transcription log

Every place the grammar or the library lacked a form. Each gap is marked `// GAP Gn` at its first use (`grep -n "GAP G" spikes/s4/*.ldh`). **Kind** is *G* for grammar or lexer, *L* for a library (`std`) form I invented, *T* for a test-language observable or form, and *D* for a design question or inconsistency. For each, I give what I wrote instead. Numbers G10, G20, G31 and G45 were withdrawn during transcription: G20 became edit E1, and the other three were resolved with existing forms.

| gap | kind | where | what was missing | what the transcription writes |
|---|---|---|---|---|
| G1 | G | rpg | 05 ▸ Save writes `game { sram: 8k }`; no literal lexes `8k` | `sram: 8192` |
| G2 | D | rpg | the S4 list's `hurt(&foes[t].stats, d)` and `menu targets foes` cannot both type: D-TARGETS-SHAPE wants `hp` at the record's top level, and `stats.hp` is nested | `proc hurt(inout hp: u8, d: u8)`, called `hurt(&foes[t].hp, d)` |
| G3 | L | rpg | `any`/`all` are stated over pools and protocols, not record arrays | `any(foes, it.hp > 0)` |
| G4 | L | rpg | the battle transition's palette inversion has no form (`flash` is a contextual keyword with no production) | `set_bgp(0x1B)` |
| G5 | L | rpg, platformer, topdown | setting *another* actor's `anim` or `frame` (a parameter `h: Hero`), and the type of an animation name | `h.anim = hero.walk_up` |
| G6 | L | rpg, sokoban, platformer, topdown, scroller | no read of "the tile at a cell" in `std.grid`, `std.platformer` or `std.topdown` | `grid.tile_at(map, cell)`, `platformer.tile_at(map, x, y)`, `topdown.tile_ahead(map, pos, dir)` |
| G7 | D | rpg, round3-battle | no stated way to test a `Choice` against one index; 04 §9 gives `c == back` and `match` | `c == Choice.Pick(index: 0)`, or `match` |
| G8 | L | rpg, round3-battle | `disabled [i]` takes indexes; "ITEM disabled only with 0 potions" needs a conditional entry | `disabled [if potions == 0 { 2 } else { 4 }]`, where 4 is past the last item (an invented "none") |
| G9 | D | rpg, round3-battle | **the S4 list's `while i < 2 max 8` is not a bound in a task.** B presses move `i` backward with no limit, so the interpreter's `max` count can run out on a legal input sequence. 03 requires `max` only in `fn`/`proc`, so a task's `while` needs a rule for counting iterations that wait | `while i < 2 max 8`, as listed |
| G11 | T | blocks, rpg | a test block's `repeat`/`for` bodies are plain blocks, so test statements (`press`, `tick`) cannot loop | T4's eight nudges unrolled; R5 calls the encounter proc in a `repeat` |
| G12 | T | 5 games | no portable "this text is on screen" check (`screen` is ROM-only) | `expect shown("…")` |
| G13 | D | blocks | tile names as values: their type, and indexing them by number | `tile_of(k) = k + 3` |
| G14 | D | blocks | the S4 list's "two-row HUD in the shared `double` map" does not fit the spec's layout. The well is the screen's full 18 rows, so a two-row window hides well rows 0–1, where pieces spawn. 05 now puts the HUD in map rows 0–1 and the well below SCY = 16, but the screen is still 18 rows | the side panel drawn on the background; no `hud` |
| G15 | L | blocks, round3-blocks | how a named `rng` stream is drawn | `bag.rand(0, i)` |
| G16 | L | blocks, round3-blocks | `std.blocks` names only `set` and `commit`; a game also needs reads and row operations | `blocks.get`, `fill_row`, `restore_row`, `remove_row`, `fits`, `full_rows`, `settle`, `draw_piece` |
| G17 | T | pong | no observable for the current scene | `shown("P1 0")` |
| G18 | T | pong, platformer, scroller | naming one actor of a pool in a test (`pool.first` is a `Kind?`, and a test cannot `if let` around an `expect`) | `paddles[0]`, `walkers[0]` |
| G19 | T | pong, sokoban | no observable for "this sfx played this tick" (the interpreter records audio as events, 05) | `expect played(bloop)` |
| G21 | D | every game with a map | **no form says which map a scene shows** and spawns from. 04 §7's "the scene's implicit cut draws the map" names no map | `load_map(m)` as a `std` proc |
| G22 | D | sokoban | what `ring.push` does when full ("beyond 64 the oldest are forgotten") | unspecified; assumed to drop the oldest |
| G23 | D | sokoban, rpg | what a legend `spawn` passes to a `Gridded` kind's `cell`, and what tile lies under a bare `spawn` | assumed the kernel sets `cell` from the legend position |
| G24 | T | sokoban | a test cannot set state before its `in Scene` starts | `set level_no = 1` then `press select` to restart |
| G25 | L | sokoban | frame names of another actor's sprite (`hero.up`) on a parameter | as written |
| G26 | D | sokoban, platformer, scroller, shmup | **how an actor, a top-level callable or a test names a scene's field.** 03's exclusivity rule says callees reach scene fields, but no rule names them | three spellings tried: bare (blocks, shmup's test), `Level.won` (platformer, scroller), program-wide `var` (sokoban) |
| G27 | L | sokoban | moving an actor to a cell (undo) | `grid.place(c, cell)` |
| G28 | D | sokoban, scroller | a single kind as an argument (`grid.place(Hero, …)`), and `&h.pos` through an actor parameter | as written |
| G29 | L | platformer, scroller | the fields of `platformer.step`'s report | `hit.picked`, `hit.pickup`, `hit.exit` |
| G30 | L | platformer, scroller | a walker's wall and ledge test, a tile query by pixel | `platformer.solid_at(map, x, y)` |
| G32 | D | topdown | `topdown.Talkable` and `interact_target` assume grid cells, but game 4 moves by pixels | the author's own `faces_near` |
| G33 | L | topdown | the name of the game-level typing-speed constant | `game { type_ticks: 2 }` |
| G34 | D | topdown | no "no direction held" value for `Dir`, and `u8?` is refused | `Dir.none_held`, which is invented |
| G35 | L | topdown | blocking movement against another actor | the author's own overlap test |
| G36 | L | topdown | a `dialog … choice`'s axis (the spec picks with Left/Right) | default |
| G37 | D | topdown, round3-battle | an integer to an enum value or a table row | `Dir.from(k)`, `j as spells.Row` |
| G38 | D | shmup | a camera over a 32-row map cannot loop, but the star field loops forever | a constant `raster scy` band |
| G39 | D | shmup | a pool holds one kind; "at most 8 enemies" spans three kinds | `darts[5]`, `turrets[2]`, one `Boss` (8 by the wave table) |
| G40 | D | shmup | 05's `shmup.aimed`/`spread` "pattern tasks" cannot spawn the *author's* bullet kind (no kind parameters), and they never wait | hand-written `fire_aimed` with `aim` |
| G41 | T | shmup | no "holds on every tick of a span" (H1's "never more than 4") | sampled `expect` |
| G42 | T | shmup | no observable for "this object was drawn" (H6) | `oam.drawn_within(it, 2)` *(Corrected 2026-11-13, rulings ▸ Eightieth round 1, leaf `zSAfCT`: refused as D-UNKNOWN-NAME until a drawn-object observable is designed, a known gap in the corpus lists (crates/ldh-check/tests/it/core_elab_corpus.rs ▸ KNOWN_DIAGNOSTICS). The elaborator refuses it; today's checker, which `ldh check` runs until the cut-over (leaf `kVipam`), still accepts it, so shmup.ldh stops checking clean then.)* |
| G43 | L | shmup | `aim`'s signature, a vector rotation, and angle units | `aim(from, to, speed)`, `rotate(v, rad)`, `angle_between` |
| G44 | L | shmup | "the sprite's own palette" as a value for `pal` | `none` |
| G46 | T | scroller | X2's per-frame screenshot diff against the map | one sampled `screen` plus `expect tear == 0` |
| G47 | D | raster | an actor's sprite size is fixed by its kind; a rival needs three sizes | three kinds that toggle `visible` |
| G48 | T | raster | `screen … masking` has no region mask (Q1's digits) | `masking sprites` |
| G49 | T | raster | reading a register's value on one line, and counting mode-3 writes | `scx_on_line(120)`, `stat.mode3_writes` |
| G50 | L | raster | compile-time table builders | `bands.wave_table`, `bands.road_table` |
| G51 | D | raster | how a scene selects its `raster` schedule | `use_raster(road)` |
| G52 | D | raster | **05 names the module `std.raster`, but `raster` is reserved**, so `use std.raster` does not parse (the same class as n6's `std.menu`) | `use std.bands` |
| G53 | D | round3-blocks | `bool` to integer (`held.right - held.left`) | `(held.right as i8)` |
| G54 | L | round3-respawn | a map's width (`level.width`) | the constant `128 * 8` |

Also met:
- **`map` is reserved**, so a kernel constructor cannot take a `map:` label (blocks: `Playfield(source: well, …)`). Kernel signatures should avoid the reserved words as labels.
- **A protocol `let` field** (ruled after 176a87b) was never needed. No corpus kernel takes a protocol whose field it only reads: grid writes `cell`, and the game-4 `Talkable` was not usable (G32). So no wish for it is logged.

### Forms wanted but worked around

These are constructs the corpus reached for. They are logged instead of added as productions, because each has a workable spelling and the right form is a design choice:
1. Test statements in a loop (G11).
2. `let` without an initializer for a local array. RPG's `let order: Fighter[5] = [Fighter.Ally(i: 0), …]` repeats a dummy value five times.
3. Region masks in `screen` (G48).
4. `sram: 8k` (G1).

## Notes for the typing pass (J5Jrtp)

These are not graded here. They are places where I made a call the type-and-effect checklist will meet:
- **Proc position.** `rand`, `has_save`, `restore`, `grid.push`, `platformer.step` and every author proc are hoisted into a `let` or a statement. One exception: `blocks.fits` is called inside a `fn`, which assumes it is a `fn`.
- **`inout`.** It is used only on procs: `hurt`, `heal`, `level_up`, `build_order`, `try_move`, `try_rotate`, `platformer.*`, `blocks.*`. Tasks take actors or typed indexes (`hit_foe(t: foes.Index, d)`).
- **Single-kind guards.** I used `when Hero.alive` (rpg, scroller) and `if Hero.alive` (sokoban `undo`). The topdown hero's `OldMan.alive && …` guard is in the same expression.
- **References across waits.** None are held in locals. Actor parameters cross waits in tasks: `step(h: Hero)`, `arrive(h)`, `interact(h)`.
- **Protocols.** Sokoban's `Crate: Gridded, Pushable` passes `self` (a `Hero: Gridded`, not `Pushable`) to `grid.push`. That is the exclusivity case 05 names.
- **Unbounded `while` in tasks or scripts.** One `while … max N` sits in a task (G9). The blocks DAS `while held.left` loops are in handlers and wait each iteration.

## R14: the shmup's OAM and VRAM budget under the 8×16 rule

On paper, from [shmup.ldh](../spikes/s4/shmup.ldh). Every object is 8×16 (05 ▸ Sprites and OAM), so an 8×8 sprite is one object padded with a blank lower tile, and a 16×16 sprite is two objects. [I] marks my arithmetic.

**OAM, by declared capacity** (what W-OAM-OVERSUBSCRIBED sums, 03 ▸ What the types enforce):

| kind | size | objects each | slots | objects |
|---|---|---|---|---|
| Ship | 16×16 | 2 | 1 | 2 |
| Shot | 8×8 | 1 | 4 | 4 |
| EBullet | 8×8 | 1 | 12 | 12 |
| Dart | 16×16 | 2 | 5 | 10 |
| Turret | 16×16 | 2 | 2 | 4 |
| Boss | 32×32 | 8 | 1 | 8 |
| Boom | 16×16 | 2 | 4 | 8 |
| **sum** | | | | **48 > 40** |

The static check therefore **fires W-OAM-OVERSUBSCRIBED** on this program at its spec capacities [I]. Its named remedy, `shmup.flicker()`, is already in use. **The peak at any one time**, given the wave table, stays at or under 40 [I]:
- waves 1 and 3: Ship 2 + Shots 4 + Darts 10 + Booms 8 = 24;
- wave 2: 2 + 4 + Turrets 4 + EBullets 12 + Booms 8 = 30;
- the boss: 2 + 4 + Boss 8 + EBullets 12 + Booms 8 = 34. This matches the review's "about 34".

The check sums capacities, so it cannot see the waves' exclusivity. A program that is safe by schedule still warns. That is acceptable for a warning, but it argues for the warning naming the peak it assumed.

**Per line.** H6's twelve bullets on one line are 12 objects, over the hardware's 10, whatever the object size. 8×16 makes each 8-px bullet count on 16 lines instead of 8 [I], so two rows of bullets 8 px apart now share lines and add to each other's count. The boss is 4 objects wide on each of its 32 lines.

**VRAM tile data** (each 8×16 object is an even–odd tile pair):

| sprite | frames | tiles |
|---|---|---|
| ship 16×16 | 2 | 8 |
| shot 8×8 | 1 | 2 (1 a blank pad) |
| ebullet 8×8 | 1 | 2 (1 a blank pad) |
| dart, turret 16×16 | 1 each | 4 + 4 |
| boss 32×32 | 1 | 16 (the hit flash is a palette, not tiles) |
| boom 16×16 | 4 | 16 |
| **objects** | | **52 tiles = 832 bytes**, of which the 8×16 padding costs 2 tiles (32 bytes) |

The background adds the built-in font (95 ASCII glyphs plus ♥ ● ▼ ▶ = 99 tiles) and 3 star tiles: **154 tiles of the DMG's 384** [I]. The sky is 20×32 tiles in one 32×32 map (1 KB). The HUD row and the PAUSE row are in the window's map. **R14 holds for the shmup with wide margins.** The 8×16 rule costs 2 tiles here, and its real cost is on per-line counts, not VRAM.

## Design changes this needs

I made no edits to `project/design/*`, as the brief asked. These need a design decision:
1. **02 ▸ Lexical rules:** state E2's exception, that the `>` closing a `ring<…>` is not a binary operator for the newline rule.
2. **03/04:** how a task's `while … max N` counts iterations that wait (G9). Without that, the S4 list's own `while i < 2 max 8` can fail at run time on legal input.
3. **04 §7 / 09:** how a scene names the map it shows and spawns from (G21). Every game with a map needs it.
4. **03 ▸ Scopes:** how actors, top-level callables and tests name a scene's field (G26).
5. **05:** rename `std.raster` (G52). Write `std.grid.tile_at`, the report of `platformer.step`, and the `std.blocks` reads into the kernel signatures (G6, G16, G29). `shmup.aimed`/`spread` cannot exist as specified (G40).
6. **07 ▸ ldh test:** the observables the acceptance tests needed: text on screen, current scene, sfx played, drawn objects, per-line registers, and "every tick of a span" (G12, G17, G19, G41, G42, G49). Also loops over test statements (G11).
7. **10 ▸ S4's construct list:** G2 (`hurt(&foes[t].stats, d)` against D-TARGETS-SHAPE) and G14 (the two-row HUD that the blocks layout has no room for).

## Corpus update (2026-11-07)

The twelve transcriptions were brought up to the [sixth and seventh rounds](2026-11-07-rulings-design-review.md) (job 1qOxPn): `map <name>` in a scene (G21), bare scene fields inside and `Scene.field` outside (G26), `use std.bands` (G52), `hurt(&foes[t].hp, d)` (G2), the blocks panel on the background with no `hud` (G14), author-written aimed fire (G40), and `let` constant / `var` mutable (seventh round). Only rulings were applied; typing judgments are left to the independent pass. Reproduce the parse with `uv run --no-cache scripts/ldh_grammar_check.py --conflicts spikes/s4/*.ldh` (12 of 12 parsed, conflict-free). A scan for a `let` that is later assigned, indexed-assigned, field-assigned or passed as `&x` found 17 more besides those already converted (script in the session scratchpad, not filed); one remains, pong's `let b = spawn Ball(…)`, a handle to an actor, not a record binding.

Left open on purpose: scroller and sokoban pick their map at run time (`LEVELS[level_no]`), which the static `map` rule does not allow. Each scene declares its first level's map (`map level1`) with a `// GAP G21` marker saying so; the type-and-effect pass should treat it as a finding about the ruling, not the transcription.

Log per file:
- **blocks.ldh:** `map well` in `Play`, `load_map` removed; G14 marker replaced by a plain comment (the panel was already on the background, no `hud`); every `Play` field used by the top-level procs, `fn`s, `task` and tests is now `Play.field` (about 90 sites, including `{Play.score:6}` in text); `full`, `n`, test `ok` became `var`.
- **platformer.ldh:** `map level` in `Level`; `load_map` and the G26 marker removed (`Level.won` was already qualified).
- **pong.ldh, round3-respawn.ldh:** no change (no scene map; `p1`, `p2`, `loser` are program-wide `var`s).
- **raster.ldh:** G52 marker removed (`use std.bands` was already written); comment now says `std.bands`.
- **round3-battle.ldh:** `n`, `plan`, `order` became `var`.
- **round3-blocks.ldh:** `p`, `full` became `var` (both passed as `&x`).
- **rpg.ldh:** `map world` in `Overworld`, `load_map` removed; G2 marker removed (`hurt(&foes[t].hp, d)` was already there); nine `let`s became `var`.
- **scroller.ldh:** `map level1` with the open G21 marker; G26 marker removed (`Play.next` already qualified).
- **shmup.ldh:** `map sky` in `Stage`; test H5 and H8 now say `Stage.t`; G26 marker removed; G40 marker replaced by a plain comment (`fire_aimed` was already author-written with `aim`; no `spread`/`aimed` kernel call remained).
- **sokoban.ldh:** `moves` and `history` moved from program-wide `var` to fields of `Level` (the G26 workaround is gone, with the hand reset at scene start), qualified `Level.moves` and `Level.history` in the actor-side procs and tests; `map level1` with the open G21 marker.
- **topdown.ldh:** `map room1` and `map room2` in the two scenes, both `load_map` calls removed.
