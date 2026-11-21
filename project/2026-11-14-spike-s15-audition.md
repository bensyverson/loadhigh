# Spike S15: the creature audition (2026-11-14)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. `audition/src/cast.asm` is `fixtures/roms/s15/cast.asm`.

The fifteen creatures of the [sound proposal](2026-11-14-creature-sounds-proposal.md) now play as sound, each with its family's handles (rulings ▸ Eighty-fourth round 4). The audition is a 32 KiB hand-written ROM (rulings ▸ Eighty-fourth round 5). The handles all reach the sound, with two exceptions found on the way. At the kernel's depth **the wobble cannot be heard**, so the audition plays it four times deeper. **A noise kick below rate 32 is silent**, and that includes `std.sequencer`'s own kick. Nobody has listened yet: the cast below is a starting point for Ben to judge by ear, not a ruling. Leaf `ynf9wH`.

## Listen

The ROM is `spikes/s15/s15-audition.gb`; the WAVs (32,768 Hz, 16-bit stereo, from gbcli's `--wav`) are in `local/s15-audition/` (not committed): `00-audition.wav`, the whole 85.3 s, and one per creature or band, `01-froggy.wav` to `17-band-b.wav`, each with its piano roll. Order and start times are in [the ROM's README](../spikes/s15/audition/README.md): the six pulse creatures (melody), the five wave creatures (bass line) and the four noise creatures (beat), 4.5 s each in roster order, then Band A (Froggy, Big Miss Amelia, Cinnamon, Stripey) at 67.8 s and Band B (Huggy, Zoey on pulse two, Snowy, Chocolate) at 76.2 s.

Each family uses one fixed hat (wave shape), so that only the creature changes: lead is a half duty, harmony a quarter, the wave a triangle and the noise long. Rebuild everything with `python3 -B -I spikes/s15/render.py`.

## The handles, as heard (through the proxies)

Nobody has listened to the audio yet. These are the checks that stand in for an ear. `render.py` prints each segment's register writes from gbcli's audio log (`handles.txt`). The loudness envelopes are RMS per 1/8 s with the DC removed, read from the WAVs by a stdlib script. The spectrograms come from `gbcli run --spectrogram`.

- **Envelope (pulse).** Distinct `NRx2` for all six creatures ($F1, $65, $A6, $2A, $C0, $F3). The envelopes show it. Froggy's note sounds for one window and the next is silent (3,295 then 1). Breadcat's notes rise (about 1,200 then 2,180 within a note). Amelia is the quietest pulse creature (about 1,500), and Huggy and Zoey are the loudest.
- **Length.** Froggy's length 24 ends each note within its step, and Floppy's 40 does the same on the wave (for example 2,020 then 462).
- **Octave.** Amelia's notes are an octave up, Sunny's an octave up and Snowy's an octave down, as shown in the piano rolls.
- **Slide-in (pulse one's sweep).** `NR10` gets $2F (Huggy: pace 2, down, shift 7) and $16 (Zoey: pace 1, up, shift 6) on every strike. After the slide's ticks comes a stop write ($08 or $00) and a write of the note's period. Huggy's spectrogram shows each note dropping in. Zoey's chirp lasts 2 frames (33 ms) and is barely a curve in the spectrogram, so it may be heard as a click rather than a slide. Ben should judge it, and 3 or 4 frames is the next thing to try. Four things the kernel's revision has to know:
  - A sweep does not stop on a note. The program has to stop it (pace 0) and then write the note's own period. The ROM does this after the creature's ticks. It starts the note as many sweep steps away as the sweep makes in those ticks, so that the snap is small (landing error at most 0.13 semitone for shift 6 or 7 and 4 steps, by `p ± p>>s` worked backwards).
  - The slide's depth depends on the note, because a sweep step is a fixed share of the period. For the same creature, the depth runs from 3.9 semitones at G4 to 10 semitones at G5 for Huggy, and from 4.6 to 9 for Zoey (read from the start periods in the log).
  - When stopping a downward sweep, keep NR10's way bit set. Clearing the negate bit after a negate step turns pulse one off (a DMG quirk). The ROM writes $08, not $00.
  - With a sweep that goes up, a high note can overflow and silence the channel. Keep the shift at 6 or more at lead pitches.
- **Stepped level (wave).** NR32 is written three times a note for Floppy, Sunny (full, half, quarter) and Beijo (quarter, half, full), and once for Cinnamon and Snowy. The envelopes follow: Sunny's goes 2,395, then 1,035, then 606. Beijo's goes about 1,100 and then 2,500. This makes a convincing pluck and swell from only three levels.
- **Wobble.** Writes come on every frame between strikes, for example 226 retunes in Sophia's 2 bars. **At the kernel's depth it is inaudible.** The depth is (WAVER − 4) << wobble 256ths of a semitone, at most ±1/8 semitone at wobble 3. At G4 to G5 a semitone is only 10 to 20 period units. Sophia's wobble 2 moved the period by at most one unit, a range of 0.00 to 0.10 semitone across a note (log, first build). So the audition plays it at four times the depth (`WOBBLE_BOOST`, (WAVER − 4) << (wobble + 2)). Then Sophia's wobble 2 swings about 0.4 semitone peak to peak, Huggy's wobble 3 about 0.8, and Beijo's wobble 2 on the wave about 0.5, all audible in the period trace and in Huggy's spectrogram. **The kernel's wobble needs this depth or more**, or wobble 1 and 2 are the same as no wobble. Its rate is fixed (24/256 a frame, about 5.6 Hz), so "slow" (the proposal's Beijo) is not something the cast can give.
- **Drum kit (noise).** Each kit has three distinct NR43 values: Stripey $47/$25/$03, Chocolate $57/$37/$17, Jizo $46/$15/$01, Ketchup $37/$07/$00. Only one value is shared between kits: Ketchup's kick is Chocolate's snare. **A rate below about 32 is silent at the start of a hit.** A trigger fills the noise register with ones, and the voice outputs nothing until a zero has shifted through, which takes 15 of its clocks. With the first kicks at rates 12, 4, 20 and 30, the WAV was exactly silent on every kick step (RMS 0, while the hats and snares sounded). At rate 14, `std.sequencer`'s `DRUM_RATE` kick, the clock is 51 Hz (NR43 $A5), so the wait is 290 ms, longer than its `DRUM_LEN` of 156 ms. **The kernel's kick makes no sound at all.** That was worked out by arithmetic, but the same thing was measured at rate 12. With kicks at rate 32 to 40, the kicks sound (Stripey's first step is now 3,156). It also squeezes the kits together: every kick, snare and hat now sits between rate 32 and 59. A deep kick may need the wave voice or a pulse sweep, which is outside the ruled handles.

## The cast (the starting point for 05's table)

Units are the kernel's ([sound.ldh](../crates/ldh-std/std/sound.ldh)). The source is `spikes/s15/audition/src/cast.asm`.

| creature | family | values |
|---|---|---|
| Froggy | pulse | level 15, down, pace 1; length 24; wobble 0; octave 0 |
| Big Miss Amelia | pulse | level 6, down, pace 5; rings; octave +12 |
| Sophia | pulse | level 10, down, pace 6; wobble 2 |
| Breadcat | pulse | level 2, up, pace 2; rings |
| Huggy | pulse | level 12, held (pace 0); wobble 3; slide-in from above: sweep pace 2, shift 7, stopped after 5 frames |
| Zoey | pulse | level 15, down, pace 3; slide-in from below: sweep pace 1, shift 6, stopped after 2 frames |
| Floppy | wave | full, half, quarter, 2 frames each; length 40 |
| Cinnamon | wave | half, held; rings |
| Snowy | wave | full, held; rings; octave −12 |
| Sunny | wave | full, half, quarter, 5 frames each; rings; octave +12 |
| Beijo | wave | quarter, half, full, 4 frames each; rings; wobble 2 |
| Stripey | noise | level 15; kick 36/1/24, snare 46/2/0, hat 56/1/6 (rate/fade/length) |
| Chocolate | noise | level 10; kick 32/4/0, snare 40/5/0, hat 48/3/0 |
| Jizo | noise | level 8; kick 37/1/12, snare 50/3/0, hat 58/1/3 |
| Ketchup | noise | level 15; kick 40/1/16, snare 52/1/16, hat 59/1/6 (lengthened from 6/6/2 after Ben listened, 2026-11-14) |

What a cast entry needs, by family: pulse needs the envelope byte, length, wobble, octave and three slide bytes (the NR10 value, the steps and the ticks). Wave needs three levels, the stage ticks, length, wobble and octave. Noise needs a level and three bytes for each drum (rate, fade, length). Each fits in 11 bytes or fewer.

## What is not done

- Nobody has listened. Every value above comes from the proposal's words, and the proxies above checked it.
- Only one phrase per family. A creature on harmony is heard only in the bands (Amelia in Band A, Zoey without her slide-in in Band B).
- The kernel (`std.sequencer`) is unchanged, as the brief required. The wobble depth and the drum rates above are for its revision.

  > **Applied 2026-11-14 (leaf `ynf9wH`):** the kernel's revision is 05-kernel-sequencer.md Revisions 35 to 37 (corrected 2026-11-14, review rv87: this said 961 to 963, the placeholders the revisions were drafted under) (the handles, the wobble at this depth, kick rates of 32 or more, the DACs kept on) and the cast is the music app's `CAST` there.

## Ben's ear (2026-11-14)

Ben listened to the whole audition: "all the different voices and sounds are great!" He questioned only Ketchup, whose hits were 23, 23 and 8 ms. Lengthened to 62, 62 and 23 ms with the same quick fade, he ruled "Ketchup is a little nicer. Let's roll with that". The cast above, with Ketchup's new lengths, is the cast. He also heard pops at notes' starts and ends. Part of that is the render: gbcli runs SameBoy with its high-pass filter off, so `scripts/wav_highpass.py` applies the hardware's filter afterward (`00-audition-hw.wav`). The rest is the ROM: the wave DAC is switched off and on before every bass note, a zero envelope switches a channel off at rests, and the wave's level steps are abrupt. The kernel's revision should keep the DACs on, fade by envelope, and reload wave RAM only when the shape changes.
