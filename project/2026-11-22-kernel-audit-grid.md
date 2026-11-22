# Kernel audit: std.grid

> **Ben's rulings (2026-11-22, session 83):** G1 (a): leave `push` as is and document the before/after idiom in its comment. The principle behind them: build what a game is likely to use, keep game rules (a response, a policy) out of the kernels or offered as a default built on a neutral part, and grow a kernel only when several games in its genre reach for the same thing, which rounds of agentic game design will show.

> **Applied (2026-11-22, leaf `PvAxmT`):** `push`'s comment in std/grid.ldh and 05's block (Revision 1467).

2026-11-22, leaf `q3mNuZ` (agent kern83). Part of the kernel audit; the principle, the model and the other kernels are in [the platformer's doc](2026-11-22-kernel-audit-platformer.md).

**Verdict:** std.grid is already general. Sokoban (crates, undo) and the RPG's overworld (plain walking, no crates) both use it, which is the range the ruling asks for. One small question, and the recommendation is to leave it.

## Questions for Ben

**G1. Should `push` say whether the mover moved?** It returns only the crate it shoved (`Pushable?`). Both games find out whether the mover moved by comparing its cell before and after (`examples/sokoban/sokoban.ldh` ▸ `step`, `examples/rpg/rpg.ldh` ▸ `Hero`), and so does each use below.
- (a) Leave it, and say the idiom in `push`'s comment.
- (b) `push` returns a record of both facts (`moved`, `shoved`).
- (c) Add `fn can_move(mover, dir, level) -> bool` beside it.
- **Recommend (a).** The idiom is one line, record equality is ruled (rulings ▸ Twelfth round 2), and (b) breaks both games for no new power. The comment is not made here: `grid.ldh` is tied byte for byte to 05's block, so it means editing both and re-freezing `fixtures/parse/design` on main (gotchas 2026-11-11), more than a trivial change in a worktree.

## What is already the caller's

- **What blocks.** The map's `tileprops` (`solid`), and which kinds are `Pushable` or `Blocking`, by the protocols a kind declares.
- **How a move looks.** `slide`'s ticks (8 for a crate push, 16 for the RPG's walk, 0 for none), facing frames (`face` sets only `flip`; the frames are the sprite's), sounds.
- **Undo.** The program keeps the history; `place` is the teleport it undoes with.
- **What a cell means.** The program reads its own properties and tile kinds (`tile_at` for Sokoban's targets; `ice` in the sophisticated use).
- **When to move.** Held keys, a queue, a script: the program calls `push` and `slide` when it likes, and chains them (an ice slide is a loop of them).

## What is baked in

| baked in | status |
|---|---|
| 16-px cells (`CELL_SHIFT`) | ruled (rulings ▸ Twelfth round 13, GG-5) |
| a push moves one `Pushable`, which cannot push another | Sokoban's rule; a game that shoves a row writes its own from `at`, `ahead`, `blocked` and `place` |
| a column off the map is solid, a row is not | ruled (GG-4) |
| four directions, linear slide | fine |

## Not proposed, and why

- **Chained pushes, diagonal moves, eased slides**: no game asks (rulings ▸ Ninety-first round 2).
- **Sokoban redeclares `ahead`** (`sokoban.ldh` ▸ `fn ahead`), the same as `grid.ahead`. That is the program's to tidy, not the kernel's; left alone here.

## Two uses

Both check clean (`cargo run -q -p ldh -- check FILE`) and their tests pass (`cargo run -q -p ldh -- test FILE`: 1 and 2 pass), on `wt/kern83` at 229002c0.

**Minimal: walking from cell to cell.** Nothing is `Pushable`, so `push` is a plain step.

```ldh
game Steps { target: dmg, edition: 1 }

use std.grid { Cell, Gridded }

sprite hero 16x16 (idle)
tiles t (floor, wall)
tileprops t { solid: [wall] }

map room cell 16 legend { '.': floor, '#': wall, '@': floor spawn Hero } """
##########
#........#
#..@.....#
#........#
#........#
#........#
#........#
#........#
##########
"""

actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 0, y: 0)
  loop {
    wait until held.left || held.right || held.up || held.down
    let d = if held.left { Dir.left } else if held.right { Dir.right } else if held.up { Dir.up } else { Dir.down }
    let from = cell
    grid.push(self, d, room)                 // nothing is Pushable, so this is a plain step
    if cell != from { await grid.slide(self, d, 8, none) } else { yield }
  }
}

scene Main {
  map room
  loop { yield }
}

start Main

test G1 "holding right walks cell by cell to the wall, and the wall stops it" in Main {
  hold right until Hero.cell == Cell(x: 8, y: 2) within 120
  tick 30
  expect Hero.cell == Cell(x: 8, y: 2)
  expect Hero.pos.x == 128
}
```

**Sophisticated: crates, a statue that blocks, ice, and undo.** Ice is the program's own tile property; the kernel's step is chained in a loop while the hero stands on it, and undo takes the moves back cell by cell.

```ldh
game Glacier { target: dmg, edition: 1 }

use std.grid { Cell, Gridded, Pushable, Blocking }

sprite hero 16x16 (idle)
sprite crate 16x16 (box)
sprite statue 16x16 (stone)
tiles t (floor, wall, ice)
tileprops t { solid: [wall], ice: [ice] }
sfx bump_sfx

// Ice is the program's own property: on it the hero keeps going until something stops it.
map room cell 16 legend {
  '.': floor, '#': wall, '_': ice, '@': floor spawn Hero, 'c': floor spawn Crate in crates,
  's': floor spawn Statue,
} """
##########
#........#
#.@.c____#
#....__s_#
#....____#
#........#
#........#
#........#
##########
"""

record Move { from: Cell, dir: Dir, pushed: bool }

actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 0, y: 0)
  loop {
    wait until held.left || held.right || held.up || held.down
    let d = if held.left { Dir.left } else if held.right { Dir.right } else if held.up { Dir.up } else { Dir.down }
    grid.face(self, d)
    await glide(self, d)
  }
}
actor Crate: Gridded, Pushable 16x16 sprite crate { cell: Cell = Cell(x: 0, y: 0) }
pool crates: Crate[4]
actor Statue: Gridded, Blocking 16x16 sprite statue { cell: Cell = Cell(x: 0, y: 0) }

// One move, then more while the hero stands on ice: the kernel's step, composed in a loop.
task glide(h: Hero, d: Dir) {
  var first = true
  loop {
    let from = h.cell
    let shoved = grid.push(h, d, Room.map)
    if h.cell == from {                      // blocked: the program decides what that sounds like
      if first { play bump_sfx }
      return
    }
    Room.history.push(Move(from: from, dir: d, pushed: shoved != none))
    await grid.slide(h, d, if first { 8 } else { 4 }, shoved)   // ice is quicker
    first = false
    if !props_at(Room.map, h.cell.x as i16, h.cell.y as i16).ice { return }
  }
}

proc undo() {                                // one cell back; a glide undoes cell by cell
  let m = Room.history.pop() else { return }
  let one = grid.ahead(m.from, m.dir)
  if m.pushed {
    if let c = grid.at(grid.ahead(one, m.dir)) { grid.place(c, one) }
  }
  if Hero.alive { grid.place(Hero, m.from) }
}

scene Room {
  map room
  history: ring<Move, 64>
  on press b { undo() }
  loop { yield }
}

start Room

test I1 "a step onto ice slides the hero on to the statue" in Room {
  tick 1
  hold down until Hero.cell == Cell(x: 2, y: 3) within 20
  release down
  tick 20
  hold right until Hero.cell.x == 5 within 80
  release right
  tick 30
  expect Hero.cell == Cell(x: 6, y: 3)
}

test I2 "a crate shoved onto ice moves one cell, and B takes the push back" in Room {
  tick 1
  hold right until Hero.cell == Cell(x: 3, y: 2) within 20
  release right
  tick 20
  press right
  tick 12
  expect any(crates, it.cell == Cell(x: 5, y: 2))
  press b
  tick 2
  expect any(crates, it.cell == Cell(x: 4, y: 2))
}
```
