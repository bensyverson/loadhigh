# Music made as the game runs

Parts hold a bar of notes in a scale; one `Clock` steps and a `Track` per
voice performs them over `std.sound`. `tone` turns a place in the key into
a semitone.

A clock's `tempo` is in 256ths of a tick a step, so a step lasts `tempo` / 256
ticks. Set it from the table: `clock.tempo = sequencer.TICKS[6]` is 120 beats a
minute, since `TICKS[i]` is 60 + 10 * i beats a minute for i from 0 to 12; a
tempo of 0 is also 120. `size` is the steps in a bar, 1 to 16; 0 means 16. `at` is
the step this tick played; `step` is the step being played, or the one begun
next once its last tick has passed.

Chaining is by hand: the program keeps one part per bar and hands the bar it is
in to `perform`, switching at the first tick of a bar, as the example does.

`put` writes a note, clamping the step to the bar, the place to the voice's top
and the length to 1 to 16 steps, and it ends any note that reaches the step. It
works those out with byte divisions, which the SM83 does in software, so an
edit tick that calls it costs tens of divisions. A direct write of a `Step`
skips the clamps and the ending, so it is only right for a value the program
has already checked. `ldh measure` shows your own edit tick's cost.

```ldh
game Chain { target: dmg, edition: 1 }
use std.sound
use std.sequencer

var bars: sequencer.Part[2]
var clock: sequencer.Clock = sequencer.Clock(size: 16, tempo: sequencer.TICKS[6])
var lead: sequencer.Track
var now: u8 = 0

proc play_on() {
  sequencer.step(&clock)
  if clock.fresh && clock.at == 0 { now = 1 - now }
  sequencer.perform(&lead, clock, sequencer.Key(), sequencer.Inst(), bars[now], .pulse1)
}

scene Play {
  voices pulse1
  sequencer.put(&bars[0], 16, .pulse1, 0, 0, 4)
  sequencer.put(&bars[1], 16, .pulse1, 0, 4, 4)
  sequencer.resume(&clock)
  every frame { play_on() }
  loop { yield }
}

start Play
```
