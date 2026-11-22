# Plan: the pro synth app, spikes first

2026-11-21. Ben, after hearing the FM prototype ([scripts/fm_instruments.py](../scripts/fm_instruments.py), WAVs in `local/fm/`, leaf `RHSMqp`): "WOW, these are all so different from GB sounds." He wants a separate "pro" app, drawing on the [music app](2026-11-10-music-app-interface.md) but not part of it, where people build an instrument (FM operators, ADSR, voices, chords), **bake** it to a sample on the Game Boy, and play it at other pitches. This plan is only the spikes: it buys the numbers a design needs, and ends in a go/no-go and the architecture, not in an app.

## The idea in one paragraph

The wave voice plays 32 four-bit samples in a loop, and its frequency register sets how fast, so a stored sample can be pitch-shifted for free. Reloading wave RAM every 32 samples makes it play a long sample. A bake renders an FM instrument (two or more sine operators, each with an ADSR envelope) into 4-bit samples at 8 kHz or 4 kHz, in slices over many frames behind a progress bar, and caches it in cart SRAM. Playing a note is then a pitch change. Chords are baked whole, one per quality, and shifted to the key. Real-time polyphony is out (software mixing costs about 27% of the CPU a voice at 8 kHz [I]); the other three voices keep playing normally.

## What is known and what is a guess

Everything about the Game Boy side below is an estimate [I] until a spike measures it. The PC side is measured: `scripts/fm_instruments.py` (37 tests) renders presets in integer math, so a ROM could reproduce them bit for bit.

- **Measured on the PC (2026-11-21, `python3 -B -I scripts/fm_instruments.py`):** a 4-bit pad's 1.5 s release is audible for about 0.92 s under plain rounding; "round" is the quantizer Ben finds most natural, "dither" is too noisy, "dither_low" is within 1 dB of round (pad C4 SNR 17.4 against 18.3); a chord mixed by dividing by three loses 3.4 dB against one normalized to full range.
- **Guessed:** 154 M-cycles a sample for one FM voice with ADSR, 284 for the two-voice pad (the `COST` table in the script, a model); a 16-byte wave reload at about 100 M-cycles, 2.4% of the CPU at 8 kHz; pitch resolution about 6.6 cents a step (the wave voice plays 2,097,152 / (2048 - x) samples a second); SRAM as fast to read as ROM.
- **Unknown and fatal if bad:** whether a long sample can be streamed through wave RAM without a click or buzz at each reload. Spike S16 found that writes to wave RAM while the voice sounds corrupt it on SameBoy's DMG-B ([2026-11-14-spike-s16-wave-heal.md](2026-11-14-spike-s16-wave-heal.md)), and S16 was never checked on hardware.
  > **Measured 2026-11-21 (S17, [2026-11-21-spike-s17-wavestream.md](2026-11-21-spike-s17-wavestream.md)):** it streams, but not cleanly. The timer reload costs 469.8 T (117.4 M-cycles) and 2.87% of the CPU at 8,192 Hz, 3.82% at +5 semitones, and leaves a **-26.0 dB** amplitude modulation at 256 Hz on the looped pad (-25.4 dB on a steady tone). The NR52 poll is 100% CPU and worse; a blind active-write loop landed no write in 8,192 tries on SameBoy. Pitch is NR33/NR34's (1,024.0 / 1,365.2 / 771.0 Hz at 0 / +5 / -5). S17b decides whether -26 dB is audible on the DMG; the bake rate should be 8,192 Hz, not 8,000.

## Order and why

1. **The critical path is S17: can the wave voice stream a sample cleanly?** It is the one question whose "no" ends the sample route (a per-note wavetable synth would remain, which still sounds unlike a stock Game Boy). Run it first, in the emulator, then on Ben's DMG: an emulator is not a DMG, and click behavior is exactly what emulators get wrong.
2. **S18, the FM block in assembly, is independent of S17** and settles bake time and whether the PC and ROM agree bit for bit. If the render is too slow on the device, a ROM library of PC-baked sounds, pitched, survives.
3. **The compiled-LoadHigh measurement (S19) comes after S18**, since it needs the hand-written figure to compare with. The SRAM spike (S20) needs S17's reload loop.
4. **S21 is the vertical slice**: bake in slices with the simplest UI that shows progress, cache, play shifted, with a pulse voice running. It is where the CPU budget claims meet a real frame.
5. **A decision leaf closes the plan**, then a leaf to detail the next stage (the `std.synthesis` and wave-stream design, and the app's own plan) once the data is in.

## Decided

> **Correction (2026-11-21, S20, [spike-s20-sram-arena.md](2026-11-21-spike-s20-sram-arena.md) ▸ The directory, the capacity, and the save bank):** the "about 30 KB of a 32 KB cartridge" below is the **no-save** figure. Any declared save bank costs 8,192 B, so the sample arena is **24,064 B** with a save game and 32,256 B without one, and at 8,912-B pads **three chords and a save game are mutually exclusive**: two pads plus this spike's four shorts (5,818 B) leave 422 B, three pads are 2,672 B over with a save bank. Every "30 KB" below should be read with that correction.

- **A separate app**, working title `examples/synth` (Ben, 2026-11-21); the music app is unchanged.
- **The UI costs almost nothing** (Ben): the playback animation is one dot moving along a single row at the top of the screen across the pattern; no other animation. The spikes keep to that, so a spike's frame budget is not spent on a UI.
- **This stays on the main thread** (Ben, 2026-11-21: "let's keep this on the main thread"); no subagents.
- **Ben has a DMG** and will run ROMs on it; how he loads them and whether he can record its headphone output are asked in leaf S17b.
- **Where it lives:** spike code in `spikes/sNN/` (deleted when the spike ends, its finding in `project/`, per [spikes/README.md](../spikes/README.md)), findings in dated docs, on the current branch. The tracker's log is one append-only file per replica, each event numbered in sequence; a second branch that adds job events appends to the same file and collides at merge. If a branch is wanted later, give it its own worktree and its own replica (`job init` there writes a new log file) rather than sharing this one; not tried.
- **Real-time software mixing of samples is out** for this plan (the cost, not storage, is the limit); polyphony is by baking.
- **Sample quality and the SRAM budget (Ben, 2026-11-21).** Design around a 32 KB cartridge (128 KB versions cost more). 8 kHz sounds clearly better than 4 kHz for a pad (listened, `local/fm/pad-C3-loop-8k.wav` against `-4k`), so 4 kHz is out; samples are 8 kHz 4-bit, 4 KB a second. The working design is a few slots of different sizes: pad-class slots (looped, with their envelopes shortened) plus several short sounds (bass 2.8 KB, lead 2.3, bell 0.8, pluck 0.65), so a pattern can pick among them. Each baked chord quality is a pad-class slot. Budget [I]: the music app's song is 1,211 bytes and its four slots 4,844 plus headers ([05-kernel-sequencer.md](design/05-kernel-sequencer.md) ▸ Saving); take about 1.5 KB for a synth song (it also names sample slots), about 1 KB for instrument parameters and the arena directory. Four song slots leave about 25 KB of samples, two leave about 28 KB. Looped pad store at 8 kHz (`looped_note`, C3, guessed cost table): 16.1 KB as the preset stands; 10.1 KB with attack and decay of 3,000 samples and release 6,000; 8.9 KB at 2,400 and 4,800; 8.0 KB with a 4,096-sample slice (pitch grid 2 Hz, to be listened to). So 25 KB holds two pad-class slots of about 9 KB plus all four short sounds (about 24.4 KB), or one 16 KB pad and the shorts.
- **One song, so about 30 KB of samples (Ben, 2026-11-21; supersedes the four-slot figures just above).** The app stores a single song (about 1.5 KB with its header, dense; sparse storage would save only about 1 KB and is not worth a pool), about 1 KB goes to instrument parameters and the arena directory, and about 30 KB of a 32 KB cartridge is left for samples. Ben wants three pad-class slots, each a baked chord quality (major, minor, a seventh or suspended), shifted to the key by the frequency register (all six shifts of the chord, -12 to +12, listened to and fine). Three pads of about 8 KB plus three or four short sounds fit only with the shortest envelopes. Measured on the PC (2026-11-21, `python3 -B -I scripts/fm_instruments.py`, `looped_chord`, chords at C4, guessed cost table): the worst interval error is 2.4 cents with an 8,192-sample slice and 3.8 with 4,096 (root 0.6), so the drift feared at C3 does not arise at C4. A chord stores 16.1 KB with the pad's envelopes as they are, 10.1 KB at half their length, 8.9 KB at 0.4, 7.7 KB at 0.3; a 4,096 slice takes about 2 KB off each. Three chords plus the four short sounds (6,550 B) against 30,720 B: 36.8 KB at 0.5, 33.2 KB at 0.4 (2.5 KB over), 30.7 KB at 0.5 with a 4,096 slice (just over), **27.1 KB at 0.4 with a 4,096 slice (3.6 KB spare)**, 29.6 KB at 0.3 with an 8,192 slice. Bake: 15 to 20 M-cycles a chord at 0.4 (a seventh is four notes), about 15 to 20 s of CPU each, 45 s or more for three [I]. Chord WAVs are `local/fm/chord-{major,minor,sus4,seventh}-x{1.0,0.5,0.4}.wav`; Ben has not yet listened to the shortened ones.
- **Heard and ruled by Ben (2026-11-21), after the figures above.** The chords at envelopes x0.4 (8,192 slice, `local/fm/chord-*-x0.4.wav`) sound good; the 4,096-slice and x0.3 versions are not rendered or heard yet. All six pitch shifts of the chord hold up. The synth adds to the traditional sounds rather than replacing them: every sample plays on the wave voice, so the two pulse voices and the noise voice stay as they are, and a baked pad or short sample takes the place of the wave voice's own 32-sample wavetable while it sounds. A pad and a sampled bass or lead therefore compete for the one voice and cannot layer, which makes the short sampled sounds worth less than the budget counted; keep the wave voice's plain wavetable bass available. The user, not the program, spends the sample budget (a directory of variable-size slots filled until full; leaf `c4jS19`). A chord's length is a number of whole loop slices (a click-free jump to the tail only at a slice boundary), which is for S21 to test (leaf `130bMT`). Still open: which slice (4,096 or 8,192) and envelope stretch, to be settled by ear after rendering the alternatives.

## Not decided

- Whether the app is a tracker, a keyboard, or a pattern grid (S21 uses a pattern row to show progress; the app's form comes after the data).
- The `std.synthesis` and wave-stream kernel's API, and whether the bake's inner loop is `asm` with a `model` or compiled LoadHigh (S18 and S19 decide).
- The sample rate (8 kHz or 4 kHz), the loop length, how many roots a register needs, and the SRAM layout.

## The tasks

Imported 2026-11-21 as root `CmKg4M` (leaf `RHSMqp`, the PC prototype, moved under it and closed); after import the tracker is the plan (`job edit`, not this block).

```yaml
tasks:
  - title: "Pro synth app: spikes to learn what the Game Boy can render and play"
    desc: |
      Goal: a separate "pro" app where people build FM instruments (operators, ADSR, voices, chords), bake them to samples on the Game Boy, and play them at other pitches through the wave voice. This root is only the spikes that buy the real numbers (cycles, render times, whether streaming is clean) and a go/no-go decision. Plan and reasoning: project/2026-11-21-synth-spike-plan.md. The PC prototype is scripts/fm_instruments.py.

      Ben's rules: keep the UI nearly free (a single dot traveling along a top row across the pattern), stay on the main thread, and run the final check on his DMG.
    children:
      - title: "PC prototype, part 2: looped sustain, 4 kHz, and a hardware-style pitch-shift demo"
        ref: loop
        desc: |
          Why: decides how short a bake can be and whether a held pad can sustain any length, before anything is built for the device. Cheap, so it goes first or beside S17.

          What: in scripts/fm_instruments.py, render a looped note: attack and decay, then an 8,192-sample sustain slice that repeats exactly, then the release. Pick the root pitch so every oscillator's 16-bit phase increment is a multiple of 8, which makes the slice periodic over 8,192 samples; the real pitch is then corrected later by the wave voice's frequency register (about 1 Hz grid of roots, 6.6 cent steps in the register). Also render at 4 kHz, and add a renderer that plays the stored 4-bit samples at a shifted rate with a zero-order hold (what the wave voice does, no interpolation) so the WAV shows the stair-step an ordinary player hides, for shifts of -12, -6, -3, +3, +6 and +12 semitones. Files go to local/fm/ (gitignored).

          Already decided: round is the default quantizer; chords are normalized (Ben listened, 2026-11-21). Integer math only, so the ROM can match bit for bit. Stdlib only (no numpy).

          Seams: scripts/fm_instruments.py and its test file only. No ROM, no LoadHigh.

          Out of scope: playback on hardware (S17), the SRAM layout (S20).

          Open: how far a shift can go before it sounds wrong, and whether 4 kHz is acceptable for a pad. Both are Ben's ears; record his verdict in a note.

          Risk: an exact loop needs the detuned voices' increments to stay commensurate; if shimmer demands a beat slower than 1 Hz the slice must be longer than 8,192 samples and the saving shrinks.
        criteria:
          - "A test proves the looped pad's sustain slice is sample-identical one period apart, for pad C3 and C4 (the loop is seamless by construction, not by listening)"
          - "A report line gives the looped pad's stored bytes and estimated bake cycles at 8 kHz and at 4 kHz against the unlooped render"
          - "Shift demo WAVs for -12, -6, -3, +3, +6, +12 semitones exist in local/fm/ and Ben has listened and noted how far a shift holds up and whether 4 kHz is acceptable"
      - title: "S17: stream a long 4-bit sample through the wave voice, in gbcli, and measure"
        ref: stream
        desc: |
          Why: this is the plan's critical path. If a long sample cannot be played through wave RAM without a reload click or buzz, the whole sample route is dead and only a per-note wavetable synth is left. Everything else here assumes it works.

          Question: can the wave voice play a long 4-bit sample from ROM by reloading its 16 bytes of wave RAM every 32 samples, at what CPU cost, and does the frequency register alone set the pitch? What each answer changes: clean and cheap means the plan proceeds; clean but costly shrinks what the rest of the frame can do; audible buzz on SameBoy but doubtful on hardware sends the question to S17b; buzz everywhere means falling back to wavetable-only and ending this plan.

          What: a small RGBDS ROM in spikes/s17/ that streams a packed sample (two 4-bit samples a byte; add a --pack option to scripts/fm_instruments.py to write it) and plays it at a rate set only through NR33 and NR34. Try the reload methods and measure each; the choice among them is the spike's: (a) a timer interrupt that turns the DAC off, rewrites the 16 bytes and retriggers; (b) polling NR52's channel-on bit for the end of the frame; (c) writing the next bytes while the voice plays, at the byte being read (the DMG quirk; S16 found writes while the voice sounds corrupt the table, so expect it to fail, and measure how). Sample from the PC prototype: pad C4, round-quantized.

          Tools: gbcli build; `gbcli run --wav PATH --channels each` (16-bit stereo, 32,768 Hz) for audio; `--audio-log` and `--audio-summary` for the wave RAM writes and their writers; `gbcli measure FROM..TO` for the reload's cycles. Apply scripts/wav_highpass.py to the WAV to model the hardware's output filter, since gbcli renders with it off. Write scripts/wav_probe.py (stdlib only, with tests): a Goertzel measure of the energy at the frame rate and its first harmonics relative to the signal, which is the reload buzz.

          Already decided: evidence rules apply (project/agents/evidence.md): calibrate the buzz measure on a ROM that plays one static table (a pure tone, no reloads) before trusting it, and report each figure with the command that made it.

          Seams: spikes/s17/ (deleted when the spike ends, per spikes/README.md), scripts/ (wav_probe.py, the --pack option), a finding in project/2026-11-NN-spike-s17-wavestream.md. gbcli is a sibling repo; do not change it.

          Out of scope: playing it on the DMG (S17b), SRAM sources (S20), the FM render (S18).

          Open: which method is best is the spike's to say; whether a 250 Hz buzz (8 kHz) is audible through the app's other voices is Ben's ear.

          Risk: SameBoy's DMG-B model is not hardware; interrupt jitter against a 131-cycle sample period could make a method work only by luck; gbcli's WAV rate does not match 8 kHz, so compare spectra, not samples.
        criteria:
          - "A table, one row per reload method tried, gives measured cycles per reload and CPU percent at 8 kHz and at +5 semitones, each with its gbcli command"
          - "wav_probe.py has tests and is calibrated: on a static-table ROM it reports the buzz floor, and the streamed pad's buzz is reported against that floor in dB for each method"
          - "Pitch shifts of -5 and +5 semitones are made by NR33 and NR34 alone, and the measured playback rates are in the finding"
          - "The finding doc names a verdict (clean and cheap, clean and costly, buzz, or unplayable), says which method wins, and states what it changes in the plan"
      - title: "S17b: run the S17 ROM on Ben's DMG and record it"
        ref: hw
        blockedBy: [stream]
        desc: |
          Why: wave RAM quirks and the click at each reload are what emulators get wrong, and S16 was never checked on hardware. This is the check that decides whether S17's emulator verdict is real. It is Ben-in-the-loop work.

          What: Ben loads the S17 ROM on his DMG and plays it. Where he can, record the headphone output into the Mac (line-in or an audio interface) as a WAV, and run it through scripts/wav_probe.py beside the emulator's number. If he cannot record, the verdict is listening only and the note says so plainly.

          Open (Ben's): how he loads ROMs (which flash cart or writer), whether he has a line-in or audio interface, and whether he hears a buzz at the reload rate against the pad.

          Risk: a recording through a consumer jack adds its own noise; calibrate with the static-table ROM recorded the same way so the floor is known.
        criteria:
          - "The S17 ROM plays on Ben's DMG and he reports whether the reload buzz is audible, in a note"
          - "If a recording was made, its wav_probe buzz figure for each method sits beside SameBoy's in the finding, with a static-table recording as the floor; if not, the finding says it is listening only"
          - "The finding states whether the emulator's verdict held on hardware"
      - title: "S18: one FM voice with ADSR in RGBDS, measured and compared bit for bit with the PC"
        ref: fm
        desc: |
          Why: the render's cost sets how long a bake takes and whether on-device baking is practical at all, and the PC model must be shown to match a ROM bit for bit. The plan's estimates are 154 M-cycles a sample for one voice and 284 for the pad; the guess is the COST table in scripts/fm_instruments.py.

          What: in spikes/s18/, a ROM routine that renders one 2-operator FM voice with ADSR envelopes into a WRAM buffer: 16-bit phase accumulators, the script's 256-entry signed sine table, a quarter-square multiply table, envelopes stepped every N samples, then the 4-bit round quantizer. Run it in gbcli, read the buffer back, and compare to fm_instruments.render and quantize. Measure the cycles a sample with `gbcli measure`, for one and two voices, and envelope intervals of 8 and 16 samples.

          Already decided: integer math identical to scripts/fm_instruments.py (the PC model is the specification; if the ROM cannot match it, say what differs rather than changing the model).

          Seams: spikes/s18/, scripts/fm_instruments.py (replace the guessed COST constants with the measured ones, citing the command), a finding in project/2026-11-NN-spike-s18-fm-block.md.

          Out of scope: playing the buffer (S17, S21), SRAM, compiled LoadHigh (S19).

          Open: whether the squared amplitude envelope is worth its multiply, or a linear envelope sounds as good; the spike's call, with Ben's ear on a rendered pair if it changes the sound.

          Risk: a 16-bit phase add and two 8x8 multiplies a sample may cost more than the model, since the SM83 has no multiply and 16-bit adds go through memory.
        criteria:
          - "The ROM's buffer is byte-identical to fm_instruments.render plus quantize for the pad voice at C3 and C4 and for the lead at C4, read back with gbcli"
          - "A table gives measured M-cycles a sample for 1 voice and 2 voices, envelope intervals 8 and 16, with each gbcli measure command"
          - "The COST constants in scripts/fm_instruments.py are replaced by measured values, each cited, and the tests pass"
          - "The finding gives the measured time to bake a 4 s two-voice pad at 8 kHz and at 4 kHz, and says whether on-device baking is practical"
      - title: "S19: the same render loop in compiled LoadHigh, and what the language cannot yet say"
        ref: compiled
        blockedBy: [fm]
        desc: |
          Why: the design wants kernels in LoadHigh itself, with asm only for hot loops where measured (05-runtime-kernels.md). My guess that compiled code runs the loop 2 to 3 times slower than hand assembly is unmeasured; if it is true, the bake's inner loop is an `asm` hatch with a `model`. A loop LoadHigh cannot express is also a finding: a list of language gaps.

          What: write the S18 loop as a LoadHigh proc and task (a bake that yields every N samples), build it with `ldh build`, measure with `ldh measure` or gbcli, and compare to S18's cycles. Note what the language lacks for it (a 256-entry table, 16-bit phase arithmetic, a quarter-square multiply, a byte buffer in WRAM) and anything the interpreter cannot run in test time (a bake is about 30,000 samples).

          Already decided: do not extend the language in this leaf; gaps go to project/backlog.md with an un-park trigger.

          Seams: spikes/s19/ and a finding doc; reads crates/ldh-* but changes none.

          Out of scope: the `std.synthesis` kernel's API (the decision leaf and the detail leaf).

          Risk: edition 1's rules may refuse the loop outright (loop bounds, no pointers), in which case the finding is the refusals.
        criteria:
          - "Cycles a sample for the compiled loop are measured and given as a ratio to S18's hand-written figure, with the commands"
          - "The language gaps and refusals the loop met are listed in the finding, and each is filed in project/backlog.md or marked not a gap"
          - "The finding says whether the bake's inner loop should be asm with a model or compiled LoadHigh"
      - title: "S20: the SRAM sample arena, streamed and survived"
        ref: sram
        blockedBy: [stream]
        desc: |
          Why: baked samples live in cart SRAM, which is battery-backed (a bake survives power-off) but is a mapped bank with an enable register. The plan assumes streaming from it costs about what ROM does. It shares the chip with save games, and a power loss mid-write must not break a cache.

          What: in spikes/s20/, extend S17's reload loop to read from an SRAM bank, and measure its cost against ROM. Write a baked sample into SRAM with a header (a hash of the patch, a length, a checksum), read it back after a gbcli power-cycle, and show an interrupted write is detected and discarded.

          Tools: gbcli power-cycle, `gbcli sav`, the MBC5 layout (design 06 ▸ Two cartridge layouts). The no-mapper 32 KB layout has no SRAM, so this app is MBC5-only; say so.

          Open: the size to reserve for the cache against `save_slots` (a design call for the decision leaf, with this leaf's capacity figures).

          Risk: enabling and disabling RAM around each reload could cost more than the reload itself.
        criteria:
          - "Reload cost from an SRAM bank is measured against ROM's, in cycles, with the gbcli command"
          - "A sample written to SRAM plays identically to its ROM copy after a power-cycle, shown by matching wave RAM writes in the audio log"
          - "A write interrupted by a power-cycle is detected by its checksum and the entry is discarded, shown by a test run"
      - title: "S21: the vertical slice: bake in slices, play shifted, one dot across the top"
        ref: slice
        blockedBy: [stream, fm, sram]
        desc: |
          Why: this is where the CPU claims meet a real frame. Every earlier spike measures one piece; this one runs them together under the app's own rule that the UI is almost free.

          What: in spikes/s21/, a ROM that bakes the pad in slices of a fixed share of each frame while a progress bar fills, stores it in SRAM, then plays it shifted to several notes through the wave voice while a pulse voice plays a simple melody (so voice ownership is real) and a single dot travels along a row at the top of the screen across a 16-step pattern. A second boot finds the cached sample and skips the bake.

          Already decided: the dot-on-one-row UI (Ben, 2026-11-21); the bake runs in slices, never one long block; the pad is the pad preset at 8 kHz or 4 kHz as the PC prototype's listening picked.

          Seams: spikes/s21/ built from S17, S18 and S20's code; a finding in project/2026-11-NN-spike-s21-vertical-slice.md.

          Out of scope: any app form beyond this; the kernel's API.

          Risk: the slice share, the reload interrupt and the UI may fight for the frame; one lagged frame while baking is the failure to look for.
        criteria:
          - "`gbcli run --frame-budget` over the bake and over playback reports lag=0, with the command in the finding"
          - "Bake wall time for the pad is measured, in frames, beside the S18 estimate, and the progress bar finishes at the bake's end"
          - "The baked pad plays at five or more pitches by frequency register alone while a pulse melody runs, and the WAV is saved for Ben to hear"
          - "A second run with a power-cycle in between skips the bake and plays the cached sample, shown by the frame count"
      - title: "Decide: go, ROM library only, wavetable only, or stop"
        ref: decide
        blockedBy: [hw, fm, compiled, slice]
        labels: [decision]
        desc: |
          Question: with the spike data, what does the pro app become? Options: (A) full: bake on the device, cache in SRAM, shift; (B) a ROM library of sounds baked on the PC, shifted on the device, with no on-device render (survives a slow S18 or a failed S19 and needs no SRAM); (C) a per-note wavetable synth, no streaming (survives a failed S17); (D) stop.

          What decides: S17b (does streaming hold on the DMG), S18 and S19 (is the render fast enough, and does it match the PC bit for bit), S21 (does it fit a frame with the UI). Record the decision in a dated doc under project/, state which spikes' numbers it rests on, and point the next leaf at it.
        criteria:
          - "A dated doc under project/ records the option chosen, the measured figures it rests on, each cited to its finding, and what it rules out"
          - "Ben has ruled the option, quoted in the doc"
      - title: "Detail the next stage from the spike data"
        blockedBy: [decide]
        desc: |
          Placeholder, deliberately thin: its content depends on the decision. If the decision is A or B, this designs the `std.synthesis` and wave-stream kernel (a `std.hw.gb.wavestream` of assembly with a Rust model, and `std.synthesis` in LoadHigh with the bake as a task) against the design's kernel rules, and writes the pro app's own plan with its own job root; if C or D, it files what survives to project/backlog.md. Write this leaf's real description when the decision is made (job edit -F), per planning.md.
        criteria:
          - "This leaf's description is rewritten from the decision, and the next plan or backlog entry exists"
```
