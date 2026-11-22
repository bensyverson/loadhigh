# The DMG's I/O registers, each a u8 place

Every register Pan Docs names is a lowercase `u8` you can read and write
(`reg.scx`, `reg.lcdc`); `reg.ly` is read only. An `asm` block that touches
one lists it in `reads` or `writes`.

```ldh
game Registers { target: dmg, edition: 1 }
use std.hw.gb.reg
let ROAD: u8[144] = [for i in 0..144: 0]
asm proc present_road(tbl: u16 in hl) reads [ROAD] writes [reg.scx] {
  model { reg.scx = ROAD[line] }
  gb """
  ld a, [hl+]
  ldh [rSCX], a
  """
}
scene Play {
  center("REGISTERS", 8)
  wait press start
  goto Play
}
start Play
```
