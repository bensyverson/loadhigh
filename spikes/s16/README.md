# Spike S16: healing the wave voice's RAM

A hand-written ROM that checks question 455's option (d) on gbcli's DMG
(SameBoy's DMG-B): a wave note struck over a sounding one can change the
first bytes of wave RAM, and (d) rewrites the 16 bytes at the next tick the
voice is idle, with its DAC left on. The finding is
[project/2026-11-14-spike-s16-wave-heal.md](../../project/2026-11-14-spike-s16-wave-heal.md).

Run:

```
python3 -B -I spikes/s16/render.py [OUT_DIR]
```

It builds `heal/` with `gbcli build`, copies the ROM to `spikes/s16/s16-heal.gb`,
runs parts 1 and 2 to a checkpoint, renders part 3 twice from it, and prints
the three facts (also written to `OUT_DIR/report.txt`). OUT_DIR (default
`/Users/ben/git/loadhigh/local/s16-wave-heal`, not committed) gets
`heal.wav`, `control.wav` and their high-passed copies `heal-hp.wav`,
`control-hp.wav` (through `scripts/wav_highpass.py`), and part 4's
`stop-length.wav`, `stop-volume.wav`, `stop-muted.wav` and their `-hp`
copies, and part 5's `load-load.wav`, `load-control.wav`, `load-switch.wav`
and their `-hp` copies. gbcli is `$GBCLI` or `../gbcli`'s debug build. The
whole run takes about 11 seconds.

The ROM (`heal/src/main.asm`, one file, no assets) runs with interrupts off,
so every run is the same to the cycle:

1. **Sweep.** For n = 0..31 and d = 0..127: load a pattern of 16 distinct
   bytes, strike the wave voice, wait 200 + n × 141 + d M-cycles (n walks
   the sample being read, d the phase within it), strike it again, turn the
   DAC off and compare. Three sweeps: period 1792 and 1793 at full volume,
   and 1792 at volume 0 (the state `std.sequencer`'s stop leaves). Then
   4,096 strikes in a row over one note. Records in `wRec0`-`wRec2`.
2. **Landing.** A note ended by its length with the DAC on: NR52, NR30, and
   16 bytes written and read back. Then a sounding note stopped by writing
   a length of 1/256 s over it.
3. **Scene** (the WAV). A note, struck over at a phase part 1 found
   corrupting; ended by its length; ten frames; the heal rewrites the 16
   bytes (`HealFlag` = 1) or the control sends the same writes to WRAM in
   the same cycles (`HealFlag` = 0, patched by `render.py`); ten frames; a
   note struck from idle; a stop by volume 0; a note struck over the silent
   one; a stop by length 1.
4. **Stops** (added 2026-11-14, question 477 (a)'s check). Run three times
   from a checkpoint at its start. Each run has 32 trials: a note struck
   from idle is stopped at its own phase by volume 0, then NR31 $FF and
   NR34 length-on without the start bit. With `StopFlag` = 0 those two
   bytes go to WRAM in the same cycles instead (today's volume-0 stop).
   NR52 is read 40 times after the stop (`wStopReads`). Then the next note
   is struck with no DAC switch. With `MuteFlag` = 1 it is struck at
   volume 0 and given its volume after its first sample.
5. **Idle load** (added 2026-11-14, question 488's check). Run three
   times from a checkpoint at its start. A note is stopped by the length
   stop; once NR52 shows the voice idle, `Other` is written to wave RAM
   with the DAC on (as built), to WRAM (`LoadFlag` = 0, the control), or
   to wave RAM between NR30 $00 and $80 (`SwitchFlag` = 1, the load as it
   was); then the next note is struck. Then **Lengths**: notes struck with
   lengths of 1 to 200 256ths, polled until idle (`wLenPolls`), against the
   sound step's idle account.
