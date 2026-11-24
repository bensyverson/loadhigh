# Moves on a grid of cells, pushes and undo

Anything with a `cell` is `Gridded`. `push` moves it one cell and shoves a
`Pushable` ahead of it, `slide` animates the move, and `place` puts a mover
back for an undo.

```ldh
game Push { target: dmg, edition: 1 }
use std.grid { Gridded, Pushable, Cell }
sprite hero 16x16 (s); sprite crate 16x16 (c)
tiles room (floor, wall); tileprops room { solid: [wall] }
map yard cell 16 ram legend { '.': floor, '#': wall, '@': floor spawn Hero, 'c': floor spawn Crate } """
#@.c..#
"""
actor Crate: Gridded, Pushable 16x16 sprite crate { cell: Cell = Cell(x: 0, y: 0) }
actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 0, y: 0)
  on press right {
    let box = grid.push(self, Dir.right, yard)
    await grid.slide(self, Dir.right, 8, box)
  }
}
scene Level { map yard; wait press start; goto Level }
start Level
```
