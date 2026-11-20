# Plan: the rest of stage 4, after R7

2026-11-19, sixty-second session. Details what remains of stage 4 (`1n5eTd`) now that R7 passes on the compiled toolchain (criterion `lHk` of the gate leaf `jJAIFG`; [stage 4 plan](2026-11-15-stage-4-plan.md) ▸ Order, last paragraph). **Imported 2026-11-19 under `1n5eTd`** (first leaf `wSNmon`, the gate `Z7K7GL`); the tracker is the plan from then on. Open points (a)–(c) below await Ben.

## Where things stand

From a read-only inventory of `crates/ldh-lower`, `crates/ldh-gb` and `crates/ldh` on 2026-11-19 (each reference program run through `ldh build` into a scratch directory):

- **Builds and agrees:** Pong, the platformer, Sokoban (its `ldh build` stops only on two sprite PNGs never committed to `spikes/s4/assets/sprites`; the oracle tests build it with their own art), the scroller.
- **Refused:** the music app at its first `voices` (music.ldh:344); behind that, `match`, sprite parts and `wear`, `saved` data, `goto … seamless`, std.sequencer's needs. `spikes/s4/rpg.ldh` at `messages`, `raster.ldh` at `raster`. The Japanese-text game does not exist yet (stage 5: fonts).
- **Two silent divergences**, which the Ninety-seventh round makes bugs: `play` of a `.sfx` file compiles to nothing (only inline tones emit `Op::Play`), and a `saved` variable compiles as an ordinary `var` (`GlobalDecl.saved` is never read in ldh-lower).
- **Not built:** banking past bank 1 (06 ▸ Banking; everything is ROM0 plus `ROMX, BANK[1]`); `ldh budget` (listed, "not built"); `ldh test --on rom|both` (FlagNotBuilt), so no test's `expect` has ever run on a ROM: agreement is checked only by ldh-oracle's field-trace tests.
- **About 90 named refusals** in the lowering, the largest groups: locals live across a wait (frames), waits inside procs and fns, `for` over anything but a pool or protocol, `match`, `par`, the text waits (`say`, `menu`, `dialog`, `fade`), emit payloads, `when` handlers, most built-ins (round, sin, cos, len, count, first, blit, save…), several scene settings (`hud bottom`, `hud … overlay`, `messages`, `sprites cycle`, `voices`, `raster`), and runtime stops (`QFull`'s blocked append, `MapPastHardware`).

## Goal of the rest of stage 4

The edition-1 plan is done when the reference games pass `ldh test --on both` and R7's gate. So stage 4 closes when **`ldh test --on both` passes for Pong, the platformer, Sokoban, the scroller and the music app**, the music app builds and runs through its four screens, a program past 32 KB builds banked, and `ldh budget` reports against the layout. The Japanese-text game waits on stage 5's fonts.

## Order, and why

1. **Fail closed first** (`failclosed`): the two silent divergences become refusals by name, so nothing below is built on a ROM that quietly disagrees.
2. **`ldh test --on both`** (`testrom`) next, because it is edition 1's definition of done and every later leaf's best test: the tests' `expect`s, run on the ROM, check far more than the traced fields do.
3. **The music app's backend**, split from `EugCo6` by surface: `match`, `voices` and the sound step, `goto … seamless`, sprite parts and `wear`, `saved` data in SRAM. `EugCo6` becomes their gate.
4. **Banking, then `ldh budget`**, which reports bank-switch cost per call site and so follows it.
5. **The text waits on the ROM** (`say`, `menu`, `dialog`, `fade`), with the write queue's blocked append, since every text-led example and the Japanese game need them.
6. **A refusal survey, then a breadth pass detailed from it** (`survey`, `breadth`): rank the remaining refusals by how often the corpus, std, help examples and tests meet them, so the agent-built examples (`TLRpK3`) don't stall on the first local held across a wait.

3, 4 and 5 are disjoint surfaces after 2 lands and can run in parallel (crates/ldh-lower's files are per construct).

## Open for Ben

- **(a) Breadth inside stage 4?** Recommended: yes, the `breadth` leaves are stage 4, ahead of the example games, since an agent writing from `ldh help` meets refusals the reference games never did. Alternative: close stage 4 at the music app and banking, and put breadth in front of `TLRpK3` as its own container.
- **(b) The text waits in stage 4 or stage 5?** Recommended: stage 4 (they are lowering and runtime, with the game font that already builds); stage 5 adds declared fonts and the two-byte escapes on top.
- **(c) Sokoban's missing art:** commit placeholder PNGs for `sprite crate` and `sprite hero` (`scripts/plat_art.py` makes the platformer's), so `ldh build spikes/s4/sokoban.ldh` works outside the oracle tests. Recommended: yes, inside `testrom`.

## The tasks

```yaml
tasks:
  - title: 'Fail closed: refuse play of a .sfx file and a saved variable on the ROM until built'
    ref: failclosed
    desc: |
      Why: the interpreter and the ROM must agree exactly, and a divergence is a bug (rulings ▸ Ninety-seventh round). Two constructs build today and silently disagree: `play` of a `.sfx` file effect compiles to nothing (crates/ldh-lower stmts.rs emits Op::Play only for inline tones, effects.rs), and a `saved` variable compiles as an ordinary var (GlobalDecl.saved is never read in ldh-lower), so a program that restores state on the interpreter starts fresh on the ROM.

      What: both are refused by name (LowerError::Unsupported, "the backend does not lower … yet") at their source line, like every other unbuilt construct, until the leaves that build them land (`sound` and `saved` below un-refuse them). Also check that no other typed-AST field is read by the interpreter and ignored by the lowering: list each field ldh-interp reads that ldh-lower never mentions, and refuse or justify each.

      Seams: crates/ldh-lower (stmts.rs, model.rs or program.rs), its tests.
    criteria:
      - a program playing a .sfx file and one with a saved var are each refused by name, in tests
      - a note lists every typed-AST field the interpreter reads and the lowering ignores, each refused or justified
  - title: 'ldh test --on rom and --on both: run a program''s tests on the ROM it builds'
    ref: testrom
    blockedBy: [failclosed]
    desc: |
      Why: edition 1 is done when the reference games pass `ldh test --on both` (edition-1 plan ▸ Goal), and no test's `expect` has run on a ROM yet: `--on rom` and `--on both` are FlagNotBuilt (crates/ldh args_interp.rs; ldh-help verb.rs). ldh-oracle compares traced fields only (sok_built.rs says so), so a test's `expect` is the stronger check of every later backend leaf.

      What: 07's `ldh test --on rom|both` (design part 07 ▸ test): build the program, run each test's key script on the ROM through ldh-gbcli, and evaluate its `expect`s and `expect … within` against the ROM's state read through layout.json, reporting as `ldh test` does on the interpreter; `--on both` runs both and reports any difference as a divergence, with the tick and the field. A test the backend cannot build is reported by name (the refusal), not as a pass. Commit placeholder art for Sokoban's `sprite crate` and `sprite hero` (spikes/s4/assets/sprites; scripts/plat_art.py makes the platformer's) so `ldh build spikes/s4/sokoban.ldh` works outside the oracle tests.

      Already decided: 07's verb row and its binding CLI guide (agents-md/modules/cli-design.md); the oracle's existing comparison (crates/ldh-oracle) is the machinery to reuse, not a second one; core crates stay pure, only ldh and ldh-gbcli drive gbcli.

      Open: an `expect` that reads a value the layout does not place (a local, a computed expression) — evaluate on the ROM through what layout.json names, and refuse by name what it cannot reach; say which forms are refused.

      Risks: tests are slow on gbcli; keep the warm suite under 30 s (AGENTS.md), slow cases go to the pre-release suite.
    criteria:
      - ldh test --on both passes for fixtures/programs/pong.ldh, spikes/s4/platformer.ldh, spikes/s4/sokoban.ldh and spikes/s4/scroller.ldh, in tests
      - a deliberate ROM divergence (a mutant) is reported by --on both with its tick and field, in a test
  - title: 'Lower match'
    ref: match
    blockedBy: [testrom]
    desc: |
      Why: the music app's fns use `match` (crates/ldh-interp/tests/it/music_app/music.ldh, lines 246-311), and it is the commonest control form the lowering refuses outright (code.rs's fall-through, no arm at all).

      What: `match` over enums, unions with payload binding, integers and the forms 03/04 allow, in scripts, procs and fns, lowered by a patterns.md row (a jump table or a compare chain by the arm count; the table is the specification: add an erratum for the row if it has none). Agreement with the interpreter on a test program covering each pattern kind, and on the music app's fns.

      Seams: crates/ldh-lower (a new file for match), crates/ldh-gb if a jump-table op is new; spikes/patterns.md.
    criteria:
      - every match form 04 allows lowers and agrees with the interpreter, in oracle tests
  - title: 'The sound step on the ROM: voices, std.sound''s image, .sfx files and effect voices'
    ref: sound
    blockedBy: [testrom]
    desc: |
      Why: the music app's scenes declare `voices` (refused at music.ldh:344) and play `.sfx` files, and 04 §7a's voice ownership is behavior the ROM must match.

      What: lower a scene's `voices` and the sound step in the VBlank handler (06 ▸ VBlank handler: after the published frame, before the driver), std.sound's image, `play` of a `.sfx` file effect (un-refusing `failclosed`'s refusal), and effect voice holding per 04 §7a (an effect holds the voices it uses for its length; the strike on an owned voice is dropped). Carry WBopkT's ROM half if the driver is linked; no hUGEDriver is linked for a program with no song (05 ▸ No driver in a program that needs none).

      Seams: crates/ldh-lower (effects.rs, settings.rs), crates/ldh-gb runtime asm; leaves mFQhJO and WBopkT; 04 §7a, 05 std.sound.
    criteria:
      - a scene with voices playing inline tones and .sfx files agrees with the interpreter's sound image, in an oracle test
  - title: 'goto … seamless on the ROM: the fade and tile streaming through the write queue'
    ref: seamless
    blockedBy: [testrom]
    desc: |
      Why: the music app changes scenes with `goto … seamless fade`, which streams the next scene's tiles through the write queue while the screen stays live (refused today).

      What: lower `goto … seamless` and its fade per 04 (seamless scenes) and 06, with S14's ROM as the reference for the fade and stream timings; the first tick of a seamless scene is budgeted and its map draw is not queued (review rv86b's ruling, as the interpreter does).

      Seams: crates/ldh-lower (cuts.rs, scene change), crates/ldh-gb (queue.asm, palette shadows).
    criteria:
      - a seamless goto with a fade agrees with the interpreter tick for tick, in an oracle test
  - title: 'Sprite parts and wear on the ROM'
    ref: parts
    blockedBy: [testrom]
    desc: |
      Why: the music app's creatures are built from parts (hats, accessories) worn at run time; a part name in an expression is refused today ("this name", expr.rs).

      What: lower sprite parts and `wear` per 04 §7 (a later part draws over every frame; Revision 168's slot sharing) and ldh-assets' part composition. Per-frame part shifts (leaf oKMkVI) are not part of this leaf; if oKMkVI lands first, carry its offsets.

      Seams: crates/ldh-lower (sprites.rs), crates/ldh-gb (sprites.asm), crates/ldh-assets.
    criteria:
      - an actor wearing and changing parts agrees with the interpreter's frames, in an oracle screenshot test
  - title: 'Saved data in SRAM: saved vars, save, restore and has_save on the ROM'
    ref: saved
    blockedBy: [failclosed, testrom]
    desc: |
      Why: the music app keeps its song in a `saved` var (`var piece: Song saved`), and `save`, `restore` and `has_save` are refused today.

      What: lower `saved` variables and the three built-ins per 04's save rules into the SRAM the `sram:` setting declares (the header already names MBC5 with RAM and battery for a program that saves; crates/ldh-gb cartridge.rs), with the layout fixed so a save survives a rebuild that does not change the saved set; a `.sav` file written by the interpreter and one written by the ROM agree in content, or the difference is a ruled format question for Ben. Under `rom: 32k` these are already refused (D-NO-SAVE-RAM).

      Open (Ben's): whether the .sav format is shared between the interpreter and the ROM.

      Seams: crates/ldh-lower, crates/ldh-gb, ldh-gbcli (gbcli's battery save), 04 save rules.
    criteria:
      - a program that saves, is reset, and restores agrees with the interpreter across the reset, in an oracle test
  - title: 'Banking: MBC5 bank switching, bank groups and trampolines'
    ref: banking
    blockedBy: [testrom]
    desc: |
      Why: everything builds into ROM0 plus bank 1 today (crates/ldh-gb rom0.rs, SCRIPT_BANK), and a program past 32 KB is refused with its sizes (crates/ldh build_rom0.rs). The music app with its art, the Japanese game's font and any real example game will pass 32 KB.

      What: 06 ▸ Banking as designed: ROM0 holds the hardware layer, scheduler, interrupt handlers, trampolines and the start scene's critical path if it fits; scene code, tables and maps first-fit into switchable banks so a scene's working set shares a bank; `map … bank NAME` groups; cross-bank calls through a trampoline saving and restoring the bank byte; data a scene reads from another bank switched in around the read; D-ROM-OVERFLOW naming the largest contributors past the cartridge size. R7's figures must not regress (scripts/r7_figures.py before and after).

      Seams: crates/ldh-gb (layout, rom0.rs), crates/ldh-lower (call sites), crates/ldh (build_rom0.rs), 06 ▸ Banking, patterns.md (an erratum for the trampoline row).

      Risks: the VBlank handler and the streamer read maps; a bank switched mid-tick under an interrupt must be restored (06 ▸ Interrupts).
    criteria:
      - a program of more than 64 KB of code and data builds and agrees with the interpreter, in an oracle test
      - R7's three figures are within 1 point of 58.5%, 41.8% and 96.3%, reported with the command
  - title: 'ldh budget: ROM, RAM and bank-switch costs against the cartridge layout'
    ref: budget
    blockedBy: [banking]
    desc: |
      Why: 07 lists `ldh budget` and it is not built (ldh-help verb.rs, is_built); U88aro's design wants an author to see early how close a program is to its layout.

      What: 07's `ldh budget` row: ROM use by bank and by class (code, tables, tiles) against the chosen layout (MBC5 or `rom: 32k`), WRAM and HRAM use, and bank-switch cost per call site (06 ▸ Banking), in text and `--json`, with ldh-help's verb page.

      Seams: crates/ldh (a new verb), crates/ldh-gb (the layout facts), crates/ldh-help.
    criteria:
      - ldh budget reports each reference program's ROM and RAM use, matching the .map, in tests
  - title: 'The text waits on the ROM: say, menu, dialog and fade, and the queue''s blocked append'
    ref: textwaits
    blockedBy: [testrom]
    desc: |
      Why: `await say`, `await menu`, `await dialog` and `await fade` are refused, and a full lane traps at QFull (queue.asm) where 04 §7 blocks the append; every text-led example and the Japanese-text game need these.

      What: lower the four waits and the `shown` observer per 04 §7 and §9 with the game font that already builds, mirroring the interpreter's share (B − H − the open group, E per shaped entry) and its lone-write escape (say.rs, menu.rs); build the blocked append instead of the QFull stop. Declared fonts and the two-byte glyph escapes are stage 5.

      Seams: crates/ldh-lower (text.rs, a new file per wait), crates/ldh-gb (queue.asm, glyphs).
    criteria:
      - each of the four waits agrees with the interpreter on a test program, including a choice row that needs the lone write, in oracle tests
      - a steady backlog past the lane blocks rather than stopping the ROM, in an oracle test
  - title: 'Survey the backend''s refusals over every program we have'
    ref: survey
    blockedBy: [testrom]
    desc: |
      Why: about 90 named refusals remain and the agent-built examples (TLRpK3) will meet them in an order nobody has measured. Rank them by how often real programs meet them before choosing what to build.

      What: scripts/build_survey.py (with a Rust example if it needs the library, as untyped_survey does): lower every program the checker accepts across the S4 corpus, std, ldh-help's examples, the design parts' blocks and the programs ldh-interp's tests check, and count the first refusal each meets, grouped by construct; a dated finding ranking them, with which reference or example need each serves.
    criteria:
      - a dated finding ranks the refusals by programs blocked, with the command that reproduces it
  - title: 'Detail the backend breadth pass from the survey'
    ref: breadth
    blockedBy: [survey]
    desc: |
      Why: the survey's ranking decides which refusals stage 4 builds before the example games; candidates today are frames for locals live across a wait, waits inside procs and fns, `for` over ranges, arrays and tables, emit payloads, `when` handlers, `par`, the missing built-ins, and the scene settings `messages`, `sprites cycle`, `raster`, `hud bottom` and `hud … overlay` (some of which the example kernels' designs, Jj4eY1, decide).

      What: leaves for the refusals worth building now, grouped by surface, each with its oracle criterion; the rest to project/backlog.md with what would un-park them.
    criteria:
      - the breadth leaves are filed under stage 4 and the rest are in the backlog
  - title: 'Stage 4''s gate: the reference games and the music app pass ldh test --on both'
    ref: gate4
    blockedBy: [testrom, match, sound, seamless, parts, saved, banking, budget, textwaits, breadth]
    desc: |
      Why: a parent closes when its last child does, so stage 4's definition of done needs its own leaf (planning.md).

      What: from a clean checkout, `ldh test --on both` passes for Pong, the platformer, Sokoban, the scroller and the music app (EugCo6's criterion: it builds and runs through its four screens); R7's figures are re-measured and recorded; the stage's commits carry the reviewed label (project/agents/review.md). Then detail stage 5's placeholder (vzRuYR) from what this stage taught.
    criteria:
      - ldh test --on both passes for the five programs, with the command and its output recorded in a dated doc
      - R7's figures are re-measured on the final tree and recorded
      - the stage's commits carry the reviewed label
```
