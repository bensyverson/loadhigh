# A pseudo-3D road: driving, view and rivals

`drive` and `travel` move the car along road segments, `look` frames the
view, and `show` places each `Rival` of a pool on the road. `place` is the
player's rank. `rammed` reports the rival the car ran into and changes
nothing; `bump` is the default answer, slowing the car.

```ldh
game Rank { target: dmg, edition: 1 }
use std.racer { Rival }
actor Other: Rival 8x8 {
  gap: px = 0
  lane: i8 = 0
  pace: fx = 2.5
}
pool others: Other[5]
fn rank() -> u8 {
  return racer.place(others)
}
scene Stage { wait press start; goto Stage }
start Stage
```
