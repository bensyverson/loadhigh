# Raster bands: a different scroll on each line

A band gives screen lines their own scroll, for road curves, water waves
and split screens. Declare it at the top level, then name it in each scene
that shows it, beside map and hud.

  raster road scroll.x {       a band named road that moves scroll.x
    lines 0..16: 0             lines 0 to 15 do not move
    lines 16..48: sky_x        one value for a stretch of lines
    lines 48..144: curve[line] a value per line, from a table
  }
  scene Race { raster road ... }   the scene shows the band

The targets are scroll.x and scroll.y. A value is a u8 and is worked out
each tick; a value per line is written into a 144-entry table once a tick
and copied to the screen line by line as it draws.

In a band, use line only as an index: curve[line], or sin((line +% t) << 3),
which reads the sine table. Inside the index, line may be added to, taken
from and masked: ROAD[row + (line as u16)] and WAVE[(line +% t) & 31] are
fine. Nothing may multiply, divide or take a remainder of line, and no fn
but sin may be called with it: put the sums in a table. Band values are
pure, like a fn: they read vars, fields and tables, and write nothing. A
line no band names keeps the scene's own scroll (camera).

A scene may show several bands. Two that move one target on the same line
are refused; on different lines they are fine. A band set inside an actor
is refused, since bands belong to scenes. A scroll.x band and a scroll.y
band may cover the same lines: both are written in that line's blank.

ldh budget prints each band's cost: an LYC split for a band that is one
value per stretch, or an HBlank table and its cost per line. A stretch of
lines costs by its kind: all values fixed, nothing a line; scroll.x by
line, 54 M-cycles; scroll.y by line, about 60; both by line, about 66 (the
last two estimated, not yet measured). A frame is 17,556 M-cycles. A test
reads the scroll a line was drawn with: expect scroll_x_at(120) == curve[120]
(show_at(line) is false on a blanked line; both run on the ROM too).

Four recipes, all without library code:
  wave      lines 96..144: WAVE[(line +% t) & 31] as! u8, t +%= 1 each tick
            (on scroll.y the same line is a wobble)
  parallax  one range for each layer, each a variable moved at its own
            speed: lines 16..48: far_x, lines 48..80: near_x. No per-line cost.
  split     a constant range holds part of the screen still while the
            camera scrolls the rest: lines 0..16: 0
  road      use std.racer (racer.SWAY and racer.ROLL, read at a u16 row plus
            (line as u16)), or BOW[(pick as u16) * 144 + (line as u16)]
            over tables built with std.bands' bow_at and [for i in 0..N: e]

Traps: a band nobody names does nothing; name it in the scene. Writing a
scroll register yourself (std.hw.gb.reg) fights the band schedule and warns.

```ldh
game Water { target: dmg, edition: 1 }

var t: u8 = 0

raster wave scroll.x {
  lines 0..64: 0
  lines 64..144: (sin((line +% t) << 3) * 4) as! u8
}

scene Lake {
  raster wave
  every frame { t +%= 1 }
  center("LAKE", 4)
  wait press start
  goto Lake
}

start Lake

test W1 "the top lines never move" in Lake {
  tick 10
  expect scroll_x_at(20) == 0
}
```

Codes: D-BAND-NOT-TABLE, D-RASTER-TARGET, D-RASTER-TARGET-TWICE, D-SCENE-SETTING-IN-ACTOR, W-RAW-REGISTER
See also: drawing, tests, hardware
