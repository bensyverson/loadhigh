# The song driver in Rust (`ldh-music`)

*2026-12-01, leaf `T1IPp5` (agent musicport), under `JNuC4c`. Built from [the spike](2026-12-01-music-driver-spike.md)'s verdict and [the player-audio plan](2026-12-01-player-audio.md). What exists, how it was held to the ROM, what it does not do, and what the interpreter must give it.*

## What was built

`crates/ldh-music`, a core crate (no I/O, no dependency, builds for `wasm32-unknown-unknown`: `cargo build -p ldh-music --target wasm32-unknown-unknown`; the core-crates test holds it to no I/O: `cargo test -p ldh --test core_crates_do_no_io`). About 1,400 lines of Rust with its comments, over ten modules each under 400, a routine-by-routine port of `crates/ldh-gb/src/hugedriver/hUGEDriver.asm` (not edited). The driver's 100 bytes of WRAM are a flat array at the asm's own offsets, so `ptr_to_channel_member`, the 8-bit offset arithmetic and each effect's register conventions are the asm's, not a re-derivation.

- `Driver`: `hUGE_init` (`new`, `restart`, `load`) and `hUGE_dosound` (`tick(mask) -> Result<Vec<(u16, u8)>, Fault>`), with a shadow of the sound registers because the driver reads some back (`NR12`, `NR43`, `NR51`, `NR32`, the start registers).
- `Runtime`: what the ROM's runtime does around the driver (`ldh-gb/src/music.rs`): the `music` statements (`play`, `pause`, `rewind`, `stop`), `end_tick(mask)` (MusicPublish), `frame()` (MusicTake's silence, then MusicTick's one driver tick). `music stop`, replace and rewind write what the ROM writes.
- `Song::from_blob`: gbcli's packed blob, refused by name for a non-empty `6xy` routine (`SongError::Routine { index }`).

## The song-data seam (criterion eJc): gbcli's packed blob

Decided and noted on the leaf before any code: option (a). gbcli's `song` op takes `packed: true` and answers `blob` beside `asm` (`../gbcli/crates/music/src/blob.rs`, branch `wt/songblob`): the asm's own layout (descriptor, order list, patterns, subpatterns, instruments, routines, routines table, waves, in the asm's order and with its optimizations), every pointer an offset from the first byte. `ldh-assets` asks for it on every song and carries it as `SongArt::blob` (ldh-ir; skipped in the LIR's JSON when empty). The `gbcli-music` dependency (b) was not taken and its wasm32 build not tried.

Two departures from the leaf's sketch. (1) **The routines are not empty in the blob.** A routine is assembly text in the song and machine code in the ROM; the blob keeps its text bytes plus the `ret` the asm adds, so the layout is the ROM's when every routine is empty, and the reader finds a non-empty one by its length (a routine of one byte is just `ret`). The refusal is then the port's, by name, not gbcli's. (2) **The protocol number stays 13.** `packed` is an optional request field and `blob` an optional answer field, and gbcli's own rule (`crates/protocol/src/version.rs`) bumps only for a breaking change. LoadHigh's `SongArgs { .. }` literals do need `packed:` and its `SongAsm` readers need nothing, so loadhigh compiles only against a gbcli with the field: the rev bump is the gate.

## How it was held to the ROM

The oracle is the ROM's own register writes, as music_rom.rs already reads them: a game that plays the song is built by `ldh build`, and each tick's record carries the writes made by code in a PC range (`$sound`'s writer): the "Sound Driver" section (the driver) and `MusicSilence`..`MusicSongs` (the runtime's silence). The port is ticked once per program tick, with the mute mask and statements of that tick, and the two lists are compared tick by tick, in order, as `(address, value)`. There is no tolerance and no frame offset: record k is the frame that takes tick k's publish (the first note lands in the tick that ran `music`).

| What | Result | Command |
|---|---|---|
| The 15 hUGETracker files of gbcli's corpus (`hugetracker-samples/`, not 16) | every write equal over each whole song, 3,031 to 18,519 ticks, 4,344 to 103,203 writes | `LDH_GBCLI=… GBCLI_TEST_ROMS=… cargo test -p ldh --test it music_port:: -- --ignored` |
| `every_effect_but_6xx.song` (CC0), mask 0 and pulse 2 + noise | equal, 1,144 and 814 writes over 919 ticks | same |
| The three examples' songs: shmup theme (mask 0, and its Play scene's pulse 1, pulse 2, noise), rpg overworld and battle (mask 0, and pulse 2 as an inline tone holds it) | equal | same |
| The real shmup game's Title scene, a banked ROM from `ldh build examples/shmup` | 765 writes equal over 950 ticks | same |
| `music` stop, replace, rewind, pause, and a stop and a play in one tick, a rewind while paused, on two small songs, at three masks | equal, 126, 90 and 102 writes over 210 ticks | same |
| Frozen copies of nine scenarios | `cargo test -p ldh-music` (warm, 0.01 s, no gbcli); `prerelease_port_fixtures_are_what_the_rom_makes` checks the files still come out byte for byte | `fixtures/music/`, fixtures/README.md |

What the ROM hid, found by running it. (1) **The boot ROM's registers matter.** A first `Cxy` or `Axy` reads an envelope register the driver has not written (Reed - Funkabeer's Revenge starts with `C00` on pulse one: NR12 reads back 0xF3, so the write is 3). The shadow starts from the DMG boot values, then a LoadHigh program's sound init (NR50 0x77, NR51 0xFF, only when the program uses sound; without it NR51 stays 0xF3, which the host passes to `observe`). (2) **One corpus song reads past the note table.** Tempest - Kekri asks for note 252 on pulse 1 (tick 821), which the ROM answers with bytes that follow the driver, `0x56FA`: build-dependent. The port refuses it (`Fault::NoteOutOfTable`); `Driver::set_table_tail` takes the bytes, and the test gives it the ROM's own after the fault, then the whole song (9,751 ticks) is equal. (3) **`3xy` and `7xy` in a subpattern are undefined on the ROM**: `do_effect` enters an effect one byte in, which skips the tick-0 test of most effects (so in a subpattern they act every tick, which the port does) but lands inside the two-byte `jr` of those two. `Fault::SubpatternEffect`; no corpus song or example does it.

The warm suite was mutation-checked: fifteen deliberate one-line breaks of the port (vibrato depth, volume-slide saturation, `Bxy`/`Dxy` offsets, the noise step width, the wave channel's retrigger, subpattern jumps, silence levels, the rewind request, the stop kill, `tick_time`, the boot NR12) each fail at least one warm test. Seven survived the frozen songs from the corpus and the CC0 song (vibrato depth, saturation, the `Bxy` offset, the rewind request, `6xy` skipping the note, tone-portamento underflow, the boot NR22), which is why `fixtures/music/stress.song` and the hand-built tests (tests/it/) exist; after them none survives.

## What the port does not do

> **2026-12-02:** the display-off offset is accepted, not modeled, and the player's wiring is built: [2026-12-02-music-wire.md](2026-12-02-music-wire.md).

- **Timer-ticked songs and display-off ticks.** `ldh-assets` refuses `timer on`; the ROM also ticks the driver from the timer while the display is off (startup, a cut), which a player's frame loop does not mirror. The test harness strips the `timer on` line of a `.song` before building (the line changes how often the driver is called, not what it does).
- **A lag frame.** A VBlank with no new tick takes only `MusicTick`, not `MusicTake`; `Runtime::frame` is take-and-tick together, which is every frame when no tick lags.
- **Reads past the blob's end** are 0; a corpus song that reads past a table reads the next table, which the blob keeps in the asm's order. Only a pointer read there differs (offsets, not addresses), and none of the 19 songs does.
- **CGB.** The shadow is the DMG's.
- **`6xy` with code** (refused by name), `music fade` (no such statement).

## What the interpreter must give the player (not built; a later leaf)

`Runtime` needs exactly this per tick, none of which the trace's `MusicRecord { song, state }` carries:

1. The `music` statements that ran this tick, **in order**, each as `Play(handle)`, `Pause`, `Rewind` or `Stop`: including a `rewind`, a `music NAME` of the current song, and a `stop` followed by `music NAME` in one tick (a restart the record cannot show). `Runtime` computes the restart itself from the sequence, as the ROM's `wMusicReq` does. `Play(0)` and a handle the program has no song for do nothing, as on the ROM.
2. The **mask at the tick's end**: the scene's `voices` bits (pulse1 1, pulse2 2, wave 4, noise 8) plus pulse 2 while an inline tone sounds (`wEffTone`; the sound step's state). It is what `end_tick(mask)` takes, and what `MusicSilence` leaves alone.
3. **Song handles** numbered as the ROM numbers them: declaration order, from 1, with `ldh-assets`' `SongArt::blob`s in the same order (`Runtime::new(songs)`).
4. For `ldh-player`'s `Live`, one `end_tick` then one `frame()` per displayed frame, feeding the writes to `ldh-apu`; and `Runtime::observe(address, value)` for every sound-register write the program's own effects make, since the driver reads some back and shares `NR50`/`NR51` with effects (W-SONG-SETS-MIX). On the ROM the VBlank handler runs the sound step (step 5a) before the driver's tick (step 6), so within a frame the effect writes precede the song's, and the last writer wins.
5. A `Fault` from `frame()` is the song's undefined behavior; the player decides (stop the song, or play on silent).

## Decisions made, and where Ben would pick another

- **Seam (a), the blob, over the `gbcli-music` dependency.** (b) reads easier but pulls `gbcli-core`, `gbcli-audio` and `gbcli-view` into a wasm build (unverified) and replicates the export's layout quirks by hand. Pick (b) only if gbcli declines the blob.
- **A fault, not a guess, for a note past the table.** A player that must not stop could treat it as silence; that is one match arm in the player, and the port stays exact.
- **The probe games use `use std.sound`**, so the shadow starts from the sound-init NR51 (0xFF), the case the shmup and rpg games are in. A ROM with songs and no sound init would observe 0xF3 instead.
