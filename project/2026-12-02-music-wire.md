# Songs play in the players: the driver beside the effects, one APU

*2026-12-02, leaf `vL2uEg` (agent musicplay), under `JNuC4c`. Follows [player-music](2026-12-01-player-music.md), [the music port](2026-12-01-music-port.md) and [web-audio](2026-12-01-web-audio.md). The speaker half (a browser's `AudioWorklet` playing these samples) was not heard: no browser was reachable from this session.*

## What it does

`ldh-player`'s `Player` (under `Live`, so the native player and the wasm `Game` share it) runs `ldh-music`'s `Runtime` once a tick, beside the effects, and feeds one `ldh-apu::Apu`.

- `music.rs` (`Music`): each tick, the interpreter's `music_events()` go to `play`/`pause`/`rewind`/`stop` in order, `voice_mask()` to `end_tick`, every `sound_writes()` entry to `Runtime::observe`, then `frame()` gives the driver's writes.
- `Player::step` merges the tick's writes as the ROM's VBlank handler does: the sound step's (step 5a) first, the driver's (step 6) after, so the last writer wins. That list is what `Audio::tick` renders. `Live::tick_writes()` is the merged list, `Live::song_writes()` the driver's share, `Live::music_error()` why the songs are not playing.
- **A `Fault`** (a note past the table, a `3xy` or `7xy` in a subpattern) stops the songs and is never a panic: the faulting tick's frame holds the silence that ends the voices the song held (`stop`, `end_tick`, `frame`), the driver is dropped, `music_error()` names the song and the fault, and the game and its effects play on. A blob `Song::from_blob` refuses (a `6xy` routine with code) leaves the game without music, with the same error.
- **NR51's start.** `Interp::has_sound()` (the program reaches std.sound) says whether the ROM's start-up writes the mix. A program with std.sound gets the ROM's init writes ahead of tick 0 (as before) and the driver's shadow of NR51 at 0xFF; a program without it gets neither: the shadow's NR51 is the boot ROM's 0xF3 (`observe`) and `Audio::without_rom_init` leaves the APU at the handoff's state, which is what its ROM does.
- **Songs come from** `SongArt::blob`s in declaration order: the browser's `Game::songs()` (converted in wasm by `ldh-art`, no gbcli), natively `shot::songs_for` (gbcli) inside `ldh play`'s `live::open`, which now renders audio at 48,000 Hz so `Live::pcm()` carries the music for a later native output leaf (the window plays nothing; it tells a music error on stderr when it closes). The render costs a few percent of a core natively (apu doc).
- **The page** says what plays (effects and songs, through the chip model) and what it does not (below). `Game::music_error()`, `ldh_game_music_error_ptr`/`_len` and `game.musicError` carry the error to a line under the game.

## The decision: display-off ticks are accepted, not modeled

The ROM ticks the driver from the timer while a scene start has the display off, so past a scene start its driver runs two or more ticks ahead of a frame loop (leaf note, finding 1: the shmup diverges at tick 310, Title to Play; the rpg at tick 41).

Options:

- **(a) Model it.** The interpreter would have to say how many frames each scene start keeps the display off, then the player run that many extra driver ticks. That count is the ROM's cycle cost of the scene's loading (its tiles, tilemaps, palettes, which `ldh measure`'s display-off figure reports per scene), and the interpreter models no cycles. The extra ticks would be a guess or a second model of the loader; "held by the scene-crossing differentials" would then hold only the guess.
- **(b) Accept the offset, say so.** The two frame loops differ by a few frames of song position after a scene start; nothing else changes (the same notes, the same order, the same register writes, shifted).

Chosen: **(b).** The audio is already within about 10% RMS of SameBoy for a pulse (apu doc), so an offset of tens of milliseconds in a song's position is smaller than the model's other differences, and (a) needs cycle counts the interpreter does not have. The page and `web/README.md` say it. What would pick (a): a differential that fails on a game that matters, or the interpreter gaining a per-scene display-off frame count for another reason (`ldh measure`'s figure is the ROM's; an interpreter that could read it from the build would make (a) a small change). The two examples' ROM comparisons stay bounded to the pre-scene-start ticks (shmup 950 ticks of the Title, rpg the first 40), as before.

## Newly reachable, and what holds each

| Path | Held by |
|---|---|
| Player's writes for the song equal the ROM's: three-scene statements game (210 ticks), shmup Title (950), rpg overworld (first 40) | `crates/ldh/tests/it/music_events.rs`: `check` now also drives a `Player`; the statements smoke is warm, the shmup and rpg ones `prerelease_` (the three-scene longer run too) |
| Merged order: effects, then the song | ldh-player `music::the_effects_writes_come_first_…` and `…follow_the_effects_and_its_pcm_is_the_apu_fed_by_hand` |
| `observe` of an effect's pan reaches the driver's NR51 read-back | ldh-player `music::an_effects_pan_reaches_the_drivers_shadow_of_nr51` (fails with the `observe` loop removed) |
| NR51 0xF3 with no std.sound, 0xFF with it | ldh-interp `a_program_says_whether_it_uses_std_sound`; ldh-player `music::a_program_without_std_sound_…` (checks the two starts differ for the rpg's song); the rpg ROM comparison (fails with the F3 observe removed) |
| PCM equals `ldh_apu` fed those writes by hand | ldh-player (frozen blobs, effects and statements), ldh-web `music::a_games_song_is_audible_and_its_pcm_is_the_apu_fed_by_hand` (the shmup, songs converted in the browser's code) |
| A fault stops the song, says so, no panic | ldh-player `music::a_fault_stops_the_song_…`, `a_fault_silences_…`, `a_song_a_player_cannot_read_…` |
| Native `Live::open` carries the music | ldh `play_live::a_game_with_a_song_played_live_carries_its_music_in_the_pcm` (needs gbcli, passes without) |
| The built wasm renders the music, equal to native | `prerelease_wasm_music_is_audible_and_equals_native` (Node, the shmup, 150 ticks, byte for byte) |
| The page's music-note line, `AudioWorklet` playing the music | **Nothing.** No browser was reachable. |

Red/green notes: the has-sound accessor, the player and web tests were written first and failed to compile or failed; the `music_events` player checks and the Node test were green on their first run (the Player path is the one the rpg's NR51 and the player's tests had already pinned). The first was mutation-checked: removing the F3 `observe` fails the rpg comparison and the ldh-player no-sound test; removing the `observe` loop fails `an_effects_pan_reaches_…`.

## Open

- The tone-held-pulse-2 mask (leaf note, finding 3) is tested on the interpreter only; the player passes `voice_mask()` through unchanged.
- The ROM ticks the driver on a lag-free frame only once, as the player does; a ROM lag frame (a VBlank with no new tick) has no counterpart in a tick loop (music-port ▸ What the port does not do).
- The always-on audio cost in wasm is still unmeasured (web-audio ▸ Open); the driver adds a few hundred integer operations a tick.
- A song that asks for the timer is refused upstream (`ldh-assets`), in the browser as in `ldh build`.
