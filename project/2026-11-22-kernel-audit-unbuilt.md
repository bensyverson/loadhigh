# Kernel audit: the unbuilt std.topdown, std.battle and std.blocks

> **Ben's rulings (2026-11-22, session 83):** T1 (b): amend std.topdown's sketch now (drop `talk` and `props`); B1 (b): retire std.battle, the RPG's code the reference; K1 (b): amend std.blocks's sketch. The principle behind them: build what a game is likely to use, keep game rules (a response, a policy) out of the kernels or offered as a default built on a neutral part, and grow a kernel only when several games in its genre reach for the same thing, which rounds of agentic game design will show.

> **Applied (2026-11-22, leaf `PvAxmT`):** 05 ▸ `std.topdown`, `std.shmup`, `std.blocks` (Revision 1470); `std.battle` is out of `ldh_std::UNEMBEDDED`, so `use std.battle` is D-UNKNOWN-NAME (03 Revision 1473).

2026-11-22, leaf `q3mNuZ` (agent kern83). Part of the kernel audit; the principle, the model and the other kernels are in [the platformer's doc](2026-11-22-kernel-audit-platformer.md). The three have only sketches in [05-runtime-kernels.md](design/05-runtime-kernels.md) ▸ `std.topdown`, `std.shmup`, `std.battle`, `std.blocks`; designing their bodies is parked ([backlog](backlog.md) ▸ 2026-11-13, rulings ▸ Seventy-second round 1), and topdown is held out of edition 1 (rulings ▸ Twelfth round 21). Nothing here un-parks them: the questions are what each sketch should say, so whoever designs one starts from the principle.

**Verdict:** each sketch bakes in one game's rules (topdown's `talk`, battle's damage formula, blocks' seven-piece bag), and each sketch's mechanism can already be written from what exists, as the uses below show. So each should shrink before it is built.

## Questions for Ben

**T1. What should std.topdown hold?** 05 sketches `move(&pos, level, props)` for 8- or 4-way moves, facing, a `Talkable` protocol, `talk(npc)` (a task that faces the NPC, suspends everything else and runs the dialog), room changes as `cut fade 16 { goto Room2 }`, and `interact_target`. Today, free movement composes from std.platformer's `move_x` and `move_y` with no gravity (the minimal use), and grid movement, facing and "who is in front of me" compose from std.grid (the sophisticated use; the RPG's overworld does the same). `talk` is screens and words, the program's by the ruling; the `props` parameter is the one PG-1 and GG-1 removed elsewhere.
- (a) Build it as sketched when its game un-parks.
- (b) Amend the sketch now: drop `talk` and `props`; std.topdown holds only what platformer and grid do not (if anything is left once its game is written).
- (c) No std.topdown: move the box-against-map moves out of std.platformer into a module both call, with the hitbox as its own record apart from `Body`. The minimal use shows why: to move a box it must pass a `Body` of nine zeros, and only on `cell 8` maps.
- **Recommend (b) now, and choose between its own module and (c) when the game un-parks.**

**B1. Should std.battle stay in the design?** 05 sketches `turn_order(&order, fighters)` (a stable sort on speed into a caller's `Fighter[5]`) and `damage(atk, def)`, "the spec's formula". The RPG (`examples/rpg/rpg.ldh` ▸ `build_order`, `act`, `round`) wrote both itself, over its own `Fighter` union of party and foe indexes, which the sketch's types would not fit; the formula is one game's rule; and a sort general over sizes and keys needs an array generic over its size or a function value, neither in edition 1.
- (a) Keep the sketch for later.
- (b) Retire std.battle from 05 and the coverage table, with the RPG's code as the reference; un-park when a second turn-based game wants the same pieces.
- **Recommend (b).**

**K1. What should std.blocks hold?** 05 sketches a `Playfield` over a `ram double` map with `set` and `commit`, a "bag7" random stream, and DAS/ARR (held-key repeat) counters as a `State`. The map already is the playfield: `settile` and `tile_at` on a `ram double` map, with the double buffer's flip in 04 §7 (the minimal use). A bag of n kinds and held-key repeat are general, not blocks', and each is a dozen lines (the sophisticated use).
- (a) Build it as sketched when its game un-parks.
- (b) Amend the sketch now: std.blocks holds only what the map and the language cannot do (whatever `commit` must be, if it is not the language's), the bag is a bag of n, and key repeat goes where any game can reach it once a second game asks.
- (c) Retire it, as B1.
- **Recommend (b).**

## Two uses each

All six check clean (`cargo run -q -p ldh -- check FILE`) on `wt/kern83` at 229002c0, and their tests pass (`cargo run -q -p ldh -- test FILE`), except the RPG, which is cited rather than copied.

### std.topdown

**Minimal: free 8-way walking**, std.platformer's two axis moves with the program setting the velocity (2 tests pass).

```ldh
game Wander { target: dmg, edition: 1 }

use std.platformer

sprite hero 16x16 (idle)
tiles t (grass, rock)
tileprops t { solid: [rock] }

map field cell 8 legend { '.': grass, '#': rock, '@': grass spawn Hero } """
{#*20}
#{.*18}#
#{.*18}#
#..@{.*15}#
#{.*18}#
#{.*7}####{.*7}#
#{.*7}####{.*7}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
#{.*18}#
{#*20}
"""

// Free 8-way movement with no gravity: the platformer's two axis moves, with the program
// setting the velocity from the pad. Only the box's size is read from the Body.
let BOX = platformer.Body(accel: 0, decel: 0, max_x: 0, gravity: 0, max_fall: 0, jump: 0, release: 0, coyote: 0, buffer: 0)

actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  every frame {
    vel = (((held.right as i8) - (held.left as i8)) as fx, ((held.down as i8) - (held.up as i8)) as fx)
    platformer.move_x(&self.pos, &vel, BOX, field)
    platformer.move_y(&self.pos, &vel, BOX, field)
  }
}

scene Main {
  map field
  loop { yield }
}

start Main

test T1 "the rock stops the hero walking down onto it" in Main {
  hold right until Hero.pos.x >= 60 within 60
  release right
  hold down until Hero.pos.y >= 24 within 2
  tick 20
  expect Hero.pos.y == 24
  release down
}

test T2 "away from the rock, holding down walks down" in Main {
  hold down until Hero.pos.y >= 60 within 60
  release down
  expect Hero.pos.x == 24
}
```

**Sophisticated: a village on the grid with someone to talk to**, facing, the cell in front, and a talk that stops the world, all written from std.grid (1 test passes).

```ldh
game Village { target: dmg, edition: 1 }

use std.grid { Cell, Gridded, Blocking }

sprite hero 16x16 (down, up, side)
sprite elder 16x16 (idle)
tiles t (floor, wall, door)
tileprops t { solid: [wall] }

map house cell 16 legend { '.': floor, '#': wall, 'D': door, '@': floor spawn Hero, 'e': floor spawn Elder } """
##########
#........#
#..@..e..#
#........#
#........#
#........#
#........#
#........#
####D#####
"""

// What std.topdown's sketch put in a kernel, written by the program from std.grid's parts:
// facing, the cell in front, who stands there, and what talking to them shows.
protocol Talker { cell: Cell, words: text }

actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 0, y: 0)
  facing: Dir = .down
  loop {
    wait until held.left || held.right || held.up || held.down || pressed.a
    if pressed.a {
      await talk_ahead(self)
    } else {
      let d = if held.left { Dir.left } else if held.right { Dir.right } else if held.up { Dir.up } else { Dir.down }
      turn(self, d)
      let from = cell
      grid.push(self, d, House.map)
      if cell != from { await grid.slide(self, d, 16, none) } else { yield }
      if tile_at(House.map, cell.x as i16, cell.y as i16) == t.door { House.left = true }
    }
  }
}
actor Elder: Gridded, Blocking, Talker 16x16 sprite elder {
  cell: Cell = Cell(x: 0, y: 0)
  words: text = "The well is north."
}

proc turn(h: Hero, d: Dir) {
  h.facing = d
  grid.face(h, d)
  h.frame = if d == .up { hero.up } else if d == .down { hero.down } else { hero.side }
}

fn talker_at(c: Cell) -> Talker? {           // the first Talker on c: the program's own walk
  for k in Talker {
    if k.cell == c { return k }
  }
  return none
}

task talk_ahead(h: Hero) {
  let n = talker_at(grid.ahead(h.cell, h.facing)) else { return }
  let said = n.words
  suspend others {                           // the program's rule: the world stops while one talks
    await say said
  }
}

scene House {
  map house
  hud bottom 4
  left: bool = false
  wait until left
  cut fade 16 { goto House }                 // a room change is a scene change
}

start House

test V1 "walking right stops beside the elder, who blocks the way" in House {
  tick 1
  hold right until Hero.cell == Cell(x: 5, y: 2) within 60
  tick 40                                    // still holding right: the elder blocks
  expect Hero.cell == Cell(x: 5, y: 2)
  release right
}
```

### std.battle

**Minimal: turn order and damage**, written in the program (1 test passes).

```ldh
game Duel { target: dmg, edition: 1 }

// What 05 sketched as std.battle (turn_order, damage), written in the program: each is a
// few lines over the program's own fighters, and the formula is this game's rule.
record Fighter { hp: u8, atk: u8, def: u8, spd: u8 }

var fighters: Fighter[3] = [
  Fighter(hp: 30, atk: 8, def: 3, spd: 5),
  Fighter(hp: 20, atk: 6, def: 2, spd: 9),
  Fighter(hp: 40, atk: 9, def: 5, spd: 2),
]
var order: u8[3] = [0, 1, 2]

proc turn_order() {                          // a stable insertion sort on spd, fastest first
  var k: u8 = 1
  while k < 3 max 3 {
    let cur = order[k]
    var j = k
    while j > 0 && fighters[order[j - 1]].spd < fighters[cur].spd max 3 {
      order[j] = order[j - 1]
      j -= 1
    }
    order[j] = cur
    k += 1
  }
}

fn damage(atk: u8, def: u8) -> u8 { return max((atk as i16) - (def as i16), 1) as u8 }

scene Fight {
  turn_order()
  loop { yield }
}

start Fight

test D1 "the fastest acts first, and damage is at least 1" in Fight {
  tick 1
  expect order[0] == 1 && order[1] == 0 && order[2] == 2
  expect damage(2, 9) == 1
}
```

**Sophisticated: the RPG's battles**, `examples/rpg/rpg.ldh` ▸ `speed`, `build_order`, `choose`, `act`, `enemy_attack`, `round` and `victory`: turn order over a union of party and foe indexes, items and level-ups, which checks clean as of 229002c0. Not copied here, since agent `rpg83` is changing it.

### std.blocks

**Minimal: a block that falls and stacks**, on the map alone (1 test passes).

```ldh
game Drop { target: dmg, edition: 1 }

// What 05 sketched as std.blocks' Playfield, done with the map itself: the well is a `ram`
// map, settile writes a cell and tile_at reads one.
tiles t (empty, wall, block)
tileprops t { solid: [wall, block] }

map well cell 8 ram legend { '.': empty, '|': wall } """
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
{|*12}{.*8}
"""

var x: i16 = 5
var y: i16 = 0
var landed: u8 = 0

fn free(cx: i16, cy: i16) -> bool { return tile_at(well, cx, cy) == t.empty }

scene Play {
  map well
  every 8 {                                  // one cell down every 8 ticks; land on what is below
    if free(x, y + 1) {
      settile(well, x as u8, y as u8, t.empty)
      y += 1
      settile(well, x as u8, y as u8, t.block)
    } else {
      landed += 1
      x = 5
      y = 0
      settile(well, x as u8, y as u8, t.block)
    }
  }
  on press left { if free(x - 1, y) { move_to(x - 1) } }
  on press right { if free(x + 1, y) { move_to(x + 1) } }
  settile(well, x as u8, y as u8, t.block)
  loop { yield }
}

proc move_to(nx: i16) {
  settile(well, x as u8, y as u8, t.empty)
  x = nx
  settile(well, x as u8, y as u8, t.block)
}

start Play

test K1 "a block falls to the floor and the next starts at the top" in Play {
  tick 8 * 17 + 4
  expect landed == 1
  expect tile_at(well, 5, 16) == t.block
}
```

**Sophisticated: row clears on a double map, a bag of n kinds from the program's own random stream, and held-key repeat** (2 tests pass).

```ldh
game Rows { target: dmg, edition: 1 }

// The three pieces 05 sketched for std.blocks, each written by the program: a row clear on a
// `double` map, a bag of n kinds dealt from the program's own rng stream, and held-key repeat.
tiles t (empty, wall, red, blue, green)

map well cell 8 ram double legend { '.': empty, '|': wall } """
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
|{.*10}|{.*8}
{|*12}{.*8}
"""

rng deal seeded 7                            // the bag's own stream, apart from any other draw

let KINDS: u8 = 3
var bag: u8[3] = [0, 1, 2]
var dealt: u8 = 3                            // all dealt: shuffle before the next
var hold_ticks: u8 = 0                       // ticks left or right has been held
let DELAY: u8 = 12                           // ticks before a held key repeats (DAS)
let EVERY: u8 = 3                            // ticks between repeats after that (ARR)

proc next_kind() -> u8 {                     // a bag of KINDS: every kind once, in a shuffled order
  if dealt == KINDS {
    var i: u8 = KINDS - 1
    while i > 0 max 2 {                      // Fisher-Yates over the program's stream
      let j = deal.rand(0, i)
      let s = bag[i]
      bag[i] = bag[j]
      bag[j] = s
      i -= 1
    }
    dealt = 0
  }
  let k = bag[dealt]
  dealt += 1
  return k
}

fn repeat_now(held_for: u8) -> bool {        // the first tick, then after DELAY every EVERY
  return held_for == 1 || (held_for > DELAY && (held_for - DELAY) % EVERY == 0)
}

fn full(r: u8) -> bool {
  for c in 1..11 {
    if tile_at(well, c as i16, r as i16) == t.empty { return false }
  }
  return true
}

proc clear_row(r: u8) {                      // every row above moves down one: about 170 writes,
  var y = r                                  // shown at once by the double map's flip
  while y > 0 max 17 {
    for c in 1..11 { settile(well, c, y, tile_at(well, c as i16, (y as i16) - 1)) }
    y -= 1
  }
  for c in 1..11 { settile(well, c, 0, t.empty) }
}

scene Play {
  map well
  every frame {
    if held.left || held.right { hold_ticks +|= 1 } else { hold_ticks = 0 }
    for r in 0..17 {
      if full(r) { clear_row(r) }
    }
  }
  loop { yield }
}

start Play

test R1 "a bag deals each kind once before any repeats" in Play {
  tick 1
  let a = next_kind()
  let b = next_kind()
  let c = next_kind()
  expect a != b && b != c && a != c
}

test R2 "a held key repeats on its first tick, then after the delay every third tick" in Play {
  tick 1
  expect repeat_now(1) && !repeat_now(2) && !repeat_now(12) && repeat_now(15) && !repeat_now(16)
}
```
