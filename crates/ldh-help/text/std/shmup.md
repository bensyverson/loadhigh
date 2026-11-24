# Bullets, patterns, weapons and a shield

Bullets are `Projectile` actors in a pool. `fan`, `burst` and `aimed` fire
into it, `advance` moves them and drops the ones that leave the screen.

```ldh
game Shots { target: dmg, edition: 1 }
use std.shmup { Projectile }
actor Shot: Projectile 8x8 { vel: vel2 = (0, 0) }
pool shots: Shot[8] recycle
scene Stage {
  shmup.fan(shots, (80, 20), 64, 3, 12, 1.5)
  loop {
    shmup.advance(shots)
    yield
  }
}
start Stage
```
