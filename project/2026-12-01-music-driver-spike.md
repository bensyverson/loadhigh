# Spike: can hUGEDriver be ported to Rust for the players?

*2026-12-01, leaf `ZYyKlr` (agent musicspike), under `JNuC4c`. Read-only except this note. Answers the questions in [project/2026-12-01-player-audio.md](2026-12-01-player-audio.md). Verdict: port it, with three seams the plan did not name (a song data blob from gbcli, music events the trace does not carry, and the mute mask). The port leaf is filed from this.*

Reproduce every figure from the main checkout `/Users/ben/git/loadhigh` with the commands beside it. `$GBCLI` is the sibling repo `/Users/ben/git/gbcli`.

## 1. The driver's size

The ROM plays songs with hUGEDriver, vendored byte for byte at `crates/ldh-gb/src/hugedriver/hUGEDriver.asm` (identical to `$GBCLI/crates/build/data/hUGEDriver/hUGEDriver.asm`, checked `cmp`; provenance in `.../SOURCE`: SuperDisk/hUGEDriver commit a3cbd0ce, the driver hUGETracker 1.0.11 ships, public domain). It is not in `ldh-target`, `ldh-lower` or `ldh-assets` as logic; those only link it, reserve its WRAM and tick it (`crates/ldh-gb/src/hugedriver.rs`: `hUGE_init`, `hUGE_dosound`, `_hUGE_mute_mask`).

| Figure | Value | Command |
|---|---|---|
| Lines in the file | 1,896 | `wc -l hUGEDriver.asm` |
| Instruction and label lines (no blank, no comment) | 1,274 | `grep -vcE '^\s*(;.*)?$' hUGEDriver.asm` |
| Blank / comment-only lines | 320 / 302 | `grep -c '^\s*$'`, `grep -cE '^\s*;'` |
| WRAM the driver keeps | 100 bytes (`order_cnt` to `end_zero`) | `Song::DRIVER_WRAM_BYTES`, `crates/ldh-ir/src/lir/songs.rs` |
| Top-level (non-local) labels | 120 | `grep -cE '^[A-Za-z_][A-Za-z0-9_]*:' hUGEDriver.asm` |

The asm is not "a few hundred lines of logic", but most of it is the same logic written four times because Z80 has no loops over channels: `process_ch1` to `process_ch4` (lines 1408 to 1700), `play_chN_note` (488 to 570), `update_channel_freq` (419 to 481), and `process_effects` (1700 to 1806). A Rust port loops over a channel array. The distinct behaviors, with the asm line spans (`grep -n` of the label list in `hUGEDriver.asm`):

- **Song start and reload** (`hUGE_init`, `load_patterns`, `hUGE_mute_channel`, `hUGE_set_position`; lines 154 to 290, 855): copy the descriptor's 18 pointer bytes to WRAM (the descriptor is 21 bytes: tempo, the order-count pointer, then those), point each channel at its order's first pattern, zero state.
- **Sequencing** (`tick_time`, 1806 to 1893): ticks per row (`speed`), row advance, order advance, loop, row break (`Dxx`), position jump (`Bxx`), with `next_order`/`row_break`/`loop_order`, plus the single-step flags.
- **Row and note reading** (`get_current_row`, `get_current_note`, `get_note_period`, `get_note_poly`; 291 to 397): a pattern cell is a packed note and instrument and effect (three bytes a row, 64 rows a pattern: `dn` in `hUGE.inc`); the period comes from `note_table` (the 72-entry table at 1895 (`dw` count in `hUGE_note_table.inc`), `hUGE_note_table.inc`); channel 4 maps a note to a polynomial counter byte.
- **Per-channel playback** (`play_note`, `setup_instrument_pointer`, `process_chN`; 1372 to 1700): instrument lookup by kind (duty, wave, noise), the register writes (NRx0 to NRx4), retrigger and the high-byte mask, wave-RAM reload with `update_ch3_waveform`.
- **Subpatterns** (`do_table`, 570 to 640): each instrument can carry a 32-row table of notes, jumps and effects that runs per tick (rows past 31 and jumps past J15 are never played, `crates/music/src/playable.rs`).
- **Fifteen effects** (`do_effect` jump table at 678; each `fx_*`, 705 to 1360): `0xy` arpeggio, `1xy`/`2xy` portamento, `3xy` tone portamento, `4xy` vibrato, `5xy` master volume (writes NR50), `6xy` call routine, `7xy` note delay, `8xy` pan (NR51), `9xy` duty, `Axy` volume slide, `Bxy` jump, `Cxy` set volume, `Dxy` pattern break, `Exy` note cut, `Fxy` speed. Per tick they act on the channel state; `Cxy`, `9xy` and `Axy` also write NRx1/NRx2.
- **Mute mask** (`checkMute` macro, in every `process_chN` and effect path): a voice whose bit is set in `_hUGE_mute_mask` gets no register writes from the driver.

`6xy` runs Z80 code stored in the song (a `routine` block): a port cannot execute it. gbcli's emitter writes 16 empty `ret` routines when a song declares none (`$GBCLI/crates/music/src/asm.rs`; seen in `gbcli song examples/shmup/assets/song/theme.song --asm OUT`, lines 391 and after), and none of the example songs or the 16 hUGETracker corpus exports use `6` in a played cell (below). The port refuses a song with a non-empty routine by name.

## 2. How songs are packed for it

`ldh-assets` (`crates/ldh-assets/src/songs.rs`) resolves each `song` declaration's file (`assets/song/NAME.uge`, hUGETracker's, or `NAME.song`, gbcli's text form) and asks `gbcli serve` for `Op::Song`, which answers RGBDS source (`SongArt { name, asm }`), `gbcli-music`'s `rgbds_asm`, a port of hUGETracker's own export (`$GBCLI/crates/music/src/asm.rs`, 500 lines; `crates/music` in all is 3,571 lines with the `.uge` reader, the text parser and a piano roll). The build assembles it with `rgbasm`; the driver reads it as bytes. Layout, from `gbcli song examples/shmup/assets/song/theme.song --asm OUT`:

1. **Descriptor** (label `song_NAME::`): `db ticks_per_row`, then `dw` pointers to `order_cnt`, to the four channels' order lists, to the three instrument tables (duty, wave, noise), to `routines`, and to `waves`. It is 21 bytes: `hUGE_init` reads the tempo and the order-count pointer, then copies the other 18.
2. **Orders**: `order_cnt: db N*2` and `order1` to `order4`, each a list of `dw` pattern pointers.
3. **Patterns**: each 64 rows of `dn note,instrument,$exy` (a note and instrument nibble pair and a 12-bit effect), deduplicated by content; a pattern is shared across channels.
4. **Instruments** per kind, each a few bytes (envelope, duty or wave and volume level, length, subpattern pointer), and subpatterns (32 rows).
5. **Routines** (code), the `routines:` pointer table, then the 16 waves.

Sizes seen (`wc -c` of the `--asm` output; `grep -cE '^\s*(db|dw)'` for data lines): `examples/shmup/assets/song/theme.song` 7,880 bytes of source, `examples/rpg/assets/song/overworld_song.uge` 11,727, `battle_song.uge` 15,507. Every address is a label the linker resolves, so **the asm cannot be fed to a port as text without an assembler**: a browser has no rgbasm. Two ways to give the port bytes are in the leaf; the recommendation is a relocatable blob from gbcli (section 4).

`.uge` reading and text parsing are not needed at run time if the host converts before the page loads, which the browser flow already does for art through `ldh-art`; the open question (below) is who converts.

## 3. What `MusicRecord` tells a player

`MusicRecord { song: Option<String>, state: Stopped | Playing | Paused }` (`crates/ldh-ir/src/trace.rs`), built by `crates/ldh-interp/src/music.rs` `traced` only in a program that declares a `song`. The interpreter's own header says it models "the current song and whether it plays, not the driver, which would be a second hUGEDriver in Rust". The statements (`Music` enum, `crates/ldh-ir/src/ast/stmt.rs:284`): `Play(song)`, `Pause`, `Stop`, `Rewind`. There is **no `fade` statement** (it is parked in `project/backlog.md`; `project/2026-11-21-song-path.md` ▸ Corrected 2026-11-22). The effects of each statement, in `music::statement`:

- `music NAME`: same song current (playing or paused) continues; any other song replaces and restarts. State becomes Playing.
- `pause`: state Paused, the song's place kept.
- `stop`: state Stopped, song cleared.
- `rewind`: **no change to the record**, by the code's own comment ("restarts the current song in its state, which the state does not show").

What a driver port needs and the record does not carry, each a reason a player cannot work from the trace alone:

1. **Restart events.** `rewind`, `music NAME` after a `stop` in the same tick, and `music NAME` of the current song after a pause are not distinguishable by comparing consecutive records. (A restart is invisible; a continue-from-pause is visible only as Paused to Playing.) The player needs an event per tick: `Play(song, restart: bool)`, `Pause`, `Rewind`, `Stop`.
2. **The driver's position** (row, order, tick, per-channel period/volume/table row). The interpreter does not track it, and should not: the port owns it. The record is therefore not comparable to the ROM's position, which the ROM exposes only through WRAM (`hUGEDriver` section) that the oracle can read.
3. **The mute mask.** On the ROM the runtime writes `_hUGE_mute_mask` with the scene's `voices` at a scene start, and after every `music NAME` also every voice a running effect holds (`project/2026-11-21-song-path.md` ▸ 3). The interpreter has the scene's voices and the sound step's effect voices, but the trace does not name them. The port must receive the mask each tick.
4. **The silence writes** of `music stop`/replace/rewind: the ROM's runtime restarts each voice the mask leaves the song at level 0 (`ldh-gb` `music.rs` ▸ `MusicSilence`, per the 2026-11-22 correction). These are register writes the interpreter does not make. A port that only replays the driver would leave notes ringing after `stop`.
5. **Tick timing.** The driver runs once a frame in VBlank step 6, from the timer on a display-off tick; `timer on` songs are refused by `ldh-assets`. A player ticking per interpreter tick matches the first case; display-off ticks (a cut, start-up) are a risk the port must tick like the ROM or document.
6. **Master volume and pan** (`5xy`/`8xy`) are shared with `std.sound` (W-SONG-SETS-MIX); the port and the effect stream must land in one write order per frame, and the comparison needs the ROM's order.

## 4. Recommendation and size estimate

**Port it.** The driver is bounded (about 1,300 instruction lines, one source file, public domain, pinned and checksummed), deterministic, and has a strong oracle. Passed over: running the Z80 (an emulator in the page, which the plan rejects), and SameBoy's APU alone (does not play songs).

Size, an estimate and not a measurement (no port exists): 700 to 1,000 lines of Rust for `ldh-music`, because the four-fold channel duplication collapses to loops and a table; I estimated about 0.6 lines of Rust per instruction line over the 1,274, rounded up for the effects. Add 150 to 250 lines for a reader of the song blob, and 300 to 500 lines of tests and harness. It is a single module set under 400 lines each (rows and notes, channel state, effects, subpatterns, sequencing), so no file crosses the readable-size ceiling.

**Data seam (needs deciding, recommend a)**:

- (a) gbcli gains a packed-blob output (a `Op::Song` field or a flag: the descriptor's bytes with every pointer made an offset from the blob start, routines as an empty table), the shape the driver already has; the port reads it with no tracker knowledge. This is a sibling-repo change (protocol bump, as the image split was). Pro: exact bytes the ROM reads, including the quirks `asm.rs` keeps (reads past tables). Con: a gbcli leaf first.
- (b) Depend on `gbcli-music`'s typed `Song` and port from the model. Pro: easier to read. Con: `gbcli-music` pulls `gbcli-core`, `gbcli-audio`, `gbcli-view` (its `Cargo.toml`); whether those build for wasm32 is **not verified here**, and `project/2026-11-21-song-path.md` already rejected the dependency for the host build; the export's layout quirks would not be replicated exactly.
- (c) Parse the emitted asm text back into bytes. Fragile; rejected.

**Oracle.** The comparison is the gbcli engine that already holds the emitter to hUGETracker: `$GBCLI/crates/build/tests/it/music_equiv.rs` builds a ROM per song (the starter's player plus the vendored driver) and runs `equiv`, which compares every frame's sound-register writes (`gbcli_engine::equiv::compare`, `EquivSpec`, `AudioCompare`); the decoded write log is `gbcli run --audio-log` (`$GBCLI/crates/audio`, `decode`; `ApuWriteMade { effect, ... }` in `crates/protocol/src/equiv.rs`). For the port: run the real ROM through `gbcli serve` for N frames to get the log, tag each write with its frame, run the port for the same frames from the same song blob and mask, and require the lists to be equal frame by frame, in order, as `(address, value)`. Exact equality, not a tolerance: the driver is deterministic and both sides are register writes.

Two caveats the leaf must handle: a ROM test boots through `hUGE_init` at the boot handover (frame alignment is what `equiv` already does: "Every comparison starts at the boot ROM's handover"), and a `music` statement's own writes (mask, silence) are LoadHigh runtime writes, not the driver's, so the port covers them by a second differential through `ldh test --on both`'s `sound` field for tiny programs.

## 5. Which games use songs

Searched with `grep -rnE '^\s*song\b|music [a-z]' examples ../stuffieshuffle/game` and `find ... -name '*.uge' -o -name '*.song'`:

| Game | Songs | Notes |
|---|---|---|
| `examples/rpg` | `overworld_song.uge`, `battle_song.uge` (78 KB each), `music overworld_song` (rpg.ldh:361), `music battle_song` (598) | real hUGETracker files; played notes only |
| `examples/shmup` | `assets/song/theme.song`, `music theme` (game.ldh:59) | text form; the scene owns the squares and noise for effects, so only the wave bass plays: a live mute-mask case |
| `../stuffieshuffle/game` | **none** | declares no `song`; its music is `std.sequencer` calling effects (`game/draw.ldh:29,119`), so it is covered by the `ldh-apu` effects path alone. The plan's "Stuffie Shuffle ... music" worry is about effects, not the driver |

Coverage a port gets from those three songs is thin: every played cell in them is `$000` (no effects at all) and none has a subpattern (counts from `gbcli song FILE --asm`, then `grep -hoE '^ dn [^,]+,[0-9]+,\$[0-9A-F]{3}'`: 512, 768 and 320 cells, all `$000`). They test notes, instruments, envelopes, speed and the order loop, but not the 15 effects, subpatterns, or `Bxx`/`Dxx`. The fixtures that do:

> **Correction (2026-12-01, leaf `T1IPp5`):** the fetched corpus holds 15 `.uge` files, not 16 (`ls $GBCLI/tests/corpus/fetched/hugetracker-samples/*.uge | wc -l`; gbcli's own `music_equiv.rs` lists 15). The 16 here and in the leaf text was wrong (cause not found).

- `$GBCLI/tests/corpus/fetched/hugetracker-samples/*.uge`: 16 real songs; their RGBDS exports in `.../hugetracker-exports/*.asm`. Effect histogram over the 16 exports (`cat *.asm | grep -hoE '^\s*dn ...' | sed ... | sort | uniq -c`): 0:20,256 (including the empty effect), 1:77, 2:1,062, 3:507, 4:1,965, 5:65, 7:19, 8:320, 9:367, A:384, B:22, C:5,002, D:9, E:772, F:1,077, and no `6`.
- `$GBCLI/crates/build/tests/data/every_effect_but_6xx.song` (CC0), the effect-complete song; gbcli's own register comparison already runs the whole of it.

The port test should loop over the corpus and the test song, and over the three examples' songs with the mute mask set to `0` and to the scene's voices.

## What this changes in the plan

- The plan's music leaf stays, now sized and with its seams named; filed under `JNuC4c` (leaf ids in the note on `ZYyKlr`).
- A decision for the main thread: ask gbcli for the blob (a). If it declines, take (b) after one check that `gbcli-music` builds for `wasm32-unknown-unknown`.
- The web and player audio leaves need no change for effects. Stuffie Shuffle is not blocked on the port.
- The trace/`Live` need a `MusicEvent` stream (item 1, 3, 4 of section 3), which is a change in `ldh-interp` and `ldh-ir`, not in the trace's comparison, and is in the port leaf.

## Not verified

Port size is an estimate. Whether `gbcli-music`'s dependencies build for wasm32 was not tried. The effect histogram comes from the exports' text, with `Routine` labels counted as present in all (480 matches of `hUGE_Routine_N:` over 16 files is 30 per file, so the labels exist but their bodies were not read for non-empty code; `every_effect_but_6xx` and the empty routines in `theme.song`'s export are the evidence 6xy is unused, not a proof for all 16). No gbcli session was run for a register log; that is the port leaf's first step.
