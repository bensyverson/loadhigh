# Per-line effects with raster bands

A raster declaration sets a register line by line: each band names a range of
lines and the value for it, which may index a table by line. Bands read
fields, so a frame counter makes them move. A scene shows a band by naming
it, raster NAME, beside map and hud; two bands that move one target on the
same line are refused. A test reads a line's scroll with scroll_x_at(line).

```ldh
game Raster { target: dmg, edition: 1 }

var t: u8 = 0

raster water scroll.x {
  lines 0..96: 0
  lines 96..144: t
}

scene Play {
  raster water
  every frame { t += 1 }
  wait press start
  goto Play
}

start Play
```

See also: drawing, hardware
