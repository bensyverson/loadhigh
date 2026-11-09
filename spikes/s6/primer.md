# LoadHigh primer, edition 4

```ldh
game Garden { target: dmg, edition: 1 }

sprite hero 8x8 (stand, walk1, walk2) { walk: [walk1, walk2] every 8 }
sprite slime 8x8 (s1)
tiles garden (grass, wall, seed)
tileprops garden { solid: [wall], pickup: [seed] }
sfx chime bump
var best: u8 = 0

map field cell 8 ram legend {
  '.': grass, '#': wall, 's': seed,
  '@': grass spawn Hero, 'm': grass spawn Slime in slimes,
} """
{#*10}
#@.s...sm#
#........#
{#*10}
"""

fn tile(v: px) -> i16 { return v as i16 / 8 }
fn blocked(p: v2) -> bool {
  return props_at(field, tile(p.x), tile(p.y)).solid || props_at(field, tile(p.x + 7), tile(p.y + 7)).solid
}

actor Hero 8x8 hitbox 6x6 sprite hero {
  on hit Slime { play bump; goto Title }
  every frame {
    var d: vel2 = (0, 0)
    if held.left { d.x = -1.5 } else if held.right { d.x = 1.5 }
    if held.up { d.y = -1.5 } else if held.down { d.y = 1.5 }
    if !blocked(pos + d) { pos += d }
    if d.x != 0 { anim walk } else { anim none; frame = stand }
    let x = tile(pos.x + 4)
    let y = tile(pos.y + 4)
    if props_at(field, x, y).pickup {
      settile(field, x, y, garden.grass)
      play chime
      Play.got += 1
    }
  }
}

actor Slime 8x8 sprite slime {
  step: fx = 1
  every frame { if !blocked(pos + Dir.left) { pos.x -= step } }
}
pool slimes: Slime[4]

scene Play {
  map field
  hud top 1
  got: u8 = 0
  if let s = spawn Slime(pos: (64, 16)) in slimes { s.step = 0.5 }
  wait until got == 2
  cut fade 16 { best = max(best, got); goto Title }
}

scene Title {
  clear(bg)
  center("GARDEN", 6)
  center("BEST {best}", 8)
  wait press start
  cut { clear(bg); goto Play }
}

start Title
```

## Rules

- Newline ends a statement, ; joins two; // comments; } else { on one line. && || ! short-circuit (not and/or); if c { a } else { b } is the conditional. Names you declare (tiles, tileprops keys, sfx) are yours; on, hud, messages, text, start, none are reserved.
- u8 i8 u16 i16 u32 i32 bool; fx is fixed 8.8, px 16.8, v2 a px pair, vel2 an fx pair; Dir up down left right is a unit v2. px ± fx is px. An untyped integer local is u8. u8 - u8 is i16 and u8 * u8 u16; narrow by as u8 (checked) or as! u8 (wraps): max(0, hp - d) as u8. x op= e keeps x's type. Integers meet fx as (x as fx), px as (x as px). min max clamp abs sign; rand(a, b) includes b.
- enum E { a, b }: E.a, or .a where E is expected (let e: E = .a); record R { x: u8 = 0 } built R(x: 1); union U { Hit(d: u8), Miss } takes match u { .Hit(d) => f(d), .Miss => {} } or u is .Miss; bare pattern names bind. Arrays: var a: u8[3] = [1, 2, 3]; a[i]; for i in 0..3 or 0..=2; for (i, x) in a.
- fn is pure; proc writes, never waits; task waits, called with await; all top-level. Call procs and rand as a statement or a whole right side. In fn and proc, while needs max N; script and task loops wait on every path or have max N. inout v: T, passed &v or &pos.x, lets a proc write it.
- Actors and scenes hold fields, then handlers, then a script; scenes also settings, and their fields reset each start. Top-level var persists across scenes. Built in: pos frame (stand, or hero.stand outside) flip visible anim self.
- spawn K(x: 1) sets fields; spawn K in ks may fail: if let k = spawn K in ks { } narrows K?, let k = spawn K in ks else { goto S } makes it K; bare, it does nothing when full. A kind with no pool is single: read or write K.x inside if K.alive { } or in the same scene or actor, after spawn K. Spawns and freed slots act next tick. kill, kill k, for k in ks, ks.count. A kind with any kill is killable: hold one across a wait only as K?.
- At most 40 objects, 10 per line; 8x8 is 1, 16x16 is 2. Draw still art as tiles.
- on press a (b start select up down left right), on release a, on hit K as k (on first overlap), every N, when c (turns true), on Ev for emit Ev; when c guards any. Busy handlers ignore triggers. held.a pressed.a released.a.
- wait N (ticks are frames), yield, await t(), race or par { } with { }, suspend others { }, cut { }, in any script or handler.
- goto S ends the scene and its actors but leaves the picture. The first tick draws free; others write under about 170 screen bytes, so redraw in cut.
- Screen: 20 by 18 tiles. text "HP {hp:3}" at (col, row); clear(bg), clear(fixed). A legend spawn sits at its cell's top-left. settile needs a ram map. animtiles a (f1, f2) every N animates tile f1.
