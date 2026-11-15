# Spike S16: healing the wave voice's RAM at an idle tick (2026-11-14)

Question 455's option (d) ([11-answered-questions.md ▸ 455](design/11-answered-questions.md), rulings ▸ Eighty-sixth round 8) was written from memory and had not been checked. It says: after a wave strike over a sounding wave note, rewrite the 16 wave RAM bytes at the next tick the voice is idle (NR52 bit 2 clear), with the DAC left on, so there is no pop. **On SameBoy's DMG-B, (d) works as a mechanism, with one limit that matters.** The fault reproduces. Writes made while the voice is idle land. The rewrite changes the rendered output by exactly nothing, sample for sample, before or after the high-pass filter. **The limit is that a `std.sequencer` rest does not make the voice idle.** A stop only writes volume 0 (05 ▸ The sound step, Revision 36), and NR52 still reads the voice as on. So the only things that idle the voice are a note ended by its own length and a shape load. Of the five wave creatures, only Floppy (length 40) has such notes, so (d) never fires for the other four. It also means a strike after a rest is a strike over an active voice, and it corrupts at exactly the same rate as a strike over a sounding note. 455 and 05 ▸ What remains say that strike is safe. It is not. Leaf `KVLqXe`. Not checked on hardware.

Evidence markers as in the design set: **[V]** verified against the source named, **[R]** recollection, **[I]** inference with the reasoning shown.

## Reproduce

```
python3 -B -I spikes/s16/render.py [OUT_DIR]
```

This builds `spikes/s16/heal/` (one hand-written asm file; see [its README](../spikes/s16/README.md)) with `gbcli build` (RGBDS 1.0.4). It runs the ROM on `gbcli`'s default model, `dmg-b`, from `/Users/ben/git/gbcli/target/debug/gbcli` (built 2026-11-13 22:57; gbcli at `464d66a`). It prints everything quoted below and writes it to `OUT_DIR/report.txt`, together with the scene's WAVs: raw, and after `scripts/wav_highpass.py`. The ROM runs with interrupts off, so it is deterministic: two runs gave byte-identical reports. The full run takes 3.2 s wall.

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
