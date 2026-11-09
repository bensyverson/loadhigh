# Per-line effects with raster bands

A raster declaration sets a register line by line: each band names a range of
lines and the value for it, which may index a table by line. Bands read
fields, so a frame counter makes them move. A scene will pick its bands with
the scene setting raster NAME (ruled, not yet built); until then this example
only declares the band.

```ldh
game Raster { target: dmg, edition: 1 }

var t: u8 = 0

raster water scroll.x {
  lines 0..96: 0
  lines 96..144: t
}

scene Play {
  every frame { t += 1 }
  wait press start
  goto Play
}

start Play
```

See also: drawing, hardware
