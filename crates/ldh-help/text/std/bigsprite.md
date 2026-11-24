# A big sprite: an actor whose picture is background tiles

An actor with no sprite of its own, whose `picture` is drawn on the
background over the map cells it stands on. It conforms to `Big` (a
`cell`, a size in cells, an `art` picture and a `shown` flag). `show`,
`hide`, `pose` and `move` draw and mend; the tasks `stride` (a move over
two ticks) and `vanish` (a row a tick) suit a picture too big for one
tick's writes; `covers`, `part` and `fits` ask where it stands. The module
declares its own `Cell`, so import it from here, not from `std.grid`.

For now, two limits. `ldh check` reports two D-CHECKER-GAP at the module's
`mend` (it cannot type `tile_at` and `settile` through a `map` parameter
of a used module), so a program that uses it does not check, and `ldh run`
refuses it; the module's source runs on the interpreter when pasted into
the program. And `ldh build` is unsupported for it (a use of `self`).

```ldh
game Lair { target: dmg, edition: 1 }
use std.bigsprite { Big, Cell }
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
