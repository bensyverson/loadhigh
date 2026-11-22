# Run, jump and land on solid tiles

An actor holds a `State` and a velocity; each frame `control` turns the held
buttons into velocity and `step` moves the actor against a `cell 8` map.

```ldh
game Jump { target: dmg, edition: 1 }
use std.platformer
sprite hero 16x16 (stand)
tiles ground (sky, block); tileprops ground { solid: [block] }
let HERO: platformer.Body = platformer.Body(accel: 0.25, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4, jump: -4, release: -1, coyote: 4, buffer: 4)
map level cell 8 legend { '.': sky, '#': block, '@': sky spawn Hero } """
{.*20}
.@{.*18}
{#*20}
"""
actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  body: platformer.State = platformer.State()
  every frame {
    platformer.control(&vel, &body, HERO)
    platformer.step(&self.pos, &vel, &body, HERO, level)
  }
}
scene Stage { map level; wait press start; goto Stage }
start Stage
```
