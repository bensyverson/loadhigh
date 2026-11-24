# The Haiku pass over three example games (leaf TLRpK3, second pass)

Written 2026-11-24 (session 90). The example-games plan ([2026-11-23-example-games-plan.md](2026-11-23-example-games-plan.md)) left open whether a weaker-model pass repeats the games. Ben ruled on 2026-11-24: Haiku-class agents, three games (shmup, rogue, a platformer), the minimal brief of memory `dx-briefs-minimal`: the game's description, its constraints, where to write, the three-report format, and "work from `ldh`, `ldh help` and the README". Each agent had its own worktree, was told not to read `crates/`, `project/design/`, the same-named Opus example or any report, and was asked to say if it read anything beyond help to resolve a question.

## Outcome

| Game | Built | Tests on both executors | Where it fell short of the brief |
|---|---|---|---|
| Platformer (`examples/haiku-platformer`) | a 64x18 scrolling level, variable jump, three walkers, coins, spikes, a flag, three lives, level-clear and game-over scenes | 9 pass, 0 diverged (`ldh test --on both`, run on main) | no test walks to the flag (the win is tested by setting `outcome`), because teleports past the camera streamer's per-tick budget fail |
| Rogue (`examples/haiku-rogue`) | seeded `ram` world streamed with the camera, gold, six chasing foes, a wipe into a non-streamed boss lair, a save keeping the seed | 5 pass, 0 diverged | the world is 64x48, not 64x64 (a larger `ram` map overruns WRAM or does not place); foe combat is untested |
| Shmup (`examples/haiku-shmup`) | title, waves of twelve foes, enemy bolts, auto-fire, three lives, score, game over | 8 pass, 0 diverged | about twenty live objects, not dozens: sixteen foes overran the frame (112%), eighteen did not fit one bank; worst Play tick 14,815 M-cycles of 17,556 |

Every agent reported that it read only `ldh help` and the README. All three built working, tested games on both executors, so a Haiku-class agent can use the toolchain from its help. The unfinished parts are limits the toolchain imposes on any author (the `ram` map size, the frame budget), not parts the agents did not understand.

## Suspected bugs, and what reproducing them found

Six claims came out of the reports. ver1 reproduced each with a minimal program (and I re-ran the two red probes on main):

| Claim | Result |
|---|---|
| a script-less actor's animation diverges through a `cut` (platformer) | **real**: the ROM keeps animating a handlers-only actor through a cut; the interpreter freezes it as 04 line 160 says. Leaf `LSmRj7`; red probe `haiku_divergences.rs` |
| `shown()` after a cut lags six ticks on the ROM (platformer G1, shmup T7) | **real**, one bug: the same lag in both games. Leaf `JDQzFa`; red probe |
| a legend spawn of a pooled kind made one walker, not three | specified: spawn points arm as the camera reaches them (05 ▸ Spawn points in maps); `ldh help` does not say so |
| `kill f` of the calling actor skipped the rest of the caller | specified: the proc stops at that statement, as at a bare `kill` (04 line 34); the help does not mention the by-parameter case |
| one actor cannot walk two maps | a documented, tested limit: a `ram` map's shadow lives in the showing scene's memory (patterns.md Errata 62); the checker is silent and the build refuses |
| (shmup) game over after a cut | the second claim above |

## Friction the reports record

The reports have the exact messages; the themes, for the next help pass:

- Diagnostics that name the wrong cause: an indent in copied recipe output reports a map cell missing from the legend; the write-budget and camera errors name the wrong remedy; `ldh budget --wram` on an over-full map prints `unsupported` where its help promises a report; `ldh build` refused a valid program with `unsupported` and only suggested `ldh run`.
- Help gaps: no size limit for a `ram` map; off-screen spawn-point arming; `tileprops` keys `hazard` and `exit` (found in the std.platformer `Hit` record); the by-parameter `kill`; `ldh new` is named but not built.
- Smaller: every clean `check` or `test` prints an unexplained `rev … h-…` line; `ldh fmt --check` exits 0 while listing an unformatted file; `ldh run --shot` is native 160x144 with no scale option; nothing in the toolchain writes `.pixels` text, so the platformer and the rogue's boss art came from small scripts (the platformer's `art/make_art.py` is kept).

## Not done

The comparison with the Opus runs is a read of the older reports, not a measurement; these three runs did not count tokens or turns. The Sonnet-class pass the plan mentions is not run. The six suspected bugs above are settled (two real, four specified or limits); the friction list is not yet filed as leaves under `TLRpK3` (Ben's rule in memory `dx-briefs-minimal`: a gap the agent had to read source for becomes a leaf; none of the three agents read source, so none qualifies on that rule).
