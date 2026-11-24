# Where the camera goes: clamped, centered or trailing a target

Each fn returns a camera position and changes nothing; the program assigns
it to `camera`. `centered` puts a target mid-screen, `trailed` moves the
camera only as far as keeps the target inside a `Zone`, and both keep the
camera inside a map whose size the program passes in px (its cells times
its cell size).

```ldh
game Follow { target: dmg, edition: 1 }
use std.framing
var hero: v2 = (40, 60)
scene Field {
  loop {
    hero.x += 1
    camera = framing.centered(hero, (512, 256))
    yield
  }
}
start Field
```
