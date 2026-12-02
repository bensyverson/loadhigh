# A player for the interpreter: native first, then the browser

*2026-12-01. Plan. Imported into `job` as `JNuC4c`, under root `MpVDjT` (After edition 1), on 2026-12-01; the tracker holds the current version of every leaf, so change a leaf with `job edit`, not this file.*

## Goal

A person can play a LoadHigh game on the interpreter, without building a ROM or running an emulator. That is the foundation of the web editor and player ([backlog ▸ 2026-11-07](backlog.md), with the larger vision in [2026-11-09-web-environment-vision.md](2026-11-09-web-environment-vision.md)). Ben ruled on 2026-11-16 (rulings ▸ Ninety-seventh round 3) that the interpreter matching the ROM exactly is the path to running games in a browser without the emulator, and that the core crates stay portable for it. The interpreter now agrees with the ROM on the example games' tests, so the player can be trusted to show what the ROM will show.

## What exists

- `Interp::tick(&[Button])` advances one frame and `Interp::frame(&Art)` returns the 160×144 `Framebuffer`; its doc comment says "a host renders it (07 ▸ Portability)". `ldh run` already drives both headlessly with keys, `--shot` and `--trace`.
- The core crates (`ldh-interp`, `ldh-check`, `ldh-syntax`, `ldh-ir`, `ldh-tables`, `ldh-target`, `ldh-std`, `ldh-diag`) contain no `std::fs`, `std::time`, `std::thread` or `std::process` calls (grepped 2026-12-01: `grep -rln "std::fs\|std::time\|std::thread\|std::process" crates/ldh-{interp,check,syntax,ir,tables,target,std,assets,diag}/src`; only `ldh-assets` matched). Nobody has compiled them to `wasm32` yet.
- Art conversion (`ldh-assets`: `convert.rs`, `strips.rs`, `songs.rs`) is the one crate that touches the filesystem, and it converts PNGs through gbcli's rgbgfx. A browser cannot call that.
- The interpreter emits sound and music marks (`sound.rs`, `music.rs`) but synthesizes nothing.

## Order and reasons

1. **Spike: does the core compile to `wasm32`?** Ten minutes of work that settles the plan's main portability risk before anything is built on it.
2. **Native `ldh play`.** Small, proves the tick/frame loop and pacing, and gives people something playable at once. Needs a window dependency, which is Ben's call (CLAUDE.md ▸ Dependencies).
3. **A pure-Rust art converter** in `ldh-assets`, held to rgbgfx's output. The biggest self-contained piece, and the only hard blocker for the browser.
4. **The browser build:** a wasm binding crate and a canvas page.
5. **Audio**, after the silent player works, behind a decision.
6. **A closing demo** that carries the stage's criteria.

Steps 2 and 3 are independent and can run in parallel. Step 4 waits on 1 and 3.

## Decisions that bind several leaves

- **The player shows logic and drawing, not hardware timing.** Lag frames and cycle budgets still come from `ldh build`, gbcli and `ldh measure`; the player says so wherever it is shown (backlog ▸ 2026-11-07).
- **Library plus thin executable.** The frame loop, key map and pacing math live in a library crate that both the native window and the wasm binding call; neither adapter holds a decision (Principles ▸ Library + thin executable).
- **The core crates stay free of I/O.** Anything that reads files, converts art through rgbgfx or opens a window lives outside them.

```yaml
tasks:
  - title: 'Player for the interpreter: native window, then the browser'
    ref: player
    desc: |
      Why: LoadHigh's web editor and player needs the interpreter to run games in a browser, and people want to play a game before building a ROM. The interpreter now agrees with the ROM on the example games' tests (CLAUDE.md ▸ Overview), so a player built on it shows what the ROM will show. Plan: project/2026-12-01-interpreter-player-plan.md.

      What: this container owns the spike, the native `ldh play` verb, the pure-Rust art converter, the wasm build with a canvas page, and the audio decision. Its leaves keep their own descriptions and criteria.

      Out of scope: the editor itself, a ROM build in the browser (SameBoy and RGBDS to wasm: project/2026-11-09-web-environment-vision.md), and hardware-timing fidelity.
    children:
      - title: 'Spike: do the core crates compile to wasm32?'
        ref: wasm-spike
        labels: [spike]
        desc: |
          Why: the browser player rests on the core crates compiling to `wasm32-unknown-unknown`. They were designed to (rulings ▸ Ninety-seventh round 3; backlog ▸ 2026-11-07), and a grep of 2026-12-01 found no `std::fs`, `std::time`, `std::thread` or `std::process` in them, but nobody has compiled them. A hidden blocker found now costs a day; found after the art converter and the binding are built, it costs far more.

          What (an answer, not an artifact): build `ldh-syntax`, `ldh-check`, `ldh-ir`, `ldh-tables`, `ldh-target`, `ldh-std`, `ldh-diag` and `ldh-interp` for `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`, then `cargo build --target wasm32-unknown-unknown -p <crate>` per crate). Record which build, which fail and why, and what each failure would cost to fix. If a dependency or a `std` use blocks one, say whether it is the crate's own code or a third party's. Also record the wasm size of `ldh-interp` plus `ldh-check`, since it bounds page-load time.

          Where the finding goes: a short dated doc under project/ (name the commands and flags that reproduce it, per the evidence rules) and a note on this leaf. Disposable code unless the answer says a crate needs a feature flag, in which case file that as a leaf.

          What each answer changes: all crates build, so the browser leaf proceeds as planned. A crate fails, so file a fix leaf ahead of the browser leaf. The interpreter cannot be made portable cheaply, so the web path needs the plan revised and the backlog entry updated.

          Effort: about an hour.
        criteria:
          - 'Each named crate is recorded as building or not building for wasm32-unknown-unknown, with the command, in a dated doc under project/'
          - 'Every failure names its cause (own code or third party) and a cost to fix, and the browser leaf is edited or unblocked to match'
          - 'The size of the interpreter plus checker as a release wasm build is recorded with the command that produced it'
      - title: 'Decide the window dependency for a native player'
        ref: window-decision
        labels: [decision]
        desc: |
          Why: the native player needs a window and keyboard input, and CLAUDE.md ▸ Dependencies says to ask before adding one. The choice binds the native player leaf.

          Question: which crate opens the window and presents the framebuffer? Options seen: `minifb` (smallest surface, one crate, software framebuffer, little else); `winit` plus `pixels` (more widely used and maintained, more transitive dependencies, GPU path); `sdl2` (also gives audio later, but needs a system library, which is the heaviest to install). What would decide it: the transitive dependency count (`cargo tree`), macOS and Linux support, and whether the audio decision (below) wants the same library.

          Recommendation to open with: `minifb`, because the player needs only a 160×144 buffer scaled by integers and the key state, and a smaller surface is cheaper to keep. Ben decides.

          What waits on it: the `ldh play` leaf.
        criteria:
          - 'The chosen crate, its reason and the rejected options are recorded in a dated doc or ruling, and the `ldh play` leaf names it'
      - title: 'A player library and `ldh play`, native'
        ref: native-player
        blockedBy: [window-decision]
        desc: |
          Why: a person can run a game today only as `ldh run` output (state, trace, a screenshot) or by building a ROM for SameBoy. A playable window is the first thing a human can use, and its frame loop and key map are what the browser player reuses.

          What: a new `ldh play <path>` verb that checks the game, starts the interpreter, and shows it live in a window at an integer scale, taking keyboard input, until the window closes. The loop itself lives in a library (a new crate, or an existing one if that fits better), taking a "frames out, buttons in" shape so a different host, the wasm binding, can call it. The native executable is the thin consumer that owns the window, the clock and the keys.

          Pacing: tick at the DMG's real frame rate, 4194304 / 70224 ≈ 59.7275 Hz, by a fixed-timestep accumulator, not by sleeping 16 ms per frame. If the host stalls, tick a bounded catch-up, not an unbounded one. The player must not tear the frame (draw only a completed tick's framebuffer).

          Keys: map arrows to the D-pad, and pick keys for A, B, Start and Select; show the map in `ldh play --help` and in `ldh help`. Opposing D-pad directions are already refused in `session.rs` (`refuse_opposing`); hold the same rule so a keyboard can't produce a press the hardware can't.

          Already decided: the interpreter's frame output is the renderer's input (backlog ▸ 2026-11-07, "terminal renderer" entry); art still comes from the existing rgbgfx path for this leaf (see the converter leaf for the later swap); games run with their save file semantics as `ldh run` does (read `crates/ldh/src/shot.rs` and `game.rs` for how a run is set up and reuse it).

          Seams: `crates/ldh/src/` (the verb and its args, beside `args_interp.rs`), `ldh-interp`'s `Interp::start`, `tick` and `frame`, `ldh-help` (a topic or entry for the verb), and `shot.rs` for the shared art and placement setup.

          Out of scope: audio (its own leaf), recording or replay, a debugger overlay, a Game Boy-shaped bezel, fast-forward.

          Open questions (the builder's call): the default scale; whether Escape quits; how to show a run error (`RunError`) when the game halts mid-play (print it and close, or hold the last frame with the error in the title).

          Risks: the window crate's event loop wants the main thread on macOS; keep the interpreter on it too rather than adding threads. The interpreter may take longer than 16.7 ms on a heavy tick, and the player should show that, not hide it (a one-line `--fps` readout is enough).
        criteria:
          - 'A test drives the player library with scripted buttons and compares the framebuffer after N ticks with `ldh run --shot` for the same keys, and they are identical for Pong'
          - 'A test on the pacing math shows that a late host ticks at most the bounded catch-up and never ticks twice for one completed frame'
          - '`ldh play examples/pong` opens a window that is playable with the keyboard, shown in a live run on the desktop and a screenshot recorded in the leaf note'
          - '`ldh help` and `ldh play --help` document the verb and the key map, and `ldh help` has a test for the new entry'
      - title: 'A pure-Rust art converter, held to rgbgfx'
        ref: art-converter
        desc: |
          Why: the interpreter needs an `Art` (tile data and palettes from the game's PNGs), and today `ldh-assets` gets it by calling gbcli, which calls RGBDS's rgbgfx. A browser cannot spawn rgbgfx, so the browser player is blocked on a converter that runs without it. This is the one real dependency of the web player named in backlog ▸ 2026-11-07 ("the player needs its own small 2-bit image converter").

          What: a converter, with no I/O and no process spawn, from the image bytes the game's assets reference to the same tile data, tile map and palette bytes rgbgfx produces for the cases LoadHigh uses. It takes bytes in and gives bytes out, so the native host reads files and the browser host passes uploaded ones. It sits in a crate (or a module of `ldh-assets` split from its filesystem code) the wasm build can include. Read `crates/ldh-assets/src/convert.rs` and `strips.rs` first to see exactly which rgbgfx options and shapes LoadHigh asks for, and match those only.

          Already decided: the oracle is rgbgfx's output. The new converter is right when it matches rgbgfx byte-for-byte on every asset in `examples/` and the frozen `fixtures/`; a difference is the converter's bug unless it is a documented rgbgfx quirk. A PNG decoder is needed; `ldh-assets` has a PNG writer for shots. Check whether a decoder exists before choosing, and ask before adding a dependency (CLAUDE.md ▸ Dependencies); a small inflate-based decoder written in-repo is the reasonable alternative, as the backlog's deferred PNG codec entry says.

          Seams: `crates/ldh-assets/src/` (`convert.rs`, `strips.rs`, `songs.rs`), `crates/ldh/src/shot.rs` (where art is prepared for a run), `ldh-oracle` (the pixel and art tests that already hold the interpreter to the ROM).

          Out of scope: switching `ldh build` to the new converter (the ROM keeps the rgbgfx path; the converter serves the interpreter only unless a later leaf decides otherwise), song conversion (the browser player is silent first), and image formats beyond what the examples use.

          Open questions (the builder's call): the crate boundary; how to report an image the converter does not handle (an error naming the file and the unsupported feature, never a silent fallback).

          Risks: rgbgfx has edge cases (palette order, tile deduplication, trailing blank tiles) that the examples may not exercise, so run it against every asset in the repo and compare, not a hand-picked few.
        criteria:
          - 'A test converts every PNG asset under examples/ and fixtures/ and the bytes equal rgbgfx''s for the same options (the comparison runs through gbcli, so it is a prerelease_ test with a named smoke case kept warm)'
          - 'An image outside the supported shapes fails with an error naming the file and the feature, shown by a test'
          - 'The converter and its decoder build for wasm32-unknown-unknown, shown by the spike''s command'
          - '`ldh run --shot` on Pong produces the same PNG with the new converter as with rgbgfx, shown by a byte comparison'
      - title: 'The browser player: a wasm binding and a canvas page'
        ref: web-player
        blockedBy: [wasm-spike, native-player, art-converter]
        desc: |
          Why: this is the part the web editor needs: a LoadHigh game running in a browser tab, with no server, no RGBDS and no emulator.

          What: a thin crate that compiles to wasm and exposes a small surface to JavaScript: load a game from files held in memory (source and image bytes), report check diagnostics, start, tick with a button mask and hand back the 160×144 framebuffer (an RGBA byte buffer the page can draw into a canvas). Plus a plain page (HTML and a little JS, no framework) that loads a game from a folder or a set of files, runs the loop with `requestAnimationFrame`, maps the keyboard, and scales the canvas by integers with `image-rendering: pixelated`. The binding calls the same player library as the native verb, so the key map, pacing math and framebuffer-to-RGBA code are shared.

          Already decided: the wasm binding adds no logic of its own (Principles ▸ Library + thin executable); the page states that it shows logic and drawing and not hardware timing; audio is silent until the audio leaf decides.

          Seams: the player library (native leaf), the art converter (its leaf), the core crates (the spike's findings say which need changes), and gbcli's web spike for how a page and wasm were wired and served (`../gbcli`, branch `spike/web`, `project/2026-11-09-web-spike-findings.md`).

          Out of scope: the editor, saving projects, SameBoy or RGBDS in the browser, audio.

          Open questions: the binding's tooling (`wasm-bindgen` and `wasm-pack` or a hand-written export surface with plain `extern "C"` and a small JS shim). A dependency is a decision to ask Ben about (CLAUDE.md ▸ Dependencies); the hand-written shim avoids one and is the first thing to try, since the surface is four functions. Where the page's files live in the repo (a `web/` folder, say) and how to serve them for a check.

          Risks: the interpreter's tick time under wasm may be several times slower than native; measure it with Pong and the scroller and record it. Uploaded files arrive without paths, so the loader needs a virtual file map keyed by relative path.
        criteria:
          - 'A test in Rust, run natively against the binding''s Rust surface, loads Pong from in-memory files, ticks with scripted buttons and returns a framebuffer equal to `ldh run --shot`'
          - 'Pong plays in a browser tab from the keyboard, served from a local static server, shown in a live run with a screenshot recorded in the leaf note'
          - 'A game with a check error shows the diagnostics and does not start, shown in a live run'
          - 'The per-tick time in the browser for Pong and the scroller is recorded with the browser, the command and the machine'
      - title: 'Decide whether and how the player gets sound'
        ref: audio-decision
        labels: [decision]
        blockedBy: [web-player]
        desc: |
          Why: the interpreter emits sound and music marks (`sound.rs`, `music.rs`) but synthesizes nothing, so the first player is silent. A game with music, such as Stuffie Shuffle (sibling repo `../stuffieshuffle`), is not really playable without it.

          Question: how does the player make sound? Options seen: a small pure-Rust APU model fed by the interpreter's marks (smallest, fully portable, but a second implementation of the sound hardware that must agree with the ROM's); SameBoy's APU compiled to wasm through gbcli's existing wasm work (accurate, but pulls the emulator's sound path in, and the player stays silent for anything the marks don't carry); staying silent and saying so (cheapest; honest while the editor's first goal is logic and drawing). What would decide it: how much of the sound the marks fully determine (read `sound.rs` and how the ROM's driver turns the same statements into register writes), and whether gbcli's wasm build can export audio samples.

          What waits on it: a leaf for sound in the native and browser players, to be written after the decision.
        criteria:
          - 'The choice, its reason and the rejected options are recorded in a dated doc or ruling, and a leaf exists for the chosen path (or the doc says silence is the decision and why)'
      - title: 'Close the player stage with a playable demo'
        ref: player-demo
        blockedBy: [web-player]
        desc: |
          Why: a stage's own definition of done is a leaf (project/agents/planning.md). This one holds the stage's criteria so that closing the last build leaf does not close the stage by itself.

          What: run the finished players against the shipped example games and record what plays and what does not.

          Out of scope: fixing what the run finds; each defect is an issue filed with `--kind issue`, and a design gap is a note on the audio or editor work.
        criteria:
          - 'The native `ldh play` plays Pong, the platformer and Sokoban from the keyboard, shown in live runs with a screenshot of each in the leaf note'
          - 'The browser player plays the same three games, shown in live runs with a screenshot of each in the leaf note'
          - 'For each of the three games, the browser player''s framebuffer after a scripted key sequence equals `ldh run --shot` for the same keys, shown by a test or a byte comparison'
          - 'Anything that fails or differs is filed as an issue, and the leaf note lists each one by id'
```

## Decisions made

- **Window crate: `minifb` (Ben, 2026-12-01).** It is the smallest surface for a 160×144 software buffer plus key state, and it covers macOS, Windows and Linux (recalled, not checked; the native player leaf confirms the build on this machine). Passed over: `winit` + `pixels` (GPU stack, many more transitive dependencies; the fallback if `minifb` fails to build on a platform we need) and `sdl2` (system library to install; would give audio, but sound is decided separately in leaf `Vk9hUF`). The browser player does not use it.
- **Pixel text in the pure converter: split `gbcli-pixels` in gbcli and depend on the pure half (Ben, 2026-12-01).** `gbcli-pixels` (about 770 lines) depends on `gbcli-view` (which pulls `gbcli-core`, `gbcli-engine` and `png`) and on `png` itself, but its text model (`model.rs`, 244 lines) imports only std. The pure model moves into a crate or feature with no `view` or `png` dependency; `ldh-art` depends on it at a pinned rev, as it does on `gbcli-protocol`. Passed over: a port into `ldh-art` (two parsers to keep in sync; the differential test would catch drift but not prevent it), depending on the whole crate (drags the emulator-facing side toward the wasm build, unchecked), and leaving pixel text native-only. The font reader (`gbcli-font`, which depends on `gbcli-pixels`) needs the same look.
