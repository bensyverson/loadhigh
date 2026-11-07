# Plan: notation bake-off (2026-11-07)

## Goal

Find out, by writing real games rather than arguing in the abstract, which way of *expressing* a Game Boy game lets an agent write it most compactly, most correctly and with the highest ceiling. This is the first concrete step toward gbhl ("Game Boy High Level"); nothing here is a commitment to a notation.

## Context

- The working hypothesis is a layer stack: **DESIGN.md-style intent → game model → IR (resources, budgets) → RGBDS assembly built by [gbcli](../../gbcli/)**. The game model has executable semantics off-hardware, so the spec is the test oracle: the ROM must match a reference interpreter frame by frame, and the model can be fuzzed and played before compiling.
- Ben's bar for genre breadth: one language should be able to express **any** of the common genres, and gbhl ships an example per genre as a starting point.
- The prior-art survey runs in parallel: [2026-11-07-prior-art-survey.md](2026-11-07-prior-art-survey.md).

## Method

1. **Reference games** — five small games covering distinct genres and mechanics, each specified once in prose with acceptance behaviors: [bakeoff/specs.md](bakeoff/specs.md). The behaviors double as the first sketch of game-level tests.
2. **Candidate notations** — each gets a one-page primer under `bakeoff/primers/`. Primers are the notation's whole documentation, on purpose: a fresh agent writing from the primer alone measures the *cost to learn*.
3. **Write every game in every notation**, plus GBDK-style C as the baseline to beat. The main thread writes the first two games to calibrate the primers; fresh agents write the rest from the primers alone and report where each notation strained.
4. **Measure and judge** with `scripts/tokcount.py`: tokens per game (cost per game), primer size (cost to learn), errors and strain reports (expressiveness), and whether each version is precise enough that a compiler or interpreter could run it unambiguously.

Out of scope: art and audio encoding (games refer to tiles, sprites and sound effects by name); the IR; any implementation.

## Tasks

Imported 2026-11-07 into `job`; the tracker is now the live version.

```yaml
tasks:
  - title: Notation bake-off
    desc: |
      Compare candidate notations for expressing a Game Boy game by writing five reference games in each. Plan: project/2026-11-07-notation-bakeoff-plan.md.
    children:
      - title: Specify the reference games
        ref: specs
        desc: |
          Write project/bakeoff/specs.md: five small games (Pong, Sokoban, one-screen platformer, top-down room with an NPC and dialogue, vertical shmup), each with screens, entities, rules, view and numbered acceptance behaviors precise enough to become tests. Art and audio by name only.
        criteria:
          - specs.md covers all five games with acceptance behaviors
      - title: Write the token-count script
        ref: tok
        desc: |
          scripts/tokcount.py reports bytes, lines, and a token count for each file. It uses the Anthropic count_tokens API when ANTHROPIC_API_KEY is set, and otherwise a documented regex approximation, labeled as such in its output.
        criteria:
          - the script runs over project/bakeoff and labels which counting method it used
      - title: Draft the notation primers
        ref: primers
        blockedBy: [specs]
        desc: |
          One-page primer per candidate notation under project/bakeoff/primers/. Candidates to start: JSON scene/event format (GB Studio-like), rewrite rules (PuzzleScript-like, extended), a synchronous reactive DSL (Céu-like, model/update/view), and a TypeScript embedded DSL; C (GBDK-style) is the baseline and needs no primer. Revisit the set once the prior-art survey lands.
        criteria:
          - each candidate has a primer under one page
      - title: Write Pong and Sokoban in every notation
        ref: calib
        blockedBy: [primers]
        desc: |
          Main thread writes games 1 and 2 in every notation plus C, revising primers where they prove ambiguous. Files go in project/bakeoff/<game>/<notation>.<ext>.
        criteria:
          - ten files exist, each implementing every acceptance behavior or marking the ones it cannot express
      - title: Write the remaining games from primers alone
        ref: rest
        blockedBy: [calib]
        desc: |
          Fresh agents, one per game (platformer, top-down, shmup), write the game in every notation plus C from specs.md and the primers only, and report where each notation strained.
        criteria:
          - fifteen files exist, with a strain report per game
      - title: Write the bake-off findings
        blockedBy: [rest, tok]
        desc: |
          Dated findings doc: token counts per game and notation (with the command that produced them), primer sizes, strain points, ceiling, and a recommendation on the shape of the gbhl game model, for Ben to rule on.
        criteria:
          - findings doc exists with reproducible figures and a recommendation
```
