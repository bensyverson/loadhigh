# Wipes: pattern tables for a `show` band, and the pace of a veil

A wipe blanks screen lines from a `show` band: `raster NAME show { lines
A..B: PATTERN[line >> 3] >= veil }`. The veil is a `u8` the program owns,
0 open and 255 shut; each pattern (`ROLL`, `SHUTTER`, `SCATTER`, and
`BLINDS` by line within a tile row) is the veil value at which a line goes
blank. The program moves the veil in its own loop, and `pace(over)` is the
step that shuts or opens it in `over` ticks. The module is data and one
`fn`: a task cannot take `inout`, so the loop is yours. For now a `show`
band runs on the interpreter only, so `ldh build` of a game that uses one
says unsupported (the cartridge does not lower it yet): use `ldh run`.

```ldh
game Fade { target: dmg, edition: 1 }
use std.wipes
tiles ground (floor, wall)
map room cell 8 legend { '.': floor, '#': wall } """
{#*20}
#..................#
#..................#
{#*20}
"""
var veil: u8 = 255
raster curtain show {
  lines 8..144: wipes.SHUTTER[line >> 3] >= veil
}
scene Floor {
  map room
  raster curtain
  while veil > wipes.OPEN max 1 {
    veil -|= wipes.pace(32)
    yield
  }
  loop { yield }
}
start Floor
```
