# Set and check one actor of a pool in a test

walkers[0] is a Walker?, none while its slot is empty: expect it is there,
then reach it with ?., which skips a set and reads none when it is not.

```ldh
game Walk { target: dmg, edition: 1 }
actor Walker 8x8 {
  squashed: bool = false
  every frame { if !squashed { pos.x += 1 } }
}
pool walkers: Walker[2]
scene Play { spawn Walker in walkers; loop { yield } }
start Play

test W1 "a squashed walker stays put" in Play {
  tick 1
  expect walkers[0] != none
  set walkers[0]?.pos = (64, 120)
  set walkers[0]?.squashed = true
  tick 2
  expect walkers[0]?.pos.x == 64
}
```

Run: ldh test walk.ldh
Words: slot, chain, optional, member
See also: tests, types
