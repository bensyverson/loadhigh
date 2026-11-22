# Spike S17: streaming a 4-bit sample through the wave voice (2026-11-21)

> **Reproduce.** The spike's code is `spikes/s17/` (deleted when the spike ends, per [spikes/README.md](../spikes/README.md)); check out a commit before 2026-11-21 to rerun it. The numbers below come from `python3 -B -I spikes/s17/run.py` (after `gbcli build spikes/s17`), whose output is `local/s17/report.txt`; the WAVs are in `local/s17/` and hard links of the listenable ones in `local/fm/s17-*.wav`. gbcli was `../gbcli/target/debug/gbcli`, model `dmg-b`, on 2026-11-21.

> **Correction, 2026-11-21 (S17b), the loop wrap was broken.** `SelectSample`
> stored the packed file's header offsets in `wLoopStart`/`wLoopEnd` — a byte
> count from the payload — while `WRAP_PTR` compared them with the pointer's
> **absolute ROM address**, so no block ever wrapped: a "looped" sample played
> forward through the rest of ROM (the chord file, then code and the vectors)
> until the 16-bit pointer happened to carry the same two bytes. Fixed in
> `spikes/s17/src/main.asm` (the bounds are now the payload's address plus the
> byte count). Nothing here about the **reload** changes: the cycles, the
> pitch, and the 256 Hz wobble are the reload loop's, which the fix does not
> touch, and S17's pad figures were taken inside the first pass, when the pad's
> own samples were playing. What does not stand is the **loop**: the pad never
> played its slice, and the "1 s throb" section below ear-witnessed ROM bytes
> being played as audio, not the pad's beat. With the fix the timer tone has no
> 2 Hz dropout at all (envelope modulation at 2 Hz, -220 dB) and the pad loops
> its 1 s slice; the reload figures there are -26.9 dB (tone) and -25.2 dB
> (pad) in a 3 s window, against -25.4 and -26.0 below.

**Verdict: buzz, low but real.** The timer reload (method a) wins: 469.8 T (117.4 M-cycles) a reload, **2.87% of the CPU at 8,192 Hz** and **3.82% at +5 semitones**, but each reload leaves a **-25.4 dB** amplitude modulation at the reload rate on a steady 1 kHz tone and **-26.0 dB** on the looped C4 major pad. That is a 7% wobble at 256 Hz, audible on a bare pad and maybe masked by the pulse and noise voices. The poll method (b) is dearer and noisier; the active-write method (c) landed no write at all on SameBoy. Pitch does come from NR33/NR34 alone: 1,024.0 Hz at register 1,792, 1,365.2 at +5 semitones, 771.0 at -5. **What it changes in the plan:** the sample route survives as a technique but not as a clean one. The plan's "clean and cheap" premise is not met in the emulator, so [S17b](2026-11-21-synth-spike-plan.md) (Ben's DMG) decides whether -26 dB is masked in a mix; if it is not, the choice is 16 kHz streaming (half the dropout, twice the storage) or wavetable-only, and that is the decision leaf's call.

Evidence markers as in the design set: **[V]** verified against the source or a run named here, **[I]** inference with the reasoning shown.

## What was built

- `spikes/s17/src/main.asm`: one RGBDS ROM with four modes, selected by three ROM bytes (`RunMode`, `RunPitch`, `RunSample`) that `gbcli run --patch` sets; the same bytes can be patched into the ROM file for the DMG: 0 a static 32-sample table (the control), 1 the timer interrupt, 2 the NR52 length poll, 3 the active-write sweep. The third byte chooses the 1 kHz tone or the looped chord.
- `scripts/fm_instruments.py --pack PATH`: writes the looped chord (default major, C4, stretch 0.4, 8,192-sample slice) as a 16-byte header (magic, prefix, slice, total, rate, root in mHz) and two 4-bit levels a byte, high nibble first.
- `spikes/s17/make_data.py`: writes the tone (1,024 Hz at 8,192 Hz, 4,096 samples) and the chord (`--pack`, 8,192 Hz).
- `scripts/wav_probe.py`: the buzz measurement (below), with tests in `scripts/test_wav_probe.py`.

The chord is 17,792 samples (8,912 B) at 8,192 Hz: prefix 4,800, slice 8,192, tail 4,800. The ROM plays the prefix and then jumps from the end of the slice back to its start, so the pad sustains on its baked slice [V, `local/s17/timer-pad-wave.wav`].

## How the buzz is measured, and why the control matters [V]

A streamed sample is a 16-byte block every 32 samples, so a flaw at each reload repeats at the block rate: 256 Hz at 8,192 Hz, 341.3 Hz at +5 semitones, 192.75 Hz at -5. The probe's figure is the **share of the signal's amplitude envelope** on that rate and its first three harmonics, through a Hann-windowed Goertzel, as a level in dB (0 dB = a modulation as large as the signal's mean, -inf = none). The envelope is the rectified signal; a gap, a click or a phase jump at a reload shows in it, while a steady tone of any pitch does not.

The raw spectrum cannot do this job: a static 32-sample table is periodic at the block rate by construction, so **all** of its energy sits on the grid. The control proves it: the static table's raw share is **-0.2 dB** (all of it), while its envelope share is **-299.8 dB** (the measurement's zero). That is why the control is the floor and the raw share is reported only beside it:

| signal (a 1 s window at 8,192 Hz) | envelope buzz at the block rate | raw share on the grid |
|---|---|---|
| static 32-sample table, no reloads (control) | **-299.8 dB** | -0.2 dB |
| static table, boundary step ratio | 1.00 | |
| timer, 1 kHz tone | -25.4 dB | -1.1 dB |
| timer, looped C4 major pad | **-26.0 dB** | -35.4 dB |

The probe's own tests: a 10% amplitude modulation at the frame rate reads -23.0 dB (the exact value is 10·log10(0.005)); a 4-sample gap every 128 output samples reads above -40 dB; a steady 512, 1,024 or 250 Hz tone reads below -60 dB; a clean 900 Hz sine has no boundary step out of line [V, `python3 -B -I -m unittest discover -s scripts -p "test_wav_probe.py"`].

## The three reload methods

All runs: `gbcli build spikes/s17`, then the case's command from `spikes/s17/run.py`. The cycles are `gbcli measure '$0050..MainLoop' --iterations 16`, which spans the timer vector, the dispatch, the ISR and `reti`; one block is 16,384 T at 8,192 Hz, 12,288 T at +5 and 21,760 T at -5.

| method | reload cost | CPU at 8 kHz / +5 / -5 | buzz (tone / pad) | what it does |
|---|---|---|---|---|
| **(a) timer ISR, DAC off** | **469.8 T, 117.4 M** (min 468, max 496) | **2.87% / 3.82% / 2.16%** | **-25.4 / -26.0 dB** | clears NR30, writes 16 bytes at 20 T a byte, sets NR30, retriggers; the timer is one block long |
| (b) poll NR52 for a length expiry | 421.8 T of work a block, but **16,383.8 T busy polled** | **100%** (the poll never sleeps) | -17.6 / -14.7 dB | NR31=255 (a length of 1/256 s), an enable write with no trigger, then a trigger; the length ends the voice with the DAC on, the 16 bytes are written and it is retriggered |
| (c) write while the voice sounds | 8,192 writes at 8 and 12 T spacing, ~82,000 T | 100% while sweeping | no landing, so no usable audio | a sweep over every 4 T phase across five blocks |
| (0) static table, no reloads | 0 | 0% | floor -299.8 dB | the control |

- **(a) is the best of the three.** The reload always retriggers the voice, which pins the gap to the end of every 32-sample block, so it does not move with the trigger's start phase: eight start delays from 0 to 224 x 16 T gave the same -25.4 dB (tone) and -26.0 dB (pad) [V, `local/s17/report.txt`]. The gap is about 380 T: 16 writes at 20 T (`ld a,[hl+]`, `ldh [c],a`, `inc c`) plus the DAC and trigger writes. 380 / 16,384 = 2.3% of the block. The measured 7% modulation (`sqrt(2 x 0.0029)`) is the dropout plus the trigger's first sample; the "fit" register 1,799 (32 samples in 15,936 T, so no sample is cut) measured worse, **-24.0 dB**, so the cut is not the dominant term [V, `local/s17/timer-fit-tone-wave-hp.wav`].
- **(b) is not usable on cost alone.** It needs a length of 1/256 s to end each block, which is one frame-sequencer tick; the trigger must not enable the length in the same write, or SameBoy's DIV glitch reloads the counter to 255/256 s (that mistake gave one reload a second; S16 ▸ The account). Even with the counter right, the expiry-to-trigger latency (about 420 T) is less well aligned than the timer's, and the measured buzz is 8 to 11 dB worse.
- **(c) does not land on SameBoy's DMG-B.** SameBoy records `wave_form_just_read` in the APU tick *after* an instruction, while a CPU write happens inside the instruction, so a write cannot see the fetch it coincides with in the same instruction; the flag survives into the next instruction only if the fetch was the tick's last cycle. A blind sweep of 8,192 writes at 8 and 12 T spacing (every 4 T phase) over five blocks left wave RAM byte-identical to its load [V: `local/s17/report.txt`, the `$C010` read-back is the source bytes `8e fe 82 02 ...`; gbcli's audio log calls all 8,192 `wave_ram_while_playing`, which it defines as "may land ... or nowhere"]. This may be narrower than hardware, so method (c) is **not disproved on hardware**; S16's corruption finding was about *triggers* over an active voice, not writes, and S17b can try a timed write. What is disproved is that a blind write loop can stream, which is what an app would do first.

> **Correction (2026-11-22, S17d):** "does not land on SameBoy's DMG-B" is wrong. A writer whose phase against the channel is fixed lands on SameBoy at **one of 255 four-T phases** (and none of the other 254), so the model's window is one lattice point, not zero; see [S17d](2026-11-22-spike-s17d-write-window.md) ▸ Corrections to S17's finding. This sweep's 8,192 writes did not land one; why it missed that phase is not established. The conclusion that a blind loop cannot stream stands.

The timer's cost is close to the plan's guess of 100 M-cycles and 2.4% [I]; the measured 117.4 M and 2.87% [V]. The poll's 100% rules it out for an app that also runs a song and a dot.

## Pitch by the frequency register [V]

The sample plays at 8,192 Hz from register x = 1,792 (`NR33=$00`, `NR34=$87`). The shift changes only NR33 (and the register's high bits in NR34); the timer's block period is retuned to stay exactly 32 samples, because the reload must follow the rate:

| shift | register x | register's rate (2²¹/(2048-x)) | timer block | measured tone | error |
|---|---|---|---|---|---|
| 0 | 1,792 | 8,192.0 Hz | 16,384 T (TMA 0, TAC 65536 Hz) | **1,024.0 Hz** | 0.0 cents |
| +5 | 1,856 | 10,922.7 Hz | 12,288 T (TMA 64) | **1,365.2 Hz** | -0.1 cents |
| -5 | 1,708 | 6,168.1 Hz | 21,760 T (TMA 171, TAC 16384 Hz) | **771.0 Hz** | +8.6 cents |

The -5 error is the register grid at that rate (about 5 cents a step): the timer needs 2048-x to be a multiple of 4 when it uses the 16,384 Hz clock, and x = 1,708 is the nearest to the ideal 1,706 (a 341-step). The measured tones are the WAV's spectral peak (`scripts/wav_probe.py --peak`), not the formula. **The pitch, not the reload, is NR33/NR34's:** the block clock must change with it or the block stops being 32 samples, which is a scheduling consequence of streaming, not a second pitch control.

The app should bake at **8,192 Hz**, not the plan's 8,000: an 8,000 Hz bake played at 8,192 is 40 cents sharp. (8,000 Hz would need a 16,768 T block, which no TAC/TMA pair makes; a busy-wait could, and was not tried.)

## The pad's loop seam, and the 1 s throb Ben heard [V]

> **Correction, 2026-11-21 (S17b):** this section was measured on a stream that
> never looped (see the correction at the top), so the seam it analyses was not
> the seam that played: what Ben heard as a "bass drum" once a second was the
> pointer running through ROM, not the pad's slice repeating. The slice's own
> periodicity was checked on the data (`looped_chord`'s slice is exactly
> periodic) and still holds; the listening and the WAV analysis do not. Re-make
> this comparison against the fixed ROM, whose loop is 1.014 s of the pad's
> baked slice, before drawing any conclusion about the pad's own beat.

On `local/fm/s17-pad-timer.wav` Ben heard "a little like a bass drum when it loops", about six pad onsets in six seconds (the first pass is prefix + slice, 1.586 s, then one loop a second). It is not a seam click. The packed slice is exactly periodic: samples 4,800 and 12,992 both read level 9, the seam's step is one level against a median step of 0, and in the WAV the largest step within ±20 ms of each loop point is 0.054 against 0.204 anywhere else, with the same short-window mean (0.1194). The thump is the pad's **own beating, repeated by the 1 s slice**, with its crest at the slice's end: the slice's last 1,024 samples peak at 8 levels where its first 1,024 peak at 5, and the unrolled chord already has 18% of its amplitude envelope at 1 Hz and 21% at 3 Hz (`local/fm/chord-major-x0.4.wav`). The loop repeats that crest once a second, so the ear hears a kick at the end of each pass. A 2 s slice would halve the repetition, but `looped_chord` caps a slice at 8,192 samples because every phase step is a multiple of 8; a 16,384-sample slice needs a 4-step grid and is a design change for S21 and the decision leaf, at 4 KB more a chord.

For a one-shot ADSR'd sound the loop throb disappears (there is no slice to repeat), but the 256 Hz reload gap remains while the sound plays. It is less exposed than on the pad: the note is short (25 to 150 blocks for a pluck or bell), its attack is broadband and loud, and the dropout is proportional so it fades with the release. A sustained pad with a slow attack is the worst case, and it is what the S17 WAVs are.

## What it means for the plan

- **The CPU claim holds.** 2.9% at 8,192 Hz leaves the song, the UI and the pulse/noise voices almost all of the frame; the reload is not the risk.
- **The audio claim does not.** "Clean" is false at -26 dB on SameBoy's DMG-B. The block rate is 256 Hz, close to C4 (262 Hz) — the pad's own root — which is the least flattering place for a 256 Hz sideband; a chord on another degree will have it further from its partials, but the modulation is there at every pitch.
- **Next is S17b, not a redesign.** The emulator is the only evidence and click behavior is what emulators get wrong. If Ben hears a rough edge on the DMG against the pad and the other voices, the decision leaf's options are (i) 16 kHz streaming, which doubles the sample storage (about 60 KB from a 32 KB cartridge — not available) and so is only a diagnostic, (ii) accept the pad on held chords and keep short sounds, or (iii) wavetable-only. If it is masked, the timer method is the app's reload.
- **The poll method is out** on cost (100% of the CPU) whatever the ear says.
- **The bake rate is 8,192 Hz**, and the packed layout (prefix, slice, tail) already loops the pad correctly.

## Limits

- SameBoy's `dmg-b` model is not hardware. The treble and the reload click are exactly what an emulator can get wrong, and S16 was never checked on a DMG either.
- gbcli renders at 32,768 Hz with its high-pass filter off; every figure here is on the WAV after `scripts/wav_highpass.py` applied SameBoy's accurate model, and the spectra, not the samples, are compared.
- The pad figure is an amplitude modulation, not a listening test. The pad's own envelope moves (it is a chord of detuned voices) but not at 256 Hz; its raw on-grid share is -35.4 dB, so the -26.0 dB is the reload, not the music.
- The active-write result is a SameBoy model result; it does not prove a timed write fails on a DMG. It does prove a blind loop cannot be the app's stream.

## Reproduce

```
python3 -B -I spikes/s17/make_data.py
../gbcli/target/debug/gbcli build spikes/s17
python3 -B -I spikes/s17/run.py
```

Each case is `gbcli run spikes/s17/build/s17.gb --session NAME --from boot --patch RunMode=MODE --patch RunPitch=PITCH --patch RunSample=SAMPLE --frames N --wav OUT.wav --channels each`; the timer's cycles are `gbcli measure '$0050..MainLoop' --session NAME --iterations 16`; the poll's body is `PollReload..PollLoop` and its block `PollReload..PollReload`; the active sweep's read-back is `gbcli view memory '$C010' 16`. `scripts/wav_probe.py OUT-wave-hp.wav --frame RATE --start S --seconds 1 --raw --peak` gives each row.
