# wait, until, race, par and every

A tick is one frame. wait N waits N ticks; wait press a waits for a press;
wait until c waits for a condition. race ends when its first branch ends and
par when all have; every N runs a handler every N ticks.

```ldh
game Waiting { target: dmg, edition: 1 }

var seconds: u16 = 0

scene Play {
  every 60 { seconds += 1 }
  center("PRESS A", 8)
  race {
    wait press a
  } with {
    wait 300
  }
  wait until seconds >= 5
  goto Play
}

start Play
```

Codes: D-LOOP-WITHOUT-WAIT, D-RACE-BRANCH-NEVER-WAITS
See also: scripts
