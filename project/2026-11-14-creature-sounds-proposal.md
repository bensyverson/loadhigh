# Each creature's sound: a first proposal (2026-11-14)

Leaf `ynf9wH`. Ben asked for each creature's sound to be designed (rulings ▸ Eighty-fourth round 3). This is the integrator's first pass, to put to Ben before anything is rendered. Nothing here is ruled.

## What a creature can change today

A creature is an `Inst` in the song (05 ▸ The kernel, `std.sequencer`; `crates/ldh-std/std/sequencer.ldh`): an envelope (start level 0 to 15, up or down, pace 0 to 7), a length (0 rings for the note, else it ends itself), a wobble (0 to 3) and `low`, the pitch of its lowest row. The hat sets the waveform and the trick a behavior; neither is the creature's.

Reading `sing` (sequencer.ldh, lines 262–289) shows how much of the `Inst` each family actually hears:

| family | rows | what reaches the sound | what is ignored |
|---|---|---|---|
| pulse | Lead, Harmony | everything: envelope, length, wobble, low | nothing; pulse one's sweep is not in `Inst` |
| wave | Bass | the level, cut to four volumes (silent, a quarter, half, full), length, wobble, low | the envelope's way and pace: the wave voice has no envelope |
| noise | Drums | the start level only | length, pace, wobble and low. Every drum creature plays the same kick, snare and hat (`DRUM_RATE`, `DRUM_PACE`, `DRUM_LEN`) |

So today the six pulse creatures can sound different, the five bass creatures can barely do so (loudness in three steps, how long a note lasts, wobble, register), and the four drummers can't differ at all except in loudness.

## Proposal

1. **Give each family its own handles, so every creature can sound like itself.**
   - **Pulse:** as today, plus an optional **slide-in** from pulse one's sweep (a chirp at the note's start). Only pulse one has a sweep, so a creature that uses it sounds plainer when it sings harmony, and the chooser would say so.
   - **Wave:** a **shaped level**. The program steps the wave voice's four volumes over a note's first ticks (full, then half, then a quarter), which gives a pluck or a swell without an envelope. It costs a register write on a few ticks of a note.
   - **Noise:** a **kit** in the creature: its own rate, fade and length for kick, snare and hat (three bytes each), in place of today's one table. A creature becomes a drum kit.
2. **A first cast, by character** (for Ben to correct; the family split is the interface's proposal by size, not yet ruled):

   | creature | family | character | sound |
   |---|---|---|---|
   | Froggy | pulse | bouncy, wide smile | a short, bright pluck: full level, fast fade, short length |
   | Big Miss Amelia | pulse | small, shy | soft and high: a low start, slow fade, one octave up |
   | Sophia | pulse | playful otter | a watery waver: middle level, wobble 2 |
   | Breadcat | pulse | soft loaf | a swell that rises like dough: the envelope going up from quiet |
   | Huggy | pulse | spacey alien | a held tone with a deep waver and a slide-in |
   | Zoey | pulse | shaggy dog | a bark: full level, medium fade, slide-in from below |
   | Floppy | wave | long bouncy legs | short, springy bass notes |
   | Cinnamon | wave | round bear | a soft, round bass at half level that rings |
   | Snowy | wave | big, hunched | the deepest, an octave below the rest, full and held |
   | Sunny | wave | bright sun | a higher bass with a plucked start |
   | Beijo | wave | the real cat | a purr: a slow, slight waver |
   | Stripey | noise | tiger | a punchy kit: hard kick, sharp snare |
   | Chocolate | noise | big brown bear | deep, soft thumps, long fades |
   | Jizo | noise | gentle dog | a light, brushed kit with short hats |
   | Ketchup | noise | bottle | splats: very short, bright hits |

3. **Ben chooses by ear, not from the table.** The proposal is first rendered as audio: one short phrase per creature, through gbcli's audio rendering (`--wav`), plus a bar of each family playing together. Ben listens and adjusts, and the cast table goes into 05 and the app once he rules on it.

## What it costs

- The kernel change in 1 (a sweep for pulse, the wave's level steps, a kit for noise) is a revision of 05's `std.sequencer` and its embedded module. The song's size grows by about 12 bytes for four `Inst`s, from 1,159 bytes.
- The audition needs a way to play a phrase as audio before the backend exists. Options: (a) a small hand-written ROM in the style of spike S12 that reads a cast table, and gbcli renders it; (b) wait for the interpreter's sound writes (leaf `wTXM7d`) and feed them to a sound model. (a) can be done now.
