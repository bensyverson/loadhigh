# Where the warm suite's time goes, and what reuse cut (2026-11-23)

Leaf `Z6QWCB` (speed86). The warm suite (`cargo test --quiet --workspace`) took about 46 s wall and 570 CPU-s on the Apple M5 Pro (6 performance and 12 efficiency cores) at load 5 to 19, over its 30 s line. This measures where a ROM test's time goes and cuts it by reusing setup work, with no test changed.

## How it was measured

- **Per process:** a 40-line C wrapper, installed as `gbcli`, `rgbasm`, `rgblink` and `rgbfix` ahead of the real ones on `PATH` (and as `LDH_GBCLI`), `posix_spawn`s the real tool, `wait4`s it and appends its wall, user and system time to a log. `wait4`'s rusage includes the child's reaped descendants on macOS, so a build serve's figures include its RGBDS runs, which are subtracted below. The wrapper and its summing script were scratch tools (not in `scripts/`).
- **One serve's phases:** a captured request stream replayed into `gbcli serve` in a fresh copy of the test's work folder, timing each answer (median of 15).
- **The suite:** `/usr/bin/time -p cargo test --quiet --workspace`, alternating the baseline gbcli (the pinned rev `385a170`, built from cargo's checkout) with the changed one, three times each; load from `uptime` beside each run.

## Where a ROM test's time went (quiet machine, before)

One test, `canvas_rom::hline_vline_fill_and_clipping_agree`, 10 runs serially through the wrapper (149 ms a test):

| Step | Wall | Note |
|---|---|---|
| build serve: spawn and `version` | 5 ms | |
| build serve: 3 RGBDS `--version` probes | 4 ms | every build, every process |
| rgbasm | 3 ms | |
| rgblink | 26 ms | 277 MB touched whatever the input (below) |
| rgbfix | 1 ms | |
| build serve: the rest | about 9 ms | |
| run serve: spawn and `version` | 5 ms | |
| run serve: the boot ROM to the handoff | 40 ms | cached per work folder, so cold every test |
| run serve: to `$ready`, then each tick | 5 ms + about 1 ms a tick | a third of a tick's run is writing its history checkpoint |
| the test process itself | about 40 ms | lowering, the interpreter, the work folder |

## Where the suite's CPU went (before, under load)

From the wrapper over the whole suite (603 CPU-s that run): run serves 273 (45%), the test binaries and cargo about 180 (30%), rgblink 88 (15%), build serves' own work 39, the other RGBDS runs about 20. A warm run spawns about 15,800 processes: 4,082 gbcli serves (2,289 without a session: builds, asset conversions, version checks; 1,793 run serves) and 1,881 builds of 6 RGBDS runs each. Distinct assembly texts: 1,449 of 1,536 builds, so a content-addressed ROM cache would skip only 6% of builds.

Under parallel load the fixed costs swell: 18 concurrent loops of `/usr/bin/true` run at about 1,000 spawns a second in total (1.7 ms each alone, 11.7 ms each 18-way), and rgblink's CPU goes from 23 ms alone to 74 ms 18-way (62 ms of it system time).

## What changed

1. **gbcli keys its boot cache on the header bytes the boot reads, and `GBCLI_BOOT_CACHE` shares it** (gbcli branch `wt/speed86`; gbcli's design §9 update of 2026-11-23). Across the suite's work folders, 1,617 ROMs had 9 distinct boot-visible headers, and 1,504 pairs of boot states from distinct ROMs with equal headers differed only in two metadata bytes. `.cargo/config.toml` sets `GBCLI_BOOT_CACHE=target/gbcli-boot-cache` for every cargo-run process; a gbcli without the variable ignores it.
2. **`Serve`'s drop polls for gbcli's exit from 0.1 ms, backing off to 10 ms** (`crates/ldh-gbcli/src/serve.rs` ▸ `end`): it slept 10 ms before its second check, and gbcli exits within a millisecond, so every drop cost 10 to 15 ms of a test thread. `rv83a_probes::prerelease_timing_dropping_serve_returns_as_soon_as_gbcli_exits` (median drop 15.0 ms before, under 4 ms after).

## Results

`LDH_GBCLI=<gbcli> /usr/bin/time -p cargo test --quiet --workspace`, medians of 3; each pair of rows alternated the baseline gbcli with the changed one, run after run. Every run passed.

| ldh-gbcli's drop | gbcli | wall | user | sys | load (1 min) |
|---|---|---|---|---|---|
| fixed 10 ms poll | baseline | 45.9 s | 400.6 | 171.5 | 5 to 19 |
| fixed 10 ms poll | shared boot cache | 41.4 s | 309.1 | 185.6 | 11 to 18 |
| backoff from 0.1 ms | baseline | 44.2 s | 405.9 | 169.0 | 2 to 21 |
| backoff from 0.1 ms | shared boot cache | 40.3 s | 312.8 | 185.2 | 12 to 20 |

Together: 45.9 s to 40.3 s wall (-12%) and 572 to 498 CPU-s at this load, still over the 30 s line. System time rose about 14 s with the boot cache, unexplained: with less user work, more processes overlap, and the kernel's process-creation and page-fault paths are what contend (above).

## What is left, and what was ruled out

- **rgblink, about 90 CPU-s and the largest system time.** RGBDS 1.0.4's linker gives every possible bank of every section type a `std::deque` (`src/link/assign.cpp`: `memory[type].resize(typeInfo.nbBanks())`), and ROMX has 65,535 banks whatever the flags (`src/linkdefs.cpp`), so each link allocates 65,535 4 KB deque blocks: 277 MB resident, 17,000 page faults, 26 ms alone. No rgblink flag lowers the count, and master is unchanged. An upstream fix (allocate a bank's free space on first use) would take most of it; a ROM cache would not (6% repeats).
- **The RGBDS `--version` probes**, 3 of the 8 processes a ROM test spawns: a cross-process cache keyed on each tool's path, size, mtime and inode would drop them. Not built: it needs a cache location (a generic `GBCLI_CACHE` rather than the boot-specific variable) and a ruling on version-manager shims, whose file does not change when the version behind it does.
- **One serve per test instead of two** (build, then the session in the same process) saves a spawn and a `version` a test, but no protocol op creates a session in a running serve, so it needs a protocol change.
- **History writes.** Each `run` writes a 168 KB history checkpoint, `session.json` and an event-log line (about ten metadata system calls); a third of a one-frame run's time, and the suite writes 3 GB into `target/tmp`. Only a memory-only session mode in gbcli would avoid it.

  > **Done, same day (leaf `Z6QWCB`, speed87):** gbcli's `serve --ephemeral` is that mode and `Serve::start` asks for it; the next doc has the figures. Two items below were measured and not built there: the `--version` probe cache (no suite effect) and one serve per test (about 2% by estimate).
  > [2026-11-23-suite-memory-sessions.md](2026-11-23-suite-memory-sessions.md)

- **A release gbcli** changes a boot by under 10% (36 vs 40 ms; SameBoy's PPU is the cost and is built at `-O3` in both), as the brief's earlier measurement found for whole tests.
- **macOS's first-launch scan (Ben's XProtect question).** The first exec of a new executable file is slow and every later one is not: gbcli (12.6 MB) took 129 ms on its first run after a re-sign under a new identifier and 89 ms as a plain copy, then 7 ms on each repeat; the 95 MB `ldh-oracle` test binary took 450 to 500 ms first, then 7 ms. The cost follows the file, not the code hash (a byte-identical copy pays it too), and scales with size, about 5 ms a MB. None of the files carries `com.apple.quarantine` (only `com.apple.provenance`). The suite runs 20 test binaries (593 MB) and the 85 MB `ldh`, so the first run after a relink of all of them pays about 3 s once; a warm rerun pays nothing, and the 4,082 gbcli execs a run pay it at most once. Smaller debug binaries would shrink it.
