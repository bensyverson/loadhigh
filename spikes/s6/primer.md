# LoadHigh primer (edition 1)

LoadHigh makes Game Boy games: typed state plus scripts that wait across ticks. A tick is one frame.

```ldh
game Garden { target: dmg, edition: 1 }

sprite hero 16x16 (stand, walk1, walk2) { walk: [walk1, walk2] every 8 }
sprite slime 16x16 (s1)
tiles garden (grass, wall, seed, pond, pond2)
tileprops garden { solid: [wall, pond], pickup: [seed] }
animtiles ripple (pond, pond2) every 20
sfx pick ouch

map field cell 8 ram legend {
  '.': grass, '#': wall, 's': seed, '~': pond,
  '@': grass spawn Hero, 'm': grass spawn Slime in slimes,
} """
{#*20}
#@..s..~~..m..s....#
{#*20}
"""

let SPEED: fx = 1.5
var lives: u8 = 3

fn cell(v: px) -> i16 { return (v as i16 + 8) / 8 }
fn blocked(p: v2) -> bool { return props_at(field, cell(p.x), cell(p.y)).solid }

task blink(h: Hero) { repeat 8 { h.visible = !h.visible; wait 4 } }

actor Hero 16x16 hitbox 12x12 sprite hero {
  on hit Slime {
    lives -= 1
    play ouch
    if lives == 0 { goto Title }
    await blink(self)
  }
  every frame {
    var d: vel2 = (0, 0)
    if held.left { d.x = -SPEED } else if held.right { d.x = SPEED }
    if !blocked(pos + d) { pos += d }
    if d.x != 0 { anim walk } else { anim none }
    let x = cell(pos.x)
    let y = cell(pos.y)
    if props_at(Play.map, x, y).pickup {
      settile(Play.map, x, y, garden.grass)
      Play.got += 1
      text "SEEDS {Play.got}" at (0, 0)
      play pick
    }
  }
}

actor Slime 16x16 sprite slime {
  dir: Dir = Dir.left
  every 30 {
    let r = rand(0, 3)
    dir = r as Dir
  }
  every frame { if !blocked(pos + dir) { pos += dir } }
}
pool slimes: Slime[4]

scene Play {
  map field
  hud top 1
  got: u8 = 0
  on press start { suspend others { wait press start } }
  race { wait until got == 2 } with { wait 1800 }
  cut fade 16 { goto Title }
}

scene Title {
  center("GARDEN", 6)
  wait press start
  lives = 3
  goto Play
}

start Title
```

## Rules

- Syntax: braces; a newline ends a statement; } else { stays on one line. Logic is && || ! (not and, or); the conditional is if c { a } else { b }; labels use a colon.
- Numbers: fx is 8.8 fixed point for speeds, px 16.8 for positions; v2 is (px, px), vel2 (fx, fx); Dir is a unit v2. u8 - u8 is i16 and u8 * u8 is u16, so narrow with as u8 (checked) or as! u8 (wraps): max(0, hp - d) as u8. A u8 or wider meets fx only as (x as fx).
- Data: enum E { a, b } (E.a), record R { x: u8 = 0 } (R(x: 1)), union U { Hit(d: u8), Miss } with an exhaustive match.
- fn is pure; proc writes and never waits; task waits and is called with await. Call a proc, rand too, as a statement or a whole right side, never inside an expression. In fn and proc a while needs max N and loop is banned; in scripts every loop path must wait. A proc writes a caller's value through inout v: T, called f(&v); actors pass by reference.
- Actors: fields, then handlers, then the script. Built in: pos frame flip visible anim self. A kind without a pool is single: read K.x only inside if K.alive { } or after spawn K in that script. spawn K(x: 1) in pool may fail; let s = spawn K() in pool else { return }. kill, kill s, for s in pool, pool.count. An actor of a killable kind held across a wait must be K?, narrowed after it: if let s = r { }.
- Handlers: on press a (b start select up down left right), on release a, on hit K as k, every frame, every N, when c (as c turns true), on Ev(x) for emit Ev(1); any trigger takes a when guard. A running handler ignores its trigger. Input: held.a pressed.a released.a.
- Waits: wait N, wait until c, wait press a, yield, await t(), race or par { } with { }, suspend others { }, cut { }, cut fade N { }.
- Scenes: settings, then fields (reset each start), handlers, script. goto S ends the scene and its actors; var persists.
- The screen is 20 by 18 tiles. text at (col, row), center(t, row), clear(fixed). settile needs a ram map; tile_at(m, x, y) == set.kind. Place only an animtiles base. A tick writes at most about 170 screen bytes; more needs cut.
