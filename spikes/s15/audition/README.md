# audition

Spike S15's ROM: the fifteen creatures' sounds, played one after another for
Ben to judge by ear, then two bands. Started from `gbcli new` and cut down,
as S12's band view was. The finding is
[project/2026-11-14-spike-s15-audition.md](../../../project/2026-11-14-spike-s15-audition.md).

It needs no buttons. The screen shows the name of whoever is playing.

- `src/main.asm`: setup, the main loop, the VBlank handler and the labels.
- `src/audition.asm`: the player. A step every 7.466 frames (120 bpm, a
  1/256-frame accumulator, as in S12). It strikes notes and, between
  steps, runs the slide-in, the wave's level steps and the wobble.
- `src/cast.asm`: **the cast table**, one entry a creature.
- `src/score.asm`: the four 2-bar patterns and the order they play in.
- `src/text.asm`, `assets/fonts/main.yaff`, `include/hardware.inc`: from `gbcli new`.

`python3 -B -I spikes/s15/render.py` builds it, copies the ROM to
`spikes/s15/s15-audition.gb`, and writes the WAVs, piano rolls and
`handles.txt` (each segment's handle writes from gbcli's audio log) to
`/Users/ben/git/loadhigh/local/s15-audition/`.

## What it plays

Times are from power-on in `00-audition.wav` (85.3 s in all; the first note
sounds at 0.23 s, after boot). Each creature plays 2 bars (4 s) and then
rests a beat (0.5 s). Its own WAV (`NN-name.wav`) runs from its first step
to the next creature's first step.

| # | starts | who | voice | plays |
|---|---|---|---|---|
| 1 | 0.0 s | Froggy | pulse one | the melody |
| 2 | 4.8 s | Big Miss Amelia | pulse one | the melody |
| 3 | 9.3 s | Sophia | pulse one | the melody |
| 4 | 13.8 s | Breadcat | pulse one | the melody |
| 5 | 18.2 s | Huggy | pulse one | the melody |
| 6 | 22.8 s | Zoey | pulse one | the melody |
| 7 | 27.3 s | Floppy | wave | the bass line |
| 8 | 31.8 s | Cinnamon | wave | the bass line |
| 9 | 36.2 s | Snowy | wave | the bass line |
| 10 | 40.8 s | Sunny | wave | the bass line |
| 11 | 45.3 s | Beijo | wave | the bass line |
| 12 | 49.8 s | Stripey | noise | the beat |
| 13 | 54.2 s | Chocolate | noise | the beat |
| 14 | 58.8 s | Jizo | noise | the beat |
| 15 | 63.3 s | Ketchup | noise | the beat |
| 16 | 67.8 s | Band A: Froggy lead, Big Miss Amelia harmony, Cinnamon bass, Stripey drums | all four | 4 bars |
| 17 | 76.2 s | Band B: Huggy lead, Zoey harmony, Snowy bass, Chocolate drums | all four | 4 bars, then two beats of rest |

The music is in C major. The melody is G4 C5 E5 G5 E5 C5 D5, then E5 D5 C5 A4 G4 C5
(eighth notes and quarter notes). The harmony is a third or so below it.
The bass line is C3 C3 G2 A2 A2 E3, then F2 F2 C3 G2 G2 G2. The beat is kick, hat, snare and hat on the eighth notes.
Pitch 0 is C4 on the pulses and C3 on the wave, as in S12.

**The hat (the wave shape) is the same for every creature in a family**, so you only
hear the creature change. Lead is a half duty and harmony a quarter duty. The wave is a
triangle. The noise is the long 15-bit kind.

## The cast, in plain words

Pulse creatures sing the lead on pulse one. In a band, the harmony creature sings on
pulse two. Pulse two has no sweep, so Zoey has no slide-in in Band B.

| creature | values | sounds like |
|---|---|---|
| Froggy | level 15, fading down at pace 1; length 24/256 s; no wobble | a short, bright pluck; silence between notes |
| Big Miss Amelia | level 6, fading at pace 5; rings; an octave up | soft and high |
| Sophia | level 10, fading slowly (pace 6); wobble 2 | a steady tone with a waver |
| Breadcat | level 2, rising at pace 2; rings | each note swells up from quiet |
| Huggy | level 12, held; wobble 3; slides down into each note (sweep pace 2, shift 7, 5 frames, 5 steps) | a held, wavering tone that drops into each note |
| Zoey | level 15, fading at pace 3; slides up into each note (sweep pace 1, shift 6, 2 frames, 4 steps) | a loud bark with a quick chirp up |

Wave creatures play the bass. The levels go in steps, holding each of the first two for a number of frames:

| creature | values | sounds like |
|---|---|---|
| Floppy | full, half, quarter, 2 frames each; length 40/256 s | short, springy notes |
| Cinnamon | half, held; rings | soft and round |
| Snowy | full, held; rings; an octave down | the deepest bass |
| Sunny | full, half, quarter, 5 frames each; rings; an octave up | a higher bass with a plucked start |
| Beijo | quarter, half, full, 4 frames each; rings; wobble 2 | swells into each note, wavering |

Noise creatures are drum kits. A rate is the kernel's 0 to 59, where higher sounds brighter.
A fade is the envelope's pace, and a length is in 256ths of a second (0 lets the fade end the hit).

| creature | level | kick | snare | hat |
|---|---|---|---|---|
| Stripey | 15 | rate 36, fade 1, length 24 | rate 46, fade 2 | rate 56, fade 1, length 6 |
| Chocolate | 10 | rate 32, fade 4 | rate 40, fade 5 | rate 48, fade 3 |
| Jizo | 8 | rate 37, fade 1, length 12 | rate 50, fade 3 | rate 58, fade 1, length 3 |
| Ketchup | 15 | rate 40, fade 1, length 16 | rate 52, fade 1, length 16 | rate 59, fade 1, length 6 |

The wobble here is **four times the kernel's depth**: (WAVER - 4) << (wobble + 2)
256ths of a semitone, at the kernel's rate. At the kernel's own depth, nothing could be heard (see the finding).
