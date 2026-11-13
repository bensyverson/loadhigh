# Push a crate on a grid, and undo the push

```ldh
game Push { target: dmg, edition: 1 }
use std.grid { Gridded, Pushable, Cell }
sprite hero 16x16 (s); sprite crate 16x16 (c)
tiles room (floor, wall); tileprops room { solid: [wall] }
map yard cell 16 ram legend { '.': floor, '#': wall, '@': floor spawn Hero, 'c': floor spawn Crate } """
#@.c..#
"""
record Move { from: Cell, box: Pushable? }; var undo: ring<Move, 32>
actor Crate: Gridded, Pushable 16x16 sprite crate { cell: Cell = Cell(x: 0, y: 0) }
actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 0, y: 0)
  on press right {
    let from = cell; let box = grid.push(self, Dir.right, yard)
    if cell != from { undo.push(Move(from: from, box: box)); await grid.slide(self, Dir.right, 8, box) }
  }
  on press b { let last = undo.pop(); if let m = last { grid.place(self, m.from)
    if let c = m.box { if let g = grid.at(c.cell) { grid.place(g, Cell(x: g.cell.x - 1, y: g.cell.y)) } } } }
}
scene Level { map yard; wait press start; goto Level }
start Level
```

Run: ldh run push.ldh --logic-ticks 60 --keys "RIGHT@5 -RIGHT@6 RIGHT@20 -RIGHT@21 B@40" --state
Words: genre, sokoban, crate, grid, undo
See also: actors, types
