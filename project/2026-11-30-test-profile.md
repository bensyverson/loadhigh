# The dev profile is optimized, so the warm suite fits its 30 s

The warm suite had grown to 60 to 79 s (handoff 98). `[profile.dev]` now sets `opt-level = 1` and `debug = "line-tables-only"`; no test moved to pre-release.

Apple M5 Pro, 18 CPUs, 2026-11-30, a busy machine (`uptime` load given). Suite binaries: `python3 -I scripts/suite_times.py`. The rest: `/usr/bin/time -p cargo build --workspace --tests --bins` (empty `CARGO_TARGET_DIR`) and `cargo test -q --workspace`, with `CARGO_PROFILE_DEV_OPT_LEVEL` and `CARGO_PROFILE_DEV_DEBUG`.

| Profile | Clean build | Suite | Load |
|---|---|---|---|
| unoptimized | 25 s | 61.6 s summed over binaries | 14 (build), 17 (suite) |
| opt 1 | 56 s | 25 s | 4.5 to 17 |
| opt 1, line tables | 48 s | 41 s first run, 30 s second | 18 to 27 |
| opt 1 in interp, lower, opt, gb only | 30 s | 62 s | 12 to 24 |

Touching one crate and rebuilding costs about the same either way: `ldh-check` 3.8 s unoptimized and 5.7 s optimized, `ldh-interp` and `ldh` under 2 s both.

The cost is a slower first build in each fresh worktree. Passed over: moving the slow tests (the music app's test blocks, 21 s unoptimized and 5 s optimized) to pre-release, which loses warm coverage.

One thing weakens: the tests that a deeply nested program does not overflow the stack now run with optimized frames, which is what `cargo install` ships but not what an unoptimized build would use.
