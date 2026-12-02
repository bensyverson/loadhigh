# Music in the players: the interpreter's events, song conversion in a browser, and the wiring

*2026-12-01. Plan, following [player-audio](2026-12-01-player-audio.md). Imported into `job` under `JNuC4c` on 2026-12-01; the tracker holds the current version of each leaf.*

`ldh-music` (merged, `c7de7deb`) reproduces the ROM's song driver register writes exactly, and `ldh-apu` plays register writes. Three things stand between them and a player that plays a song: the interpreter must say what `music` statements ran and which voices a scene owns (it records only `MusicRecord { song, state }`); a browser has no way to turn a `.song`/`.uge` file into the blob `ldh-music` reads (gbcli does that natively, and `ldh-art` handles images only); and `Live` must run the driver each frame beside the effects and feed one APU.

```yaml
tasks:
  - title: 'The interpreter reports each tick''s music statements and the voice mask'
    ref: music-events
    desc: |
      Why: `ldh-music`'s `Runtime` computes a song's register writes exactly as the ROM does, but it needs, each tick, what the interpreter does not expose: the `music` statements that ran, in order, and the mask of voices the song may not touch. The interpreter's trace record carries only `MusicRecord { song, state }` (crates/ldh-interp/src/music.rs), which hides a `rewind`, a same-song `music NAME` and a stop followed by a play in one tick. Details: project/2026-12-01-music-port.md, last section ("What the interpreter must give the player").

      What: a cheap accessor on `Interp`, like `sound_writes()` (added 2026-12-01 for effects), giving for the last tick: (1) the music statements in the order they ran, each as play-with-song-handle, pause, rewind or stop, with song handles numbered as the ROM numbers them (declaration order from 1); (2) the voice mask at the tick's end (scene `voices`: pulse1 1, pulse2 2, wave 4, noise 8, plus pulse 2 while an inline tone sounds, `wEffTone`, the sound step's state). No change to the trace format unless it is needed; the player reads the accessor, not a record.

      Already decided: the interpreter reports events and does not run the driver ("not the driver, which would be a second hUGEDriver in Rust", music.rs); `ldh-music::Runtime` derives restarts from the sequence itself, as the ROM's request register does.

      Seams: crates/ldh-interp (music.rs, sound.rs, the world state the statements write), `ldh-music`'s `Runtime::{play, pause, rewind, stop, end_tick}` as the consumer.

      Out of scope: wiring to the player (leaf below), `music fade` (no such statement), timer-ticked songs.

      Risks: the order and the same-tick cases are exactly where a port and the ROM diverge; test stop+play in one tick, rewind while paused, and a scene change that changes the mask.
    criteria:
      - 'A test drives the interpreter through play, pause, rewind, same-song play, stop then play in one tick, and a scene change, and the accessor returns the statements in order with the right mask each tick, shown by the test'
      - 'Feeding those events to ldh-music::Runtime for the shmup and rpg example songs gives the same per-tick register writes as the ROM''s (the oracle ldh-music''s own differential tests use), shown by a prerelease_ test with one warm smoke'
  - title: 'Convert songs without gbcli: the browser needs the song blob'
    ref: song-blob-wasm
    labels: [spike]
    desc: |
      Why: `ldh-music` reads a packed blob that gbcli's `song` op makes from a `.song` or `.uge` file; `ldh-art`/`ldh-plan` convert images only. A browser has no gbcli process, so a game with songs (examples/rpg, examples/shmup) cannot play music there until the blob can be made in wasm. The music-port note chose the blob over depending on `gbcli-music` partly because that crate "pulls `gbcli-core`, `gbcli-audio` and `gbcli-view` into a wasm build (unverified)". gbcli has since split its view and image crates (gbcli `f9f5362`), which may have changed that.

      Question: can the blob be produced in wasm? Options: (a) depend on `gbcli-music` (check `cargo build --target wasm32-unknown-unknown -p gbcli-music` and `cargo tree`; if it drags in the emulator, split a pure part in gbcli as was done for pixels, font and image; the new `blob.rs` is at ../gbcli/crates/music/src/blob.rs); (b) make the conversion a pure crate in gbcli that both gbcli's op and ldh depend on; (c) have the page accept a prebuilt blob (a build artifact) and say so. What each answer changes: (a) or (b) means a new leaf to wire it into `ldh-plan::request` like images and fonts; (c) means documenting a manual step and the browser cannot open a raw song.

      Effort: a few hours. Where the finding goes: a dated doc under project/ and a note here; then file the wiring leaf from the answer. gbcli changes need its own worktree and a push (Ben has authorized pushing gbcli for this stage, 2026-12-01).
    criteria:
      - 'The wasm32 build result of gbcli-music (and its dependency tree) is recorded with the commands, and the chosen option is recorded in a dated doc'
      - 'A leaf exists to wire the chosen conversion into ldh-plan and ldh-art (or the doc says why not)'
  - title: 'Play songs in the players: the driver beside the effects, one APU'
    ref: music-wire
    blockedBy: [music-events]
    desc: |
      Why: with the interpreter's events, `ldh-music` and `ldh-apu` can make a song audible. The browser player plays std.sound effects today (project/2026-12-01-web-audio.md) and says music is not played.

      What: in `ldh-player` (shared by the native and wasm hosts), each displayed frame runs the song `Runtime` (`end_tick(mask)` then `frame()`), merges its writes with the tick's effect writes in the ROM's order (the sound step, step 5a, runs before the driver, step 6, last writer wins), feeds one `ldh-apu::Apu`, and calls `Runtime::observe(address, value)` for every sound register write the program's effects make (the driver reads some back and shares NR50/NR51 with effects). A `Fault` from the driver (a note past the table, a 3xy or 7xy in a subpattern: undefined on the ROM) is the player's call: stop the song and show it, never panic. The songs come as blobs in the order the program declares them: natively from `ldh-assets`' `SongArt::blob` (gbcli); for the browser, from whatever the song-conversion leaf decides; until then the web path plays games whose songs it has blobs for and says plainly when a game has songs it cannot convert.

      Already decided: one APU for effects and music; the driver is ticked once a frame (timer-ticked songs are refused upstream); exact register-write equality with the ROM is `ldh-music`'s job and is already held, so this leaf's tests hold the wiring (order, mask, observe, init values), not the driver.

      Seams: crates/ldh-player (audio.rs and the Live/Player layer), crates/ldh-web (setup.rs, game.rs), crates/ldh-music (read-only), ldh-interp's new accessor.

      Out of scope: native audio output (a decision leaf is open); the browser's song conversion (its own leaf); `music fade`.

      Risks: NR51's initial value is 0xFF only when the program uses std.sound, else 0xF3 (the driver reads it back); the ROM ticks the driver from the timer while the display is off (startup, a cut), which a frame loop does not mirror; both are in project/2026-12-01-music-port.md.
    criteria:
      - 'For the rpg and shmup example songs, the register writes a Live produces per frame equal the ROM''s writes (effects and song together) for a scripted run, shown by a prerelease_ test with one warm smoke'
      - 'A song fault stops the song and surfaces an error without a panic, shown by a test'
      - 'The PCM from Live for a song equals ldh-apu fed those writes by hand, shown by a test, and the browser page text says what music plays'
```
