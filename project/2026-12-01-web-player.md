# The browser player: wasm binding and canvas page (2026-12-01)

Leaf fxUvJv. A game folder runs in a browser tab on the interpreter, from `crates/ldh-web` (a hand-written C-ABI binding over `ldh-player`'s `Live`) and `web/` (page and shim). How to build and serve it: [web/README.md](../web/README.md).

## What was proven

The spike ([2026-12-01-wasm32-spike.md](2026-12-01-wasm32-spike.md)) only compiled. This leaf ran the loop.

- **Wasm frames equal native frames, byte for byte,** for Pong (PNG art) and haiku-platformer (pixel text), after 150 and 120 scripted ticks, with the wasm run under Node. `cargo test -p ldh-web --test it -- --ignored prerelease_wasm` (builds the release wasm with `scripts/build-web.sh`, runs `crates/ldh-web/tests/node/run.mjs`).
- **The in-memory player's frame equals `ldh run --shot`** (gbcli's art, the ROM-side oracle) for the same two games and scripts: `LDH_GBCLI=... cargo test -p ldh --test it web_parity`. Both cases were mutated (a key moved, a key swapped) and fail, so they are sensitive.
- So wasm = native in-memory player = `ldh run --shot`.

## Newly reachable, and what holds each

| Path | Held by |
|---|---|
| Files from a path-to-bytes map instead of `std::fs` (source policy is `ldh-check`'s `source_files` over a `Listing`) | `ldh-web` tests/it/files.rs, game.rs |
| Art from `ldh-plan` + `ldh-art` instead of gbcli | `web_parity` (both art kinds) |
| Placement (holds, parted sprites, sheets) rebuilt from the same steps as `shot::placement_for` | `web_parity`; see Findings 3 |
| Keys, opposing-direction rule, pacing, RGBA: `ldh-player`'s, not re-decided | ldh-player's own tests; the exports test drives them through the C ABI |
| The C-ABI surface (alloc, handles, diagnostics, key, update, frame) | `ldh-web` tests/it/exports.rs (native, real pointers), and Node (wasm) |
| 32-bit `usize` in code that was only ever built for 64-bit | Finding 1, and the Node frame tests |

## Timing

`cargo test --release -p ldh-web --test it prerelease_wasm_tick_time -- --ignored --nocapture`, 2026-12-01, Apple M5 Pro, Node (V8) running the wasm built by `scripts/build-web.sh` (opt-level z, LTO), native being the same `Game` in a default release test build, 600 ticks each, no keys:

| Game | wasm in Node | native release | ratio |
|---|---|---|---|
| Pong | 0.77 ms/tick | 0.29 ms/tick | 2.7x |
| scroller | 1.56 ms/tick | 0.49 ms/tick | 3.2x |

A tick budget is 16.74 ms, so both have large headroom. This is **Node, not a browser**: no browser was reachable in this session (no Chrome; Safari only, which needs its automation switched on by hand). Criteria V2p, l6E and RUl (a live browser run, screenshot, in-browser timing) are not met; the page shows its own ms-per-tick figure after 30 frames for the integrator to read.

Size: `web/ldh_web.wasm` is 6.7 MB raw, 1.6 MiB gzip -9 at opt-level z (`LDH_WEB_OPT_LEVEL=3` is larger and faster; not measured).

## Findings

1. **`ldh-lower` did not build for wasm32.** The spike did not list it. `stored_says.rs` packed a literal key with `<< 40` into a `usize`, a compile-time overflow where `usize` is 32 bits. Fixed at the source: the key is a `u64` through a new `Literals::index_wide`; the 64-bit behavior is unchanged (the full suite passes). Anything else that assumes a 64-bit `usize` and does not overflow at compile time would show only at run time; the two Node frame tests are the check so far, and the other example games have not been run in wasm.
2. **The spike's "all core crates build" covered eight crates.** `ldh-lower` (needed for `holds`), `ldh-plan`, `ldh-art`, `ldh-player` and `ldh-assets` were not in it; with the fix in 1 they all build for wasm32, shown by building `ldh-web`.
3. **Placement is duplicated.** `crates/ldh/src/shot.rs` (`placement`, `placement_for`) lives in the host crate with `std::fs` and gbcli entangled, so `crates/ldh-web/src/setup.rs` repeats its 25 pure lines (holds, parted sprites, sprite sheets). A change to native placement must be made in both until it moves to a pure crate (`ldh-plan` or `ldh-assets`, owned by other agents this session). Also not reproduced: `strip_size_faults` (needs the PNG header read through `ldh_assets::strip_sizes`, which reads files) and variable fonts and `missing_glyphs` (fonts are refused by the converter anyway). A game with a tileset strip that does not fit its maps is therefore not refused by the browser player as D-TILES-STRIP-SIZE; it fails or draws as the converter does.
4. **`ldh-web` links `ldh-assets`** (for `parts::parts`), which brings the gbcli driver into the wasm as dead code (never called) and makes `ldh-web` a host crate in `core_crates_do_no_io`'s list. Moving `parts` into a pure crate would drop both.
5. **Memory.** The interpreter borrows its checked program, so each load leaks it (`Box::leak`, documented in `setup::start`). The page makes a fresh wasm instance per game, which frees everything; no `unsafe` reclamation was written.

## Not done

Audio; the editor; a font; the browser run and its screenshot; headless-browser tooling (none available).
