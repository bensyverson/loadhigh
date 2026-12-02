# web/

The browser player: pick a LoadHigh game folder and play it in a tab, on the interpreter. No server, no RGBDS, no emulator, nothing uploaded.

It shows the game's logic and drawing. It does not show hardware timing (lag frames and cycle budgets come from `ldh build`, `ldh measure` and gbcli), and a game with a font is not supported yet (the pure art converter refuses it by name).

Sound plays after you press Enable sound: the game's `std.sound` effects and its songs (`.song` and `.uge` files, converted in the page), through a model of the sound chip. A song may run a few frames ahead of the ROM's after a scene starts, a song the player cannot play stops the music with a note under the game, and a song that asks for the timer is refused (project/2026-12-02-music-wire.md).

## Build and serve

```
rustup target add wasm32-unknown-unknown
scripts/build-web.sh
python3 -m http.server 8000 --directory web
```

Open <http://localhost:8000/>, choose a game folder (for example `examples/pong`) or drop it on the page, click the screen, and play. A game that does not check lists its diagnostics and does not start.

Keys, the same as `ldh play`: arrows are the D-pad, `X` is A, `Z` is B, `Enter` is Start, `Backspace` is Select. Press the Enable sound button once (browsers allow sound only after a click) to hear `std.sound` effects; `M` mutes.

## How it is wired

| File | What it is |
|---|---|
| `index.html`, `app.js` | The page: folder input and drop, the `requestAnimationFrame` loop, the keyboard, an integer-scaled `image-rendering: pixelated` canvas. |
| `audio.js`, `audio-worklet.js`, `ring.js` | Sound out: a user-gesture `AudioContext`, an `AudioWorklet` (or a `ScriptProcessorNode` if the worklet will not load) pulling from `ring.js`, a small jitter buffer that primes before playing and fades instead of clicking when a frame is late. The samples themselves are Rust's (`ldh-player`'s `Audio` over `ldh-apu`); see [the web audio note](../project/2026-12-01-web-audio.md). |
| `ldh.js` | A plain ES module over the wasm's C-ABI exports; copies bytes in and out of wasm memory and decides nothing. Also used by the Node test. |
| `ldh_web.wasm` | Built by `scripts/build-web.sh` from `crates/ldh-web`; not committed. |

`crates/ldh-web` is `ldh-player`'s `Live` loop behind a hand-written `extern "C"` surface (no `wasm-bindgen`, no dependency added): files in as a path-to-bytes map, check diagnostics out as text, key down and up, `update(ms)` returning whether a new frame is ready, the frame as 160 by 144 RGBA. Its art comes from `ldh-plan` and `ldh-art`, so no gbcli. The key map, the opposing-direction rule and the DMG-rate pacing are `ldh-player`'s, shared with `ldh play`.

## Held by tests

- `cargo test -p ldh-web` drives the library and the exports natively.
- `cargo test -p ldh --test it web_parity` compares the in-memory player's frame after scripted keys with `ldh run --shot` for Pong (PNG art) and haiku-platformer (pixel text); needs gbcli (`LDH_GBCLI`).
- `cargo test -p ldh-web --test it -- --ignored prerelease_wasm` builds the release wasm and runs it under Node, comparing its frame byte for byte with native, and records ms per tick (`--nocapture`). Skips if `node` is not on PATH.

- `cargo test -p ldh-web --test it -- --ignored prerelease_wasm_pcm prerelease_ring` runs the sound under Node: the wasm's PCM equals native's byte for byte, and `ring.js` holds a late frame without a step.
- The speaker half (the worklet, the fallback, the mute) has never run in this repo's tests: no browser was reachable. A person checks it by pressing Enable sound, loading a `std.sound` game (for example `fixtures/apu/` has one-file programs to copy into a folder) and pressing its key.

## Traps

- **A game reloaded in one tab keeps the old one's memory** → the interpreter borrows its checked program, so the binding leaks it per load; `app.js` makes a fresh wasm instance per game, which frees the heap. Do the same in any new host. (confirmed 2026-12-01)
- **`std::time::Instant` panics at run time on wasm32-unknown-unknown** → pass elapsed time in from the page; use no `Instant` or `SystemTime` in the wasm path. (confirmed 2026-12-01)
