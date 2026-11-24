# Table entries for raster bands

`wave_at` and `bow_at` give one entry of a per-line scroll table; build the
table with `[for i in 0..N: entry]` and hand it to a `raster` band.

```ldh
game Road { target: dmg, edition: 1 }
use std.bands
let BOW: u8[144] = [for i in 0..144: bands.bow_at(i, 8) as! u8]
raster road scroll.x {
  lines 0..144: BOW[line]
}
scene Race { raster road; wait press start; goto Race }
start Race
```
