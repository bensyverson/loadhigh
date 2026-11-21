# wait, until, race, par and every

A tick is one frame: one input sample and one run of the logic. A script
runs until it reaches a wait, and goes on from there in a later tick. Waits
may stand in any script, handler or task, never in a fn, a proc or a
cut body.

  wait 30                  30 ticks (half a second at 60 a second)
  wait until hp == 0       until the test holds; 0 ticks if it holds now
  wait press a             until A goes down (b, start, select, up, ...)
  wait release a           until A comes up
  yield                    one tick
  await t()                until the task t returns
  cut fade 16 { ... }      a screen change (ldh help scenes)

Run branches side by side:
  race { A } with { B }    ends when the first branch ends; the other stops
  par { A } with { B }     ends when every branch has ended
  ... finally { C }        C runs when the race or par ends either way;
                           it may not wait

Handlers start code from a trigger (ldh help events):
  every 60 { ... }         every 60 ticks, first 60 ticks after start
  every frame { ... }      every tick, from the owner's first
  when lives == 0 { ... }  each time the test turns from false to true
  on press a when ready    a when on another trigger is a plain test

Traps: a loop in a script must wait on every path, or the tick never ends.
A race branch that never waits ends the race at once. A handler that is
still waiting ignores its trigger; nothing is queued. wait 0 and every 0
are refused: write nothing, yield or every frame. wait n counts ticks with
an unsigned n. when c fires once at the start if c already holds.

```ldh
game Waiting { target: dmg, edition: 1 }

var seconds: u16 = 0

scene Play {
  every 60 { seconds += 1 }
  center("PRESS A", 8)
  race {
    wait press a
    center("THANKS ", 8)
  } with {
    wait 300
    center("TOO SLOW", 8)
  } finally {
    play_done()
  }
  wait until seconds >= 10
  goto Play
}

proc play_done() { text "DONE" at (8, 10) }

start Play
```

Codes: D-WAIT-ZERO, D-LOOP-WITHOUT-WAIT, D-RACE-BRANCH-NEVER-WAITS, D-FINALLY-EFFECT, D-CUT-BODY-WAITS, L-HANDLER-WAITS
See also: scripts, events, traps
