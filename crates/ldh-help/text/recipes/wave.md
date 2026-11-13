# Make a raster wave in one scene

Declare the band at the top level; a scene shows it by naming it.

```ldh
game Wave { target: dmg, edition: 1 }
var t: u8 = 0
raster wave scroll.x {
  lines 0..144: (sin((line +% t) << 3) * 4) as! u8
}
scene Lake {
  raster wave
  every frame { t +%= 1 }
  center("WAVY", 8)
  wait press start
  goto Calm
}
scene Calm { clear(bg); center("STILL", 8); wait press start; goto Lake }
start Lake
```

Run: ldh run wave.ldh --logic-ticks 60 --shot wave.png
Words: raster, band, scanline, wobble
See also: raster
