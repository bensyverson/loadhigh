# Memory-only gbcli sessions for the ROM tests, and two cuts measured and dropped (2026-11-23)

Leaf `Z6QWCB` (speed87), the round after [2026-11-23-suite-reuse.md](2026-11-23-suite-reuse.md). The warm suite was still over its 30 s line at 38 to 49 s wall under a machine load of 9 to 36 (other agents' builds), so figures below are medians of 3 alternating runs and are about relative change, not the absolute line.

## What changed

`ldh_gbcli::Serve::start` now starts `gbcli serve --ephemeral` (crates/ldh-gbcli/src/serve.rs), which keeps a session's history, checkpoints, `session.json`, event log and lock in gbcli's memory and writes nothing under `.gbcli/` (gbcli branch `wt/speed87`: `Bundle::ephemeral`, `docs/architecture.md` ▸ The ephemeral bundle). Everything the harness does is a request to a live serve, and no test or verb reads a session back from disk (`grep` for `.gbcli`, `sessions`, `.gbck` over `crates/` finds only the folders tests create), so the answers are the same: gbcli's `serve_ephemeral::every_op_answers_as_it_does_over_a_disk_bundle` compares a twelve-request script byte for byte.

`Serve::start` is also what `ldh test --on rom` and `ldh measure` use, so they run ephemeral too: both start in a temporary work folder of their own, and their sessions (`test-N`, `measure`) were never reused or listed. A gbcli from before the flag has the same protocol number and refuses an unknown flag with a usage error, so `Serve::start` retries once without it when that error comes back (an older gbcli still works; the retry costs one wasted spawn). Tests: `crates/ldh-oracle/tests/it/serve_ephemeral.rs` (fake gbcli scripts: asks for the flag; an old one is started without it; another failure is not retried). Run against the real pre-flag gbcli, `canvas_rom::hline_vline_fill_and_clipping_agree` passes through the retry.

`.cargo/config.toml` and the protocol pin are unchanged: the flag is not a protocol field, so `PROTOCOL_VERSION` stays 12, and the pinned `gbcli-protocol` rev (385a170) has everything `Serve` uses.

## Results

`LDH_GBCLI=<gbcli> /usr/bin/time -p cargo test --quiet --workspace` (`zsh bench.sh 3 base=… eph=…`, a scratch script that alternates the rows), baseline a second worktree of main with main's gbcli source built as `gbcli-base`, changed this tree with the flag-aware gbcli; both ran every test and passed. Load is the 1-minute average at each run's start.

| row | wall (3 runs) | median wall | median user | median sys | load |
|---|---|---|---|---|---|
| baseline | 48.9, 42.3, 41.9 | 42.3 s | 314.2 | 194.0 | 9 to 16 |
| ephemeral sessions | 38.8, 35.5, 40.5 | 38.8 s | 317.2 | 137.7 | 13 to 19 |

-8% wall and -29% system time; user time is unchanged. `target/tmp` after three runs: 2.2 GB (baseline) and 217 MB.

## Measured and dropped

- **Caching gbcli's RGBDS `--version` probes** (3 of a ROM test's 8 process starts; per process and, keyed by path, mtime, ctime, size and inode, across processes). Built and tested in gbcli, then removed: a build serve costs 2.1 ms CPU less (54 to 52 ms; `serve --ephemeral` building the starter project, 40 alternated runs, load 28), but the suite did not move: medians 37.4 s without and 40.2 s with, user 315.8 and 316.1, sys 141.4 and 140.8, although 5,600 of its roughly 15,000 process starts were gone. So the 1,000 spawns a second the last round measured is not what limits the suite. The patch is in gbcli's `project/2026-11-23-toolchain-probe-cache.patch`, with the backlog entry there.
- **One serve per test** (open the session in the serve that built the ROM). No existing op does it (`docs/architecture.md`: "No protocol op creates a session"), so it needs a new op. Not built: a start, `version` and exit of `gbcli serve --ephemeral` measured 5.2 ms CPU (200 cycles, alone and 12 in parallel), times about 1,800 run serves is about 9 CPU-s of 450, or 2%, below the line and inside the noise; and the pin is by git rev, so a new op means a rev bump on both sides with a fallback for an older gbcli. gbcli's backlog has the entry.

## Still open

The suite remains above 30 s wall on a loaded machine. What is left is as the last round found it: rgblink's 277 MB of deque blocks a link (about 90 CPU-s and most of the system time), the run serves' emulation, and the test processes themselves.
