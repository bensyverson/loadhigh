# Drawing on a canvas: marks, shapes, a flood fill and playful tools

A mark (`dab`, `box`, `put`, `spray`, `confetti`) is a proc that draws in
one call. A shape that can be large (`line`, `block`, `circle`, `flood`,
`bomb`) is a task: await it, and it draws `rate` pixels or rows a tick
while the game runs on. `put` clips coordinates that may fall off the
canvas; `wobble` shakes a `Pen` to make any tool erratic. For now
`ldh run --shot` draws a canvas blank: test its pixels with `ink_at`.

```ldh
game Sketch { target: dmg, edition: 1 }
use std.draw
canvas pad 64x48
scene Easel {
  blit(pad, 2, 1)
  draw.box(pad, 0, 0, 63, 47, 3)
  await draw.line(pad, 0, 0, 63, 47, 2, 16)
  await draw.flood(pad, 40, 10, 1, 4)
  loop { yield }
}
start Easel
```
