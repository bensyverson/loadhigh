# Decision: the pro synth app bakes on the device (option A) (2026-11-22)

Leaf `6QsZ5d`. **Ruled by Ben, 2026-11-22: option A, full: bake on the device, cache in SRAM, shift.** ("ok let's do it", answering the draft that proposed A; and "I just want us to get to a real POC on device as quickly as possible".) The findings below are what it rests on; Ben's other rulings of 2026-11-22 are quoted where they bear on it.

## The options

- **A, full:** the user edits a patch; the device renders the chord, stores it in the SRAM arena, and plays it through the wave voice, shifted for pitch.
- **B, ROM library:** sounds baked on the PC, shifted on the device, no on-device render.
- **C, per-note wavetable, no streaming.**
- **D, stop.**

## What it rests on

Each figure is from the finding named.

- **Streaming holds on a DMG, with a known artifact.** The reload gates the wave voice at 256 Hz (-25.4 dB on a steady tone, -26.0 dB on the looped pad); on Ben's DMG it is real, the pad plays through it, a pure tone shows it as a timbre change ([S17b](2026-11-21-spike-s17b-dmg.md)). Ben accepted it and the rate stays 8 kHz; 4 kHz did not quieten it ([S17c](2026-11-22-spike-s17c-4khz-gate.md)). The route that would remove the gate needs a cycle-exact write per wave byte: a write lands at one narrow phase on the DMG ([S17d](2026-11-22-spike-s17d-write-window.md), [S17e](2026-11-22-spike-s17e-feasibility.md)), so the app keeps the gated stream.
- **The render is the PC model, bit for bit.** The device's FM render matches `scripts/fm_instruments.py` ([S18](2026-11-21-spike-s18-fm-block.md)); compiled LoadHigh costs 3.5 to 4 times the hand-written routine, so the inner loop is `asm` with a `model` ([S19](2026-11-21-spike-s19-compiled-loop.md)).
- **SRAM holds baked samples and survives.** Streaming from SRAM costs 1,012 T a 32-sample block against the ROM copy's 712 T (6.18% of the CPU at 8,192 Hz); a bake keeps its bytes across power cycles, and a write cut short is detected and discarded on the next boot ([S20](2026-11-21-spike-s20-sram-arena.md)).
- **The bake is fast enough.** A three-note chord bakes in 8.7 s with a preset's peak and 10.2 s with an edited patch's measured peak (4.9 minutes before S22), with the bake modal; 1 to 3 notes and one or two FM voices are in ([S22](2026-11-22-spike-s22-bake-speed.md)). Ben could not tell the cheaper settings (Ctrl 16, stride 16) from the model.
- **The device can build the records from a patch.** Tonic C1 to C8 plus 1 to 3 signed semitone offsets, detune within 12 cents, byte for byte against the PC model ([S23](2026-11-22-spike-s23-record-builder.md)); C1 sounds a little off from the loop snap and Ben kept it.
- **The vertical slice works** (bake in slices, store, play shifted, one dot on screen) ([S21](2026-11-22-spike-s21-vertical-slice.md)). Its DMG check was cancelled by Ben (2026-11-22): the real one comes with on-device synthesis.

Ben's rulings: "We definitely need 1-3 voices"; "the user should be in control of ADSR"; "5 minutes is pretty excruciating" and "a true synth, not a ROM library".

## What it rules out

B is not built (a ROM library is not a synth); C, no streaming, is not pursued; D, stop, is moot. The spikes also ruled out: a sample rate other than 8 kHz, a GBC-only app, a periodic-tile render, and removing the reload gate. The estimate-based peak for an edited patch can miss a crest after the first 1,024 samples; the preset peak is exact.

## What comes next: the quickest real proof of concept on the device

The pieces exist as separate spikes in `spikes/s22/`. The shortest path to one thing a person can use on a DMG:

1. **Edit a patch on the device** and build its records (S23's builder, `RunMode` 7, wired to a screen).
2. **The bake modal** with a cancel key (`hT9svJ`).
3. **The audition** (`CuW74P`): a timbre preview, a placeholder tone to shape the ADSR, the full bake on commit.
4. **Play the baked chord** on the keys, through the stream.
5. **A real DMG check** of all of it, which replaces S21's.

The code-review of the block kernel, `ScaleFill` and the builder is filed when this turns from spikes into the real synthesizer (Ben, 2026-11-22: no review of proof-of-concept code).
