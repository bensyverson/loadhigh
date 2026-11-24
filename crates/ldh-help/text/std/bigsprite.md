# A big sprite: an actor whose picture is background tiles

An actor with no sprite of its own, whose `picture` is drawn on the
background over the map cells it stands on. It conforms to `Big` (a
`cell`, a size in cells, an `art` picture and a `shown` flag). `show`,
`hide`, `pose` and `move` draw and mend; the tasks `stride` (a move over
two ticks) and `vanish` (a row a tick) suit a picture too big for one
tick's writes; `covers`, `part` and `fits` ask where it stands. Its `Cell`
is `std.grid`'s, so import it from there.

Mending a cell is `repaint(level, x, y)`, which needs no tile type, so the
module works with any number of tilesets. Its map is `cell 16`, `ram` or
`edits`, and one the camera does not stream: the streamer would redraw a
column from the map and cut the picture.

A picture's tiles take 16 bytes each, in bank 1 or a switchable bank, never
ROM0. The module's procs cost WRAM only where something calls them, so an
import for `Big` alone costs none. `stride` and `vanish` take the map as
`level`: with two `ram` maps in a game, pass the one the calling scene shows
(its name, or `map`), since a `ram` map's shadow, a byte a cell (2,688 for
56 by 48), is memory only its own scene has. `ldh budget --wram` says how
far over WRAM a game is.

```ldh
game Lair { target: dmg, edition: 1 }
use std.grid { Cell }
use std.bigsprite { Big }
tiles crypt (rock, floor)
map lair cell 16 tiles crypt ram legend { '#': rock, '.': floor } """
##########
#........#
#........#
#........#
#........#
#........#
#........#
#........#
##########
"""
picture ogre_idle 48x48 from "assets/bg/ogre_idle.png"
actor Ogre: Big 48x48 {
  cell: Cell = Cell(x: 4, y: 1)
  wide: u8 = 3
  tall: u8 = 3
  art: picture = ogre_idle
  shown: bool = false
  loop {
    wait 90
    await bigsprite.stride(self, lair, Cell(x: 4, y: 2))
    wait 90
    await bigsprite.stride(self, lair, Cell(x: 4, y: 1))
  }
}
scene Hall {
  map lair
  let o = spawn Ogre(pos: (64, 16)) else { goto Hall }
  bigsprite.show(o)
  loop { yield }
}
start Hall
```
