# Spike S16: healing the wave voice's RAM at an idle tick (2026-11-14)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

Question 455's option (d) ([11-answered-questions.md ▸ 455](design/11-answered-questions.md), rulings ▸ Eighty-sixth round 8) was written from memory and had not been checked. It says: after a wave strike over a sounding wave note, rewrite the 16 wave RAM bytes at the next tick the voice is idle (NR52 bit 2 clear), with the DAC left on, so there is no pop. **On SameBoy's DMG-B, (d) works as a mechanism, with one limit that matters.** The fault reproduces. Writes made while the voice is idle land. The rewrite changes the rendered output by exactly nothing, sample for sample, before or after the high-pass filter. **The limit is that a `std.sequencer` rest does not make the voice idle.** A stop only writes volume 0 (05 ▸ The sound step, Revision 36), and NR52 still reads the voice as on. So the only things that idle the voice are a note ended by its own length and a shape load. Of the five wave creatures, only Floppy (length 40) has such notes, so (d) never fires for the other four. It also means a strike after a rest is a strike over an active voice, and it corrupts at exactly the same rate as a strike over a sounding note. 455 and 05 ▸ What remains say that strike is safe. It is not. Leaf `KVLqXe`. Not checked on hardware.

> **Added 2026-11-14 (phase 2; ▸ The length stop, measured):** question 477 (a)'s fix, a stop that also writes a length of 1/256 s, is itself silent: sample-identical to the volume-0 stop at 32 phases, and the voice idle within 2.2 ms. But it changes the *next* note. Struck from idle, a wave note on SameBoy's DMG-B opens with one sample at full scale. Struck over a silent but active voice, it opens with the waveform's current sample instead. So after the length stop, every wave note that follows a rest starts with a larger transient than it does today: about 2.1 times the level after the high-pass, in all 32 trials. The build is held for Ben ([question 487](design/11-open-questions.md)).

> **Added 2026-11-14 (phase 2, built; ▸ The idle load and the account):** Ben ruled question 487 (a), and the length stop, the heal and question 488's idle load are built in the sound step's model and 05 (Revision 47). Part 5 shows that a different shape written while the voice is idle, its DAC on, lands and makes no step, where today's load with the DAC switched makes one. It also checks the step's idle account against measured note ends, and finds one case the account must widen: a note of length 1/256 s can sound for 255/256 s.

Evidence markers as in the design set: **[V]** verified against the source named, **[R]** recollection, **[I]** inference with the reasoning shown.

## Reproduce

```
python3 -B -I spikes/s16/render.py [OUT_DIR]
```

This builds `spikes/s16/heal/` (one hand-written asm file; see [its README](../spikes/s16/README.md)) with `gbcli build` (RGBDS 1.0.4). It runs the ROM on `gbcli`'s default model, `dmg-b`, from `/Users/ben/git/gbcli/target/debug/gbcli` (built 2026-11-13 22:57; gbcli at `464d66a`). It prints everything quoted below and writes it to `OUT_DIR/report.txt`, together with the scene's WAVs: raw, and after `scripts/wav_highpass.py`. The ROM runs with interrupts off, so it is deterministic: two runs gave byte-identical reports. The full run takes 3.2 s wall. *(With part 4, added below: 6.0 s, `time`, and two runs again gave byte-identical reports; parts 1 to 3 report exactly as before.)* *(With part 5: 11.2 s wall, `time`, about 8 s of it CPU; two runs gave byte-identical reports, and parts 1 to 4 report exactly as before, `cmp` of the report's first 177 lines against a run from before part 5.)*

## What SameBoy emulates (read, then run)

From `/Users/ben/git/gbcli/crates/sameboy-sys/SameBoy/Core/apu.c` [V, read]. This assumes the gbcli binary was built from this checkout. That was not traced, but the run below behaves exactly as this code says.

- **When the fault fires** (`GB_apu_write`, case `GB_IO_NR34`, lines 2079–2122). A write to NR34 with bit 7 set corrupts only when all three hold: the model is not a CGB, `is_active[GB_WAVE]` is true, and `sample_countdown == 0`. The last condition means the strike lands in the one 2 MHz APU cycle just before the voice reads its next sample. Volume (NR32) is not part of the condition.
- **What it does.** Let `offset = ((current_sample_index + 1) >> 1) & 0xF`, the byte about to be read.
  - If `offset < 4` (and the model is not MGB), only byte 0 changes: it becomes byte `offset`.
  - Otherwise, the first byte of the aligned 4-byte block that holds `offset` becomes the bitwise majority of byte 0, that byte and byte `offset`. Then that block is copied over bytes 0–3.
  - So a strike changes 1, 4 or 5 bytes (2, 8 or 10 samples).
  - The source comment says units vary. DMG-B units have shown "both plain block copy and source-byte corruption". MGB and SGB2 are "non-deterministic" on most units. The emulated variant is "the majority variant measured on DMG".
- **Who can write wave RAM** (`GB_apu_write`, lines 1791–1797; reads, `GB_apu_read`, 1210–1218). The CPU's access is redirected or dropped only while `is_active[GB_WAVE]` is true. While the voice is active, a DMG access lands only in the cycle the voice reads a byte, and only on that byte. A read outside that cycle gives $FF. With the voice inactive, the access goes straight to the 16 bytes, whatever NR30's DAC bit says.
- **What makes the voice inactive.** The length counter reaching 0 (lines 762–778), the DAC turned off (NR30 bit 7 clear, line 2058), or the APU turned off. Nothing in NR32 does it.

## Fact 1: the fault reproduces [V]

A 16-byte pattern of distinct bytes (`01 23 45 67 89 AB CD EF FE DC BA 98 76 54 32 10`) is loaded for every trial. The voice is struck, then struck again after 200 + 141·n + d M-cycles (n = 0..31 walks the sample being read, d = 0..127 the phase within it). Then the DAC is turned off and the RAM is compared with the pattern.

| sweep | trials changed | bytes changed per hit (count) |
|---|---|---|
| period 1792 (timer 256 APU cycles), volume full | 30 of 4,096 | 1 byte: 8; 4 bytes: 11; 5 bytes: 11 |
| period 1793 (timer 255), volume full | 15 of 4,096 | 1: 4; 4: 6; 5: 5 |
| period 1792, **volume 0** | **30 of 4,096, the same (n, d) as at full volume** | the same |

- The changed bytes match the model above, case by case. For example, n = 5, d = 44 left `89 AB CD EF` in bytes 0–3 (block 1 copied over block 0). n = 14 left `DC DC BA 98` in bytes 0–3 and also changed byte 8: the majority of $01, $FE and $DC is $DC, written to byte 8 before the copy.
- Struck 4,096 times in a row over one note, at the same spread of phases, the RAM ended as `32 54 32 10 89 AB CD EF …`: bytes 0–3 changed, and the rest untouched.
- **Rate.** With a 256-cycle timer, each row of 128 phases had exactly one hit (30 of 32 rows). With a 255-cycle timer, about one row in two had a hit. The hit's d falls by 13 per row, which is 141 − 128 and confirms that n steps a little over one sample [I].
  - So, for a strike at a random phase, the chance is 2/(2,048 − period) when the timer length is even, and 1/(2,048 − period) when it is odd [I: the window is one 2 MHz cycle, and a CPU write lands only on every second one, at a parity that both strikes share]. That is within a factor of 2 of 05's "about 1 strike in (2,048 − period)".
- **Volume 0 does not protect** [V, third row]. That is the state `std.sequencer`'s stop leaves the voice in.

## Fact 2: writes land while the voice is idle with its DAC on [V]

A note was struck with a length of 4/256 s, and the ROM polled NR52.

- Just after the strike, NR52 read `$F5` (wave bit set).
- After 781 polls it read `$F1` (wave bit clear). NR30 read `$FF`, so the DAC bit was still set.
- Written then: `FE DC BA 98 76 54 32 10 01 23 45 67 89 AB CD EF`. Read back: the same 16 bytes.
- Afterwards NR52 still read `$F1` and NR30 `$FF`: the writes did not wake the voice or touch the DAC.
- gbcli's audio log marks each of these writes `effect: applied`.

## Fact 3: the rewrite makes no step [V]

The scene runs as follows.

1. The voice is struck, then struck over at a phase from fact 1, which leaves `89 AB CD EF 89 AB CD EF FE …`.
2. After 20 frames, the note is ended by a length of 8/256 s.
3. Ten frames later, the heal writes the 16 pattern bytes to $FF30–$FF3F. RAM then reads back as the pattern. NR30 is not written.
4. Ten frames later, a second note is struck from idle.

The control is the same ROM with `HealFlag` patched to 0. It sends the same 16 writes to WRAM in the same cycles, so its RAM stays corrupted.

- **Heal against control.** The two WAVs are identical, raw and high-passed, for every sample up to 27,988. That is 167.7 ms after the rewrite, and 11 samples (0.34 ms) after the second note's strike. From there on they differ, because one note plays the healed wave and the other the corrupted one, which is the point of the heal.
  - Their being identical up to that sample also shows the two runs kept the same cycle timing.
  - The 11-sample gap is how far the log-to-WAV alignment can be trusted. It does not affect the result, since nothing differs for 167 ms after the rewrite.
- **Around the rewrite**, high-passed, the output is 0, with no change between samples. The voice sits at the raw level of the DAC's sample 0, 4,081, the same in both runs.

After the high-pass filter, in the 2 ms after each event (`step` is the largest change between neighboring samples; `level` the largest absolute value):

| event | step | level |
|---|---|---|
| mid-note, for scale | 341 | 4,548 |
| the note ended by its length | 26 | 4,522, decaying (τ ≈ 5.7 ms) |
| **the heal's 16 writes** | **0** | **0** |
| the control at the same samples | 0 | 0 |
| a note struck from idle | 4,897 | 9,071 |
| a stop by volume 0 (`std.sequencer`'s) | 5,867 | 4,651 |
| a note struck over the silent (volume-0) one | 3,031 | 4,807 |
| a stop by a length of 1/256 s | 2,351 | 4,751 |

- **The note's own cut and start are steps, and the rewrite is not.** A note ending by its length drops the raw output from the waveform to the idle level, 4,080. After the filter that is an offset of about 4,500 that decays. It is the same kind of event as the volume-0 stop, which lands at the same raw level (4,077–4,080), and both are 05 ▸ What remains (3). A strike from idle is the largest step in the table: the note's own start. Neither depends on the rewrite. The step sizes depend on where in the waveform the event lands, so compare them only roughly.
- One more change in the raw output, unexplained: a single step from 4,080 to 4,081, at sample 21,419. It is in the wave channel alone (`--channels each`), about 120 ms after the note ended and before the rewrite. It appears in both runs, so it does not come from the rewrite, and it is 3 LSB against the idle step's ~4,000.

## A `std.sequencer` rest leaves the voice active [V]

The scene set NR32 to 0 over a sounding note, as `sound.stop(.wave)` does (05 ▸ The sound step: "on the wave voice write 0 to the volume byte"). NR52 then read `$F5`: wave bit set, the voice still on. The sequencer ends a note that has run its steps through `hush`, which calls `sound.stop` (05 ▸ The kernel), so every rest leaves the voice in this state. Only three things idle it:

- A note with an `Inst.length` that has run out. The length counter keeps counting at volume 0, so a note cut short by `hush` still goes idle when its length expires [I from apu.c 762–778: nothing there reads the volume].
- A shape load, which turns the DAC off and on.
- Power-off.

What follows:

- **(d) heals only after a length-ended wave note.** In the cast (05 ▸ What it looks like in a program, `CAST`), only Floppy's `Inst` has a wave length (40). With Cinnamon, Snowy, Sunny or Beijo playing, the voice never goes idle between hats, (d) never fires, and the damage lasts until the next change of hat, as under (a).
- **A strike after a rest is not safe.** It is a strike over an active voice at volume 0, and fact 1's third row shows it corrupts as often as a strike over a sounding note. So the risk applies to every wave strike except those after a length-ended note or a shape load. 455 and 05 ▸ What remains (1) say a strike after a rest "cannot" corrupt "since the voice is idle". That is wrong for this kernel.

A possible change (for the integrator to raise; not decided here): the wave stop could also write a length of 1/256 s (NR31 $FF, then NR34 with the length bit and no start bit), on top of volume 0.

- In the ROM, a sounding note given that write went idle at once (1 poll; NR52 `$F1`, NR30 `$FF`) [V, one run]. In general it can take up to 1/256 s [I: one length clock, or none when the DIV glitch at apu.c 2137 clocks it on the write].
- It ends at the same raw level as the volume-0 stop (4,080–4,082 against 4,077–4,080) [V, one run each].
- With it, every rest idles the voice. A strike after a rest becomes safe, and (d) gets a heal point at every rest.
- The cost: two more writes in the stop, and a change to the trace's sound writes.
  > *Corrected 2026-11-14 (▸ The length stop, measured): there is a third cost. Every wave note after a rest is then struck from idle, and on SameBoy such a note opens with a full-scale first sample.*

## Verdict

**(d) works, with a stated limit.**

- On SameBoy's DMG-B, all three facts hold. The fault is real and confined to wave RAM. Writes made while the voice is idle, with its DAC on, land. The 16-byte rewrite leaves the output unchanged, sample for sample.
- Since the heal rewrites all 16 bytes, it repairs whichever variant a real DMG has, as long as the damage stays inside wave RAM [I]. Every model SameBoy describes keeps it there.
- The limit: with 05's sound step as written, the voice goes idle only after a note ended by its own length or at a shape load. A rest does not idle it. So (d) heals one wave creature of five, and the safe-after-a-rest claim must come out of 455 and 05.
- (d) covers a whole bass line only if the stop also idles the voice (the length-1 write above), and that is a design choice for Ben.
- For the build, if it goes ahead:
  - The hardware layer can test NR52 bit 2 just before a wave strike to know exactly whether the strike risked the fault.
  - It should run a due heal before a strike in the same tick.
  - The Rust model, which cannot read NR52, needs its own account of when a length runs out.
- Not checked on a real DMG. SameBoy's own comments say units differ in which bytes they change, though not whether.

## The length stop, measured (2026-11-14, leaf `KVLqXe` phase 2)

Ben ruled question 477 (a): the wave's stop also writes a length of 1/256 s, so every rest idles the voice (rulings ▸ Eighty-sixth round 10). The build was to wait for one more run showing that this stop clicks no more than the volume-0 stop. **The stop itself is silent: it is sample-identical to the volume-0 stop. But it changes the next note's start.** That note is struck from idle, and on SameBoy a wave note struck from idle opens with one full-scale sample. So its onset is about twice as large after the high-pass. Per the brief, the build stops here, and Ben decides again ([question 487](design/11-open-questions.md)).

**Method.** Part 4 of the ROM (`Stops` in `heal/src/main.asm`) runs from a checkpoint at its start, three times: as built, with `StopFlag` patched to 0, and with `MuteFlag` patched to 1. Each run has 32 trials, and each trial does the following.

1. Turn the DAC off and on, which idles the voice and loads the pattern.
2. Strike a note from idle: period 1792, full volume, no length.
3. Wait 8 frames, then 200 + k × 141 M-cycles. k = 0..31 walks the stop across one cycle of the waveform and one period of the length clock (both 4,096 M-cycles).
4. Stop the note with NR32 0. Then, as built, NR31 $FF and NR34 $47 (length on, no start bit). With `StopFlag` 0, those two bytes go to WRAM instead, in the same cycles.
5. Read NR52 40 times, every 461 M-cycles (counted by hand from the instructions), so 17.6 ms in all, past a frame.
6. Wait 8 frames, then strike the next note with no DAC switch: NR32 $20, then NR34 $87. With `MuteFlag` 1, NR32 is 0 at the strike instead, and $20 is written 200 M-cycles later, past the first sample (130 M-cycles at this period). With `MuteFlag` 0, $20 is written again then, unchanged.
7. Wait 8 frames.

Both branches take the same cycles, so the three runs strike and stop at the same samples. The report checks this. Two runs gave byte-identical reports.

**The stop** [V]. High-passed, from the logged NR32 write. (At trial 0's next strike, the raw output's step came 32 samples, about 1 ms, after the logged write, and SameBoy's band-limited output rang for about 20 samples before it. So a 2 ms window from the logged write holds the event.)

| | volume 0 only | volume 0, then the length stop |
|---|---|---|
| step within 2 ms (max, median of 32) | 6,041, 3,449 | 6,041, 3,449 |
| level within 2 ms | 4,745, 4,293 | 4,745, 4,293 |
| step and level within 18.3 ms | as within 2 ms | as within 2 ms |
| the two runs' largest difference within 18.3 ms of any stop | 0 | |
| raw level from 6.1 to 18.3 ms after | 4,080 | 4,080 |
| NR52's wave bit | set at every read, in every trial | clear by the 6th read (2.2 ms) at the latest, and clear at every read after |

- **The voice goes idle within the tick.** In 16 of the 32 trials the wave bit was already clear at the first read, just after the NR34 write. In the rest it cleared within 5 reads.
  - This fits apu.c [I, from lines 2137–2152 and 750–778]. Enabling the length while the DIV divider's low bit is 1 clocks the length at once, from 1 to 0. Otherwise the next length clock does it, at most half a 1/256 s period away, 1.95 ms. A note whose length was already on (Floppy's) gets no clock at once, since the length is not newly enabled. Its next clock is at most a full period away, 3.9 ms [I].
  - The next tick is at least 16.7 ms later, so the voice is always idle by then.
- **The stop adds no click.** At every phase, the length stop's output is the volume-0 stop's, sample for sample, before and after the filter. The two runs first differ 14 samples after the next note's strike.

**The next note** [V]. High-passed, within 2 ms of the logged strike:

| | over the silent, active voice (after the volume-0 stop) | from idle (after the length stop) | from idle, struck at volume 0, volume set 200 M-cycles later |
|---|---|---|---|
| step (max, median) | 3,189, 2,979 | 7,040, 6,517 | 666, 628 |
| level (max, median) | 4,234, 4,104 | 9,068, 8,768 | 3,734, 3,625 |

- The note from idle has the larger onset in all 32 trials. Its step is 1.87 to 2.57 times the other's, and its level 2.06 to 2.20 times.
- In the raw output, the note from idle starts at 4,077 (the idle level) and holds about −3,500 to −4,200 for four samples (123 µs) before the waveform starts. Over the silent voice, those four samples are 245 to 394. (Trial 0, from a run before `MuteFlag` was added, at the same samples.)

**Why** [V, SameBoy's source read; not checked on hardware]:

- On a start, the voice first plays the high nibble of its held sample byte (apu.c, `GB_IO_NR34`, lines 2123–2127). It keeps playing it until the first sample clock, (2,051 − period) beats of the 2,097,152 Hz clock later. That is 123 µs at period 1792, and about 0.96 ms at period 44, the wave's C1 [I].
- `read_wave_sample_bus` (lines 873–883) models "the inactive DMG wave bus as pulled high". So once a voice has been started, while it is idle with its DAC on, its sample clock keeps loading $FF into the held byte. A start from idle therefore plays 15, the far end of the DAC's range from the idle level, for its first sample.
- Over an active voice, the held byte is the waveform's own current sample.
- The muted run confirms that the first sample is the difference. With that sample at volume 0, the note from idle starts with a smaller step than either of the others.

**What this means for the build.**

- The length stop removes the fault after a rest, and gives (d) a heal point at every rest.
- But every wave note after a rest then starts from idle, with a louder onset than it has today: a full-scale sample, from 0.1 ms long at high notes to about 1 ms at the lowest.
- Notes that already start from idle, after Floppy's length-ended notes, already open this way.
- Whether the onset is audible is for Ben's ear. The renders are in OUT_DIR as `stop-length-hp.wav` (the length stop), `stop-volume-hp.wav` (the volume-0 stop) and `stop-muted-hp.wav` (the length stop, with the next note's first sample muted). Each holds the 32 trials, 13.1 s.
- Not checked on a real DMG.

## The idle load and the account (2026-11-14, leaf `KVLqXe` phase 2, question 488)

Ben ruled question 487 (a), build the length stop (rulings ▸ Eighty-sixth round 17), and question 488 yes, load a shape while the voice is idle with no DAC switch, once one more run confirms it (round 16). The build also needed the step's own account of when the voice is idle, since neither the Rust model nor the ROM reads NR52 for it (05 ▸ The sound step, Revision 47). Part 5 of the ROM (`IdleLoad` and `Lengths` in `heal/src/main.asm`; `idle_load` in `render.py`) checks both. **The idle load lands and makes no step. The account holds at every length measured but one: a note of length 1 can run 255/256 s.**

**Method.** `IdleLoad` runs from a checkpoint at its start, three times.

1. Turn the DAC off and on and load `Pattern`, then strike a note from idle (period 1792, full volume, no length) and let it sound 8 frames.
2. Stop it with the length stop (NR32 0, NR31 $FF, NR34 $47) and poll NR52 until the wave bit clears. Wait 10 frames.
3. Write `Other`, every bit of `Pattern` flipped, to $FF30–$FF3F with the DAC on (as built, `LoadFlag` 1). The control (`LoadFlag` 0) sends the same 16 writes to WRAM. A third run (`SwitchFlag` 1) also writes NR30 $00 before the bytes and $80 after them, as the step's load did before Revision 47. With `SwitchFlag` 0 those two writes go to WRAM. Every branch takes the same cycles.
4. Read wave RAM back, wait 10 frames, strike the next note from idle with no DAC switch, and wait 10 frames.

**The load** [V]:

- After the length stop the voice was idle in 81 polls (1.08 ms), NR52 `$F1`, NR30 `$FF`.
- As built, wave RAM read back `Other`: all 16 bytes landed (the audio log marks each `effect: applied`), with no NR30 write. NR52 and NR30 still read `$F1` and `$FF` after it. The control's RAM still held `Pattern`.
- **The load and the control are sample-identical, raw and high-passed, until 14 samples (0.43 ms) after the next note's strike**, which is 167.8 ms after the load. From there they differ, since one note plays `Other` and the other `Pattern`. High-passed, from 2 ms before the load to 2 ms after it, both are 0 (raw level 4,078 throughout).
- The load with the DAC switched first differs from the load 0.98 ms after its first write. Over the same window its high-passed step is 2,758 and its level 4,063, the raw output falling to 0 while the DAC is off. That is the click question 488 removes.
- The next note's onset is about the same in all three (step 5,604, 5,460 and 5,604): each is struck from idle (▸ The length stop, measured).

**The account** [V, one phase each; the bound is 05's]. `Lengths` strikes a note from idle with each length L, its length bit newly on, and counts polls of 14 M-cycles until NR52's wave bit clears. 05's account says the voice is idle ceil((L + 1) × 15 / 64) published ticks after the strike, 17,556 M-cycles a tick.

| L (256ths of a second) | nominal | idle after | account | to spare |
|---|---|---|---|---|
| 1 | 3.9 ms | **not within 875 ms** (65,536 polls) | 1 tick by the formula; 61 as built | — |
| 4 | 15.6 ms | 13.9 ms | 2 ticks | 20,496 M |
| 40 | 156.2 ms | 156.0 ms | 10 | 11,984 M |
| 63 | 246.1 ms | 245.8 ms | 15 | 5,558 M |
| 64 | 250.0 ms | 249.8 ms | 16 | 19,012 M |
| 127 | 496.1 ms | 495.8 ms | 30 | 6,762 M |
| 200 | 781.2 ms | 781.0 ms | 48 | 23,744 M |
| 1, the length bit already on | 3.9 ms | 3.64 ms | | |
| Floppy's 40, given the length stop three frames in (length already on) | | 2.99 ms after the stop | 1 tick | |

- **A note of length 1 can run 255/256 s.** SameBoy's NR34 write [V, apu.c, `GB_IO_NR34`, after the start]: when the write turns the length on while it was off, and the APU divider's low bit is 1, it clocks the length once at once. If that takes it to 0 and the write starts the note, the length is set to 255. So a strike with a length of 1 sounds for 1/256 s or 255/256 s, by the divider's phase. With the length bit already on, the same note went idle in 3.64 ms. The account therefore counts a length of 1 as 256, 61 ticks. For every other L the glitch only shortens the note by one clock. The length stop is not touched by it, since it has no start bit: the glitch takes its length from 1 to 0, and the voice goes idle at once.
- Every other note went idle within its nominal length, with at least 5.3 ms to spare against the account. That is more than the handler's 1.2 ms of jitter in when the step runs (05 ▸ Timing and the oracle). The bound holds in general [I]: ceil((L + 1) × 15 / 64) ticks is at least (L + 1)/256 s, since a tick (1/59.73 s) is longer than 64/15 of 1/256 s, and a note of length L ends within L/256 s of its strike, its first length clock coming within one 256th.
- The length stop over Floppy's note, whose length was already on, gets no clock at once, and took 2.99 ms here. That fits ▸ The length stop, measured, which put it at most 3.9 ms away [I]. A tick later the voice is idle at every phase.
- One phase per length. The worst case over phases is the bound above, not a measurement.

**What it means.** The build goes ahead with all of 488: a shape loaded while the account says idle is written with the DAC left on, and the switch stays only for a load while the voice is active (a change of hat on a note struck straight over another). The heal uses the same write. Not checked on a real DMG; the length glitch is documented for hardware too [R: Pan Docs ▸ Audio details ▸ Obscure behavior, from memory].
