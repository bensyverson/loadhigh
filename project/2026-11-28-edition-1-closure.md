# Edition 1 closure

2026-11-28, ninety-sixth session. Ben asked whether anything was outstanding in edition 1 and, on the answer, asked to close the stale leaves, true up the job tree, write this note, and move the post-gate work to its own container. The music app continues to be iterated, but is marked done for now.

## The definition and the verdict

Edition 1's goal ([the plan](2026-11-09-edition-1-plan.md) ▸ Goal): `ldh` as design part 07 specifies it for edition 1 — check, run, build, the oracle and measure — done when the reference games (the platformer, Sokoban, the scroller, a game whose text is Japanese, and the music app) pass `ldh test --on both` and R7's gate, and every Python spike is retired.

**Met.** All five reference games pass on both executors; R7 holds with 4.6 points of headroom; `fmt`, `lint`, `fix` and `help std` work; no spike Python remains. The reviews of the last Stage 5 commits are recorded below.

## Evidence (run 2026-11-28)

From the repo root after `cargo build -q -p ldh`; gbcli was `/opt/homebrew/bin/gbcli` (0.2.0), set as `LDH_GBCLI` on every call that reaches it.

| Check | Command | Result |
|---|---|---|
| the gate games, on both | `ldh test --on both examples/<game>` for pong, platformer, sokoban, scroller, adventure | 36/36 pass; 0 failed, diverged, skipped, rom-only or errored (pong 7, platformer 8, sokoban 6, scroller 7, adventure 8) |
| the music app, on both | `ldh test crates/ldh-interp/tests/it/music_app --on both --wall-guard 3600` | 59/59 pass, 0 diverged |
| formatting | `ldh fmt --check examples/<game>` for the six game folders | exit 0 on all six |
| `lint`, `fix`, `help std` | `ldh lint examples/pong`; `ldh fix --dry-run examples/pong`; `ldh help std` | exit 0; `help std` lists the nine embedded modules |
| R7, the platformer | `LDH_GBCLI=… python3 -I -B scripts/r7_figures.py target/e1close-r7` | coin8 9,733 M = 55.4% of the 17,556 M frame, 0 ticks over; run-jump 8,331 (47.5%), ceiling 8,367 (47.7%), stand 6,883 (39.5%), goto 7,701 (43.9%) |
| R7, Sokoban | `LDH_GBCLI=… python3 -I -B scripts/r7_figures.py target/e1close-r7-soko sokoban` | run600 7,128 M = 40.6%, 0 over; p-wall 3,851, p-free 6,457, p-shove and undo-shove 7,029 |
| the music app's tempo | the l8a1Y8 measurements ([music tick cost](2026-11-26-music-tick-cost.md) ▸ 2026-11-27) | worst tick 16,863 M (notes every 4/8/4/2) and 16,886 M (every step), 0 of 300 over the frame, 1.000 frames a tick, 7.469 frames a step |
| the pre-release suite | `LDH_GBCLI=… scripts/pre-release.sh` | exit 0 over b0719383: 32 `test result: ok` groups, no failures (ldh 39, ldh-check 14, ldh-interp 17, ldh-lower 5, ldh-oracle 1,436, and the timing pass) |

The [Stage 5 gate run](2026-11-22-stage-5-gate-run.md)'s R7 figures (coin8 10,471 M, 59.6%) are superseded: step 4.6b's held bytes and 4.7's first pointer argument moved them. R7's gate is 60% of the frame, 10,533.6 M.

## The Stage 5 gate's five

Stage 4's gate tested Pong, the platformer, Sokoban, the scroller and the music app (42 tests). Stage 5's gate tested Pong, the platformer, Sokoban, the scroller and the Japanese adventure (36 tests), leaving the music app out because it lives under `crates/ldh-interp/tests/it/music_app/`. Neither run alone covered the plan's five (the platformer, Sokoban, the scroller, the Japanese game and the music app). This closure counts the music app by its 59/59 run below and the Japanese game by the 36/36 run. The app's move to `examples/music/` is packaging, not a gate criterion, and continues under the post-edition-1 root.

## The music app

Ben is continuing to iterate it, but marks it done for now. It passes on both and plays at 120 bpm. What remains is art and packaging, not language or toolchain: the real creatures (`ScqeEB`), screens and Ben's playtest (`e4zM73`), the move to `examples/music/` with README, ROM and the OFL texts (`6v2ySJ`), the S12/S14 comparison report (`HG0a4v`), the optional sprite editor (`eFtMWy`), and per-pose part shifts (`oKMkVI`). All were moved to the post-edition-1 root.

## The tree

- **Closed as done in fact:** `dxb8Ne` (the music tick), `nWOptG` (the built-in font, built as `48YRJQ` in ebe29a01), `O8mMWz` (all four ROM-look gaps, built by nAfYnz and ebe29a01).
- **Filed and fixed during closure:** `cqU4ZK`, the text-hole divergence the backend review found in `PkkxZK`; `PkkxZK` is now labeled reviewed with it.
- **Filed after edition 1:** `L5J4we` (the tick disassembler's undefined `$E?` opcodes and its sampled cross-check), `c9zNkN` (`rv198`'s plain variant), and `B678n2` (the SUSPECTED `region.rs ▸ plant` fragility).
- **Closed with edition 1:** `sPsKnv` (the music app, done for now), `Yj5hvF` (the example-games container), `IRIXTp` (the Eighty-eighth round's remainder), `nTMObh` (Stage 5), `lOMskt` (edition 1).
- **Moved to `MpVDjT` "After edition 1: the work left for later":** the typed backend list `sdKXAx` (with `IdDPyd` and its four open children), `0NnAAF`, `xIvSHR`, `oKMkVI`, `MXR7Ww`, `KJpgLi`, `VCOSu8`, `AWPVOP`, `IiDDKq`, the example-games container `TLRpK3` and kernels `XoJUoU` (with their open DX leaves), and the music app's open leaves listed above.

## Reviews

Three independent reviewers covered the Stage 5 commits that had no `reviewed` label:

- **`e1rev-backend`** read `8525eed6` (`BzqakT`, sound), `f1af3402` (`u3kGMn`, sound; one SUSPECTED robustness note filed as `B678n2` — `track/region.rs ▸ plant` is sound only because `sweep::paying` drops the region), `9436e426`/`25f0f15d` (`PkkxZK`), and `3040732b` (`l8a1Y8`, sound; 59/59 on both, and the clock and sound state are identical tick for tick with the change reverted). `PkkxZK`'s review found a medium defect: a proc's private local text holding a text hole still diverged, because `ops::text_places` did not name `Op::TextCopy`'s `src`. It was filed as `cqU4ZK` and fixed in this session: `text_places` now returns the `src`, the new `opt_forward` test is red then green, and `text_local_proc`'s end-to-end GAME now draws `let m = "<{a}>"` in a proc and passes on both. `PkkxZK` is labeled reviewed with that fix.
- **`e1rev-check`** read `261970d8` (`2lAALZ`, sound): canonical diagnostic dumps for 18 synthetic programs and the whole corpus are byte-identical, the quadratic is gone, every suggestion edit is unchanged, and the shmup corpus verdict fix is correct. Its one INFO observation (the corpus probe's shadow-mode exemption lets a `KNOWN_DIAGNOSTICS` entry pass on presence alone) is pre-existing and is not a finding.
- **`e1rev-tests`** read `d7e380e2` (`a4wpra`, sound with two low findings filed as `L5J4we` — the five undefined `$E?` opcodes decode as 2 bytes, and the gbcli-opcode cross-check is only an 11-case sample), `bf678e2f` (`LNiXGK`, sound; both warm probes fail when the removed advance is restored), `4ada98d3` (`VTEF3Z`, sound; both halves of the rule are live), and `6cdaa6ea`/`a4edf648` (`Z6QWCB`, sound; 1237 tests moved exactly, discovery counts match, and the mutations fail loudly). Its two `rv198` findings are filed as `c9zNkN`.

The leaves with no product code are out of review's scope and left unlabeled: `3dQQDg` (this run's gate doc), `eCJPor` (an investigation), `OcJKf2` (dissolved), `oEmi92` (documented), and `bUYajW` (a gbcli-side fix).

## Not edition 1

The post-edition-1 root owns work that is real but not part of the edition's definition of done: the typed backend's remaining register work, the performance recoveries, the example games and their DX findings, the remaining stored-text and variable-font forms, the music app's packaging and art, the pixel oracle, and the pre-release wall-guard hardening. A defect in edition 1's shipped behavior is an issue, filed with `--kind issue`, not work there.

## Reproduce

```sh
cargo build -q -p ldh
LDH_GBCLI=/opt/homebrew/bin/gbcli target/debug/ldh test --on both examples/platformer
LDH_GBCLI=/opt/homebrew/bin/gbcli target/debug/ldh test crates/ldh-interp/tests/it/music_app --on both --wall-guard 3600
LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py target/e1close-r7
LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py target/e1close-r7-soko sokoban
```
