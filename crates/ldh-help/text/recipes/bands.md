# Test a raster effect line by line

scroll_x_at(line) gives the scroll a screen line was drawn with, so a band
is tested by its values. It reads the interpreter only: ldh test --on rom or
--on both reports a test that reads it skipped, since the ROM side does not
observe it yet.

```ldh
game Road { target: dmg, edition: 1 }
let CURVE: u8[144] = [for i in 0..144: 0]
var sky_x: u8 = 0
raster road scroll.x {
  lines 0..48: sky_x
  lines 48..144: CURVE[line]
}
scene Race { raster road; every frame { sky_x += 1 }; wait press start; goto Race }
start Race

test R1 "the road follows its table" in Race {
  tick 10
  expect scroll_x_at(120) == CURVE[120]
  expect scroll_x_at(60) == CURVE[60]
}
```

Run: ldh test road.ldh
Words: raster, scroll, scanline, band
See also: raster, tests
