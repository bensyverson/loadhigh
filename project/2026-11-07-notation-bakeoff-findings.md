# Findings: notation bake-off (2026-11-07)

Five reference games ([bakeoff/specs.md](bakeoff/specs.md)) written in five candidate notations ([bakeoff/primers/](bakeoff/primers/)), to learn how an agent should express a Game Boy game. Plan: [2026-11-07-notation-bakeoff-plan.md](2026-11-07-notation-bakeoff-plan.md). Prior art: [2026-11-07-prior-art-survey.md](2026-11-07-prior-art-survey.md).

**Headline.** How a notation handles *time* matters more than its syntax. The hard parts of every game except Pong are sequences across frames: serves, banners, death and respawn, typed-out dialogue, fades, wave tables, boss phases. A notation that can **wait** (Tick) writes them in the spec's own words and comes out about half the size of C. A notation that can't wait (Rules, Elm-TS, C) turns each one into a hand-built state machine. But the waiting notation was also the most *ambiguous*, because nobody had defined what happens within a frame. The recommendation is Tick's model with Elm-TS's precision: a synchronous reactive script language whose tick semantics are fully specified, compiled the way Céu compiles. Everything here is on paper; no notation was compiled or run.

## How it was run

- **Calibration.** The main thread wrote Pong and Sokoban in all five notations and fixed the primers wherever writing them exposed a gap. The log is in [bakeoff/notes/calibration.md](bakeoff/notes/calibration.md).
- **Learnability.** Three fresh agents each wrote one game (platformer, top-down adventure, shmup) in all five notations, from the specs and primers only. They marked every construct they had to make up (`INVENTED`) and anything they couldn't express (`CANNOT`), and each wrote a report on where every notation strained (`<game>/strain.md`). They weren't told which notation was the hypothesis.
- **Notations.**
  - **Tick**: synchronous reactive scripts (`await`, `race`, `every`), in the style of Céu.
  - **Rules**: one flat list of trigger→condition→action rules, plus PuzzleScript-style grid rewrites.
  - **JSON**: GB Studio-style scenes with event lists.
  - **Elm-TS**: the Elm architecture (model / update / view) in a TypeScript subset.
  - **C**: the GBDK-style baseline.

  All five share one runtime library ([primers/common.md](bakeoff/primers/common.md)), so the comparison is about notation rather than library size.

## Size

Tokens per file, from `python3 -I scripts/tokcount.py --group project/bakeoff/{pong,sokoban,platformer,topdown,shmup}`. **These are approximate:** no API key was available, so the script used its regex approximation, which also overcounts symbol-heavy JSON and C. Use them for ranking only.

| game | Tick | Rules | Elm-TS | C | JSON |
|---|---|---|---|---|---|
| Pong | 568 | 755 | 1,204 | 900 | 1,514 |
| Sokoban | 720 | 794 | 1,327 | 1,682 | 1,637 |
| Platformer | 2,039 | 3,159 | 3,784 | 4,091 | 3,906 |
| Top-down | 2,288 | 3,624 | 3,860 | 3,420 | 4,222 |
| Shmup | 2,938 | 3,878 | 5,301 | 6,075 | 5,756 |
| **total** | **8,553** | **12,210** | **15,476** | **16,168** | **17,035** |
| vs C | 0.53× | 0.76× | 0.96× | 1× | 1.05× |

Primer sizes, from the same script over `project/bakeoff/primers`: Tick 951, Rules 915, Elm-TS 855, JSON 1,315. On top of each sits common.md at 1,106. All are small next to a single game, so cost per game dominates.

## Learnability and precision

These figures come from the three fresh agents only. Each agent rated its own versions, so the confidence scores are self-assessed.

| | Tick | Rules | JSON | Elm-TS | C |
|---|---|---|---|---|---|
| INVENTED (platformer / top-down / shmup) | 6 / 6 / 4 | 10 / 9 / 4 | 8 / 7 / 5 | 7 / 4 / 5 | 7 / 4 / 4 |
| CANNOT | 0 | 1 (shmup: shot sfx can't depend on whether the spawn succeeded) | 0 | 0 | 0 |
| "a compiler could run it as written" (1–5) | 3 / 3 / 3 | 3 / 2 / 2 | 3 / 3 / 2 | 4 / 4 / 4 | 4 / 4 / 4 |

About half of every file's inventions trace to the same gaps in the shared runtime (listed below), not to the notation. All three agents said they would write the next game in **Tick** once its frame semantics are pinned down, and in **Elm-TS** until then.

## What each notation taught

- **Tick (waiting).**
  - *Strength:* sequences read like the spec. The shmup's whole stage is a straight-line script: `await wave(360)`, spawn two turrets, `await wave(600)`, …. The boss's phase change is a `race` between a fire loop and `await until hp <= 15` (`bakeoff/shmup/shmup.tick`).
  - *Weakness:* everything the primer left open about one frame. Which runs first, handlers or scripts? Can a handler wait? Does `await until` with an already-true condition cost a frame? When does `every 8` first fire? Its block syntax was also half-specified.
  - *Missing:* a way to suspend other actors (for dialogue, and for "nothing moves while dialogue is open") and a way to pause a scene.
- **Rules (no waiting).**
  - *Strength:* the best notation for the core of a grid game. A Sokoban push is one line.
  - *Weakness:* everything around that line. Correctness depends on rule order the syntax doesn't show. In the platformer, gravity must sit above the jump rule, or F2's 34 px jump silently becomes 33.75. In the top-down game, the A press that closes a dialogue reopens it if the rules are ordered wrong. In the shmup, the wave steps had to be listed in reverse.
  - *Other costs:* guards repeat (the same `Hero h, h.alive` sits on 21 of the platformer's 46 rules), and my own first Pong had a bug that fired a speed-up on every frame of overlap. Grid rewrites belong in the final language only as a sub-notation for grid games.
- **JSON.** No advantage anywhere. The real logic lives in expression strings, so JSON is a wrapper around a second, unspecified language. It has no comments and no locals, and strings need escaped quotes. It should be a possible storage format at most, never what an agent writes.
- **Elm-TS (explicit state).**
  - *Strength:* the least ambiguous notation, and familiar syntax means few surprises. Pause is trivial because the author owns the frame loop.
  - *Weakness:* every fade, dialogue and timer becomes a field and a branch, and it ends up close to C's size. Every runtime service that creates objects (map spawns) has to be threaded through the model.
- **C.** Unambiguous, and blocking calls make screen flow the clearest of all (`title(); play_match(); result();`). Its size comes from hand-written bookkeeping and from the lack of bindings for the runtime's types. Its blocking style is a point *for* sequential scripts, not for C.

## Gaps in the shared runtime (and my mistakes)

These hit every notation, so they say more about what any gbhl runtime needs than about the notations.

- **`fx` couldn't hold a position.** I defined it as signed 8.8 (maximum about 127.996), then said positions use it, on a 160 px screen. All three agents caught this. The real language needs a deliberate numeric design: at least a wide position type (12.4, or 16.8) and a narrow velocity type.
- **The window layer can't put a HUD at the top.** It covers the screen from a given row down. The spec asked for top HUDs anyway; that needs a mid-screen split or a background row. A runtime should offer HUD placements the hardware can actually do and say what each costs.
- **Missing services:** printing numbers (`SCORE 001200`), a hitbox anchor, asking which tiles sit under a hitbox, giving a tile kind a GBC palette, saying which map is on screen, text over a scrolling background, and suspending a scene's time (pause, modal dialogue).
- **Spec errors**, all caught by the agents or by my own re-reading: the jump-apex arithmetic (fixed twice), spawn x meaning the left edge in one wave and the center in another, and a top HUD on the window layer. This is the oracle idea working in miniature: precise acceptance behaviors expose a sloppy spec.

## How this fits the prior-art survey

The survey's pushback agrees with these results and sharpens them:

- **Define time first:** one logical tick per input sample, and a compile-time rule that every loop must wait somewhere.
- **The oracle compares logical state at tick boundaries,** not pixels per frame.
- **Compile scripts the way Céu does:** a resume point at each `await`, plus a fixed memory block in which sequential code shares space and parallel code gets its own.
- **Scenes are first-class,** because memory is allocated per scene.
- **The background view is incremental,** with a per-frame write budget.
- **Genre breadth comes from one script language plus engine kernels:** reusable pieces for platformer physics, grid movement, top-down movement and shmup pools.

## Recommendation (for Ben to rule on)

1. **The game model is a synchronous reactive script language: Tick's model, rebuilt from scratch with precise semantics.**
   - Define the tick first: exactly what runs in a frame, in what order, and what is visible to what.
   - Use one regular block grammar, plus pure functions.
   - Make **scenes and suspension** first-class: pause, modal dialogue, and freezes scoped to a group of actors.
   - Support `let x = await f()`.
2. **Compile it like Céu**, into an IR of explicit resume points and fixed memory. The IR is Elm-TS's precision in machine form: the reference interpreter runs it, the compiler lowers it to assembly, and the budgets live there.
3. **Engine kernels** carry the genre-specific weight: platformer physics with coyote time and a jump buffer, grid movement with undo, top-down movement, shmup pools and flicker. Kernels are configured by data and overridden from scripts. Rules-style grid rewrites belong in the grid kernel.
4. **Add sub-notations where a domain has a better one:** maps as text with a legend (every notation already did this), a dialogue language in the style of Ink or Yarn, a table of what happens when one kind of object touches another, and win/lose conditions written as declarations.
5. **JSON** is at most a storage or interchange format, and never what an agent writes.

## Caveats

- Everything is on paper; nothing was compiled or run. The platformer agent checked F1–F4's numbers with a throwaway Python model, and the C files passed a syntax check against stub headers.
- Token counts are approximate (see above). Re-run `tokcount.py` with `ANTHROPIC_API_KEY` set before quoting any figure outside this doc.
- I designed Tick and wrote it for Pong and Sokoban, so its calibration versions may flatter it. The three fresh agents weren't told which notation was the hypothesis, and they reached the same verdict independently.
- One author per game. Author skill and spec ambiguity both add noise, and each figure is a single sample.
