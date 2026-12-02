# Sound for the interpreter's players

*2026-12-01. Decision (leaf `Vk9hUF`, made by the main thread while Ben was away, per CLAUDE.md ▸ A session; he can overrule any option below) and plan. Imported into `job` under `JNuC4c` on 2026-12-01; the tracker holds the current version of each leaf.*

## What the interpreter gives a player

- **Sound effects (`std.sound`)** run as LoadHigh on the interpreter, and each tick's `sound::publish` (crates/ldh-interp/src/sound.rs, via `ldh_target::sound::SoundStep::publish`) returns the exact APU register writes the ROM's sound step would make, as `(address, value)` pairs; they land in the trace record's `sound` field. So effects are already a register-write stream, identical in kind to what the ROM does.
- **Music (songs, hUGEDriver)** is different: on the ROM the song is played by hUGEDriver, Z80 code run each frame. The interpreter records only which song is playing and its state (crates/ldh-interp/src/music.rs: `MusicRecord`), and writes no registers for it.

So a player needs (1) an APU that turns register writes into samples, and (2) for music, something that turns a song and its state into register writes each frame.

## Decision: an APU model fed by register writes, then a port of the song driver feeding the same APU

Options seen:

1. **A pure-Rust APU model in a new core crate (`ldh-apu`), fed register writes** (chosen). Effects need nothing else. Four channels, frame sequencer and mixer; wasm-clean; the web and native players share it. Held to SameBoy (the oracle) by gbcli's decoded register log and WAV export (`gbcli-audio`).
2. **SameBoy's APU compiled to wasm** (passed over for now). Accurate by construction, but it drags the emulator's C into the player that is meant to run without one, and ties the player to gbcli's wasm build.
3. **Silence, stated on the page** (the state today). Honest, but Stuffie Shuffle and any game with music are not really playable.

For music, **port the song driver's per-frame logic to Rust (`ldh-music`), driving the same APU**, held to the ROM driver by comparing register-write logs frame by frame (gbcli's decoded log is the oracle). Passed over: running hUGEDriver's Z80 in a CPU core in the browser (an emulator again). This is the riskiest piece, so it starts with a spike that measures the driver's size and finds out how the ROM's songs are packed.

**Where the decision could flip:** if the APU model cannot get close enough to SameBoy (judged by the register-log differential plus a spectral comparison of rendered WAVs), take option 2 for the APU only. Native audio output (a window crate gives none) needs a dependency choice, so it waits behind its own decision leaf.

```yaml
tasks:
  - title: 'An APU model: register writes in, samples out (ldh-apu)'
    ref: apu
    desc: |
      Why: the interpreter's sound effects already publish the exact APU register writes the ROM would make each tick (crates/ldh-interp/src/sound.rs; `publish` returns `(address, value)` pairs, in the trace record's `sound`). A player has no way to hear them. Plan and reasons: project/2026-12-01-player-audio.md.

      What: a new core crate `ldh-apu`, no I/O, no clock, builds for wasm32: the DMG's four channels (two pulse with sweep and envelope, wave with its RAM, noise), the frame sequencer, length counters, the mixer and NR50/51/52 panning and master, driven by register writes tagged with the frame they land in and producing 16-bit PCM at a fixed rate (say 48 kHz, a parameter) per frame.

      Already decided: a pure model, not SameBoy-in-wasm. The oracle is SameBoy through gbcli: gbcli exports a decoded register log and WAV (`../gbcli/crates/audio`, `gbcli help audio`); hold the model to it by feeding it the same register log and comparing rendered audio (exact where the hardware is exactly defined, such as channel timing and envelopes, and by a stated tolerance on the mixer's filtering).

      Seams: ldh-target's sound step (what writes exist), `ldh-player`'s `Live` (a later leaf wires audio out), gbcli's audio crate (oracle only; do not depend on its emulator-side code in this crate).

      Out of scope: music (its own leaves), audio output devices and the browser's audio API, CGB-only behavior.

      Risks: DMG APU quirks (zombie mode envelope writes, length clock with trigger, sweep overflow) are where models diverge; list the ones you implement and the ones you leave out.
    criteria:
      - 'A test feeds recorded register logs of std.sound effects (made through gbcli on the ROM) to the model and its rendered audio equals SameBoy''s WAV from the same session within a stated tolerance, shown by the differential test and the tolerance recorded in the leaf note'
      - 'ldh-apu builds for wasm32-unknown-unknown, shown by the build command, and the core-crates test holds it to no I/O'
      - 'The quirks implemented and the ones left out are listed in a dated doc under project/'
  - title: 'Play sound effects in the browser player'
    ref: web-audio
    blockedBy: [apu]
    desc: |
      Why: with the APU model, the browser player can stop being silent for `std.sound` effects. The page currently says sound is not played.

      What: `ldh-web` exports each tick's register writes into `ldh-apu` and hands the page the rendered PCM for the frame; the page plays it through a Web Audio `AudioWorklet` (or a ScriptProcessor fallback if a worklet cannot load from a plain static page) with a small ring buffer, a user-gesture start (browsers block autoplay), and a mute key. Keep the audio on the same fixed-timestep as the ticks so it cannot drift.

      Already decided: no new dependency in the wasm crate; the page stays framework-free; the page text about sound is updated to say what plays and what does not (music, until its leaf lands).

      Seams: crates/ldh-web (exports.rs, game.rs), web/app.js and web/ldh.js, ldh-player's Live (a hook for the ticks' register writes, if it has none: extend it, native and wasm share it).

      Out of scope: music; native audio.

      Risks: under-runs when a tick is late (the pacer drops frames; audio should not stutter, so decide whether late ticks still render their audio); autoplay policy needs a visible start control.
    criteria:
      - 'A Rust test shows the frame''s PCM from ldh-web equals ldh-apu fed the same register writes for a std.sound program, shown by the test'
      - 'A person hears a std.sound effect play in the browser page on a key press, shown in a live run and noted on the leaf'
  - title: 'Decide native audio output for ldh play'
    ref: native-audio-decision
    labels: [decision]
    blockedBy: [apu]
    desc: |
      Why: minifb opens a window but gives no sound, so `ldh play` stays silent unless a second crate plays PCM. A dependency is Ben's call (CLAUDE.md ▸ Dependencies).

      Question: which crate plays PCM natively? Options seen: `cpal` (the standard cross-platform audio output, pure Rust bindings to CoreAudio/ALSA/WASAPI, a modest dependency tree; needs a system ALSA library on Linux); `rodio` (higher level, builds on cpal, more convenience, more tree); `sdl2` (system library; also a window, but we chose minifb); or no native audio (the web player is the audio target; native stays silent). What would decide it: transitive dependency count (`cargo tree`), the Linux system-library requirement, and whether anyone plays natively rather than in the browser.

      Recommendation to open with: no native audio until someone asks for it twice (the backlog's own rule for a native renderer), because the web player will carry sound first; if it is wanted, `cpal`.

      What waits on it: a native audio leaf, if any.
    criteria:
      - 'The choice, its reason and the rejected options are recorded, and a leaf exists for the chosen path or the doc says native stays silent'
  - title: 'Spike: how big is the song driver, and can it be ported?'
    ref: music-spike
    labels: [spike]
    desc: |
      Why: music (songs played by hUGEDriver) is what makes Stuffie Shuffle and most games with sound feel complete, and it is the riskiest part of audio: on the ROM it is Z80 code run each frame, the interpreter writes no registers for it, and a browser player has no CPU. The plan (project/2026-12-01-player-audio.md) is a Rust port of the driver's per-frame logic that feeds `ldh-apu`. This spike buys the information to size it before anyone builds it.

      Question: how big is the driver's per-frame logic, how are songs packed for it (gbcli converts songs: `../gbcli/crates/music`, `crates/ldh-assets/src/songs.rs`), and what does `MusicRecord` (crates/ldh-interp/src/music.rs) tell a player (song, state: what does it omit, such as speed changes and jumps)? What would each answer change: a small driver (a few hundred lines of logic) means port it; a large one, or a song format that needs the tracker's own tools at run time, means the plan should look at SameBoy's APU or running the driver, and the plan is edited.

      Effort: a few hours. Where the finding goes: a dated doc under project/ naming the commands and files read, and a note on this leaf; the port itself is a separate leaf written from the answer.
    criteria:
      - 'The driver''s size, the song packing and what MusicRecord omits are recorded in a dated doc with the files and commands behind each figure'
      - 'A port leaf (or a plan revision, if the answer is that a port is not worth it) is filed from the finding'
```
