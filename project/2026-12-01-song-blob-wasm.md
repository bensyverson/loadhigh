# Can the song blob be made in a browser? Yes: gbcli-music without its piano roll

*2026-12-01, spike `eZf1Ck` (agent songwasm), under `JNuC4c`. Answers the open seam in [the music-port note](2026-12-01-music-port.md) and [the music-in-the-players plan](2026-12-01-player-music.md). The gbcli change is on branch `wt/songwasm` (worktree `/Users/ben/git/gbcli/.claude/worktrees/songwasm`, based on gbcli `8429efb`), not yet committed or pushed.*

## Answer

The packed blob can be produced in wasm32 by calling `gbcli_music::read_song(bytes)` then `gbcli_music::rgbds_blob(&loaded.song)`, once `gbcli-music` can be built without its piano roll. Before the change it could not be built for wasm32 at all.

## What failed, and why

`cargo build --target wasm32-unknown-unknown -p gbcli-music` (gbcli `8429efb`) fails compiling `sameboy-sys`'s C: `SameBoy/Core/display.c:2:10: fatal error: 'stdlib.h' file not found` (clang has no libc for `wasm32-unknown-unknown`). `cargo tree -p gbcli-music` shows the path: `gbcli-music` → `gbcli-audio` → `gbcli-view` → `gbcli-engine` → `gbcli-sameboy` → `sameboy-sys`. (`gbcli-view` already builds without the emulator's C for pixels, via `gbcli-image`, but it still depends on `gbcli-engine`.)

What in `gbcli-music` needs that chain: only `src/piano.rs` (the piano roll drawn from a song), which uses `gbcli_audio::{piano_roll, ...}`, `gbcli_view::Image` and `gbcli_core::{ApuChannel, Ticks}`. `grep` of `gbcli_audio|gbcli_view|gbcli_core` over `crates/music/src` finds nothing else. The song model, `.uge` reader and writer, song-text parser and writer, the RGBDS asm emitter and `blob.rs` use `std` only.

## What was changed in gbcli

A cargo feature, not a new crate: `gbcli-music` gets `piano` (on by default), and `gbcli-core`, `gbcli-audio` and `gbcli-view` become optional dependencies behind it (`crates/music/Cargo.toml`). `piano.rs` and its re-export (`piano_roll`, `PianoMade`) are `#[cfg(feature = "piano")]`. `gbcli-cli` and the server use the default features, so no caller and no `Cargo.lock` line changes. Tests stayed where they are: the piano tests, the golden helper and the one fuzz line are gated on the feature, so `cargo test -p gbcli-music --no-default-features` runs the other 86 tests (readers, writers, asm and blob) with no audio or view crate linked.

Proof (gbcli worktree):

| Check | Command | Result |
|---|---|---|
| wasm32 build, piano off | `cargo build --target wasm32-unknown-unknown -p gbcli-music --no-default-features` | builds (1.2 s) |
| no emulator in the normal tree | `cargo tree -p gbcli-music --no-default-features` | `gbcli-music` alone; the only entry is under `[dev-dependencies]` (`gbcli-engine`, the tests' sha256), which a consumer never builds. `cargo tree -p gbcli-music --no-default-features --target wasm32-unknown-unknown -e normal \| grep -c sameboy` prints 0 |
| default build unchanged | `cargo build -p gbcli-music` | builds, piano on |
| lint | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; the same for `-p gbcli-music --no-default-features` | clean |
| suite | `GBCLI_TEST_ROMS=/Users/ben/git/gbcli/tests/corpus/fetched cargo test --workspace --no-fail-fast` | green except the two known `gbcli-corpus` failures (`docboy_boot::docboys_boot_calibration_rows_pass_from_its_hand_over`, `smoke::smoke_rows_pass_on_their_first_model`, the missing mooneye file) |

Not shown: the blob's bytes were not produced by a running wasm module. The same code compiles for wasm32 and its blob tests pass natively with the feature off; the wiring leaf's own test should run the conversion in a wasm-targeted check if the toolchain allows, or hold it with the native equality below.

The feature is additive, so a consumer that forgets `default-features = false` gets the emulator's C back and the wasm build fails loudly at once (as above); nothing silent. gbcli's `scripts/web/check-wasm.sh` checks `wasm32-wasip1` for other crates and was not changed (rustup's stable there has no `wasm32-unknown-unknown` target guaranteed); the build command above is the guard, recorded in gbcli's `docs/architecture.md`.

## What a wasm host needs

Inputs: the uploaded file's bytes (`&[u8]`) and, for the asm, the descriptor name. No file system, no process.

1. `gbcli_music::read_song(&bytes) -> Result<Loaded, SongError>`: takes a `.uge` (v0 to v6) or gbcli song text, told apart by the first four bytes; `Loaded { format, uge_version, song }`. `SongError` has a `Display` naming line and column for text.
2. `gbcli_music::rgbds_blob(&loaded.song) -> Vec<u8>`: the packed blob, exactly what the `song` op's `blob` answers with `packed: true` (the op calls the same function after `read_song`; `crates/build/src/music.rs`).
3. The timer refusal lives with the caller: gbcli reports `timer: (song.timer_enabled != 0).then_some((song.timer_divider & 0xFF) as u8)` and `ldh-assets` refuses `Some`; a wasm host reads `loaded.song.timer_enabled` the same way.
4. If the page also needs the song's `asm` (`SongArt::asm`), `gbcli_music::rgbds_asm(&loaded.song, &descriptor) -> Vec<u8>` is pure too; the descriptor is `Song::descriptor_of(name)` in ldh.

`.uge` needs nothing beyond `std`: `read_uge` is in the same crate, and with the feature off the crate has no dependencies at all. It is also why the cargo pin must name the git rev of the commit that adds the feature.

## The choice: (a), depend on `gbcli-music`, with the feature off

- **(a)** was kept, as the leaf's first option intended, by splitting the pure half the way gbcli split pixels and images, but as a feature rather than a new crate. It is the smallest change that makes the build pass, keeps every caller and test where they are, and leaves one implementation of the reader and the blob: gbcli's op and ldh's browser call the same two functions, so they cannot drift.
- **(b)**, a separate pure crate that `gbcli-music` re-exports, would give "pure by default" (the safer default) but moves about 1,500 lines and their tests and goldens for no behavior gain, and `gbcli-music` cannot re-export from the crate that needs it for the piano roll without splitting the piano roll out of it anyway. Pick (b) if a second consumer keeps forgetting `default-features = false`, or if the piano roll should become its own crate.
- **(c)**, a prebuilt blob, was not needed. It stays as the fallback only if the pin cannot move.

The earlier worry that `gbcli-music` pulls `gbcli-core`, `gbcli-audio` and `gbcli-view` was true, and the cause was narrower than stated: it was `piano.rs` alone.

## Integrator steps

In `/Users/ben/git/gbcli/.claude/worktrees/songwasm`: commit the six modified files, rebase onto `main`, push, then bump the `rev` of every gbcli git dependency in loadhigh's `Cargo.toml` (they share one rev, today `8429efb9ba23bd33a3144f45eaa42e53eaacd5a1`) when the wiring leaf starts. Proposed gbcli commit message: "Adds a `piano` feature to gbcli-music so the song readers and the blob build for wasm32".
