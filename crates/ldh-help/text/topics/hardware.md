# Budgets, registers and asm

What checks also fits the machine; ldh budget shows how close you are.

  ldh budget               the built ROM's bytes, and its RAM
  ldh budget --rom         ROM by bank and by class (code, tables, tiles,
                           text, maps), and each bank switch's cost
  ldh budget --wram        RAM: 8,192 bytes for vars, scene fields, pools
  ldh measure              the real cycle figure, from a run of the ROM;
                           for a tick over the frame, its costliest
                           routines, which the inliner hides from the source
  ldh run --on rom --shot  the screen the ROM shows, a canvas included
Not built yet: --oam (40 sprite objects on screen, 10 on one line),
--writes (170 bytes of background writes a tick; a write costs its
length + 5, and a tick 8 more), --vram (tile memory), and --cycles (an
upper bound on a tick's time, against the frame with a 60% headroom line).

Bytes are not the whole cost. Data (a table, a tile, a write of n bytes) costs
its bytes; code costs time, and a construct made of code can cost far more
time than its size shows. A text template's hole re-runs the typer each time
the text is drawn, so a row of holes can take about a fifth of a frame (a
frame is 17,556 M-cycles), not nothing. That is estimated, not yet measured:
ldh measure gives your own figure.

A shift by a variable count runs one bit a pass, a loop of up to the width:
for a hot read, a byte table indexed (row << 4) | col beat (ROWS[row] >> col)
& 1 by about 15% of a raycaster's cast.

A budget over its limit fails ldh budget (exit 1), except the cycle bound:
only ldh measure can show a tick that overran, as the warning W-TICK-OVERRAN.

The cartridge header's title is the game's name uppercased and cut at 15,
or what title: says, written as written: at most 15 characters of printable
ASCII (D-TITLE). It names no file and ties no save.
  game Quest { target: dmg, edition: 1, title: "Quest II" }

The Game Boy's registers are there when you need them. Say so at the top
of the file, and the build for another target fails there, cleanly:
  use std.hw.gb.reg
  reg.scx = 4              a u8 you can read and write
Each DMG register Pan Docs names is there in lowercase (reg.lcdc, reg.ly,
reg.bgp, reg.nr52); the interrupt flag IF is reg.iflag. reg.ly is
read-only (the LCD sets it), and any write to reg.div sets it to 0.
Writing one outside a raster band or asm warns: the runtime may write it
too. For scroll per line, declare a band (ldh help raster); for palettes,
bg.pal (ldh help palettes).

asm is for the hot one percent. An asm proc or asm fn lists what it reads
and writes, a model the interpreter runs, and a raw body per target; the
oracle checks the body against the model.

Traps: an asm body may not wait or spawn, and a symbol it touches but did
not declare is refused. A raw scroll write and a band can fight over one
register: declare a band instead.

```ldh
game Hardware { target: dmg, edition: 1 }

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
  center("HARDWARE", 8)
  wait press start
  goto Play
}

start Play
```

Codes: D-WRAM-OVERFLOW, D-ROM-OVERFLOW, D-WRITES-EXCEED-BUDGET, D-ASM-UNDECLARED-ACCESS, D-ASM-NO-BODY-FOR-TARGET, D-TARGET-ONLY, D-BUILTIN-READONLY, W-RAW-REGISTER, W-OAM-OVERSUBSCRIBED, W-TICK-OVERRAN
See also: raster, palettes, drawing
