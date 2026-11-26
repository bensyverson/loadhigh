# Canvases: a rectangle of pixels the game draws into

A canvas is the one place a program sets single pixels: a paint program's
picture, a drawn map. Each pixel holds an ink 0 to 3 (a shade; it is ink 0
at power-on). The canvas lives in RAM; blit shows it on the background.

  canvas pad 64x48           each side a multiple of 8, 8 to 248
  canvas art 32x32 saved     its pixels join the save record
  pad.width, pad.height      its size in pixels (a u8); pad.pending, a bool

Draw with statements, x and y in canvas pixels, (0, 0) the top left:

  plot(pad, x, y, ink)             one pixel
  hline(pad, x0, x1, y, ink)       x0 to x1, both ends in; start past end draws nothing
  vline(pad, x, y0, y1, ink)       the same, down
  fill(pad, ink)                   every pixel
  stamp(pad, brush, k, x, y)       frame k of sprite brush, top left at x, y
  ink_at(pad, x, y)                read a pixel (an fn may call it)
  extent(pad, x, y, 1)             x of the last pixel of the run of x, y's
                                   ink going right; -1 goes left (a fn)

A pixel off the canvas is skipped, quietly, but ink_at and extent off it
stop ldh run, as does an ink past 3. A read sees every call before it.
A stamp's shades are inks (shade 0 leaves the pad as it was), and it stops at
the sprite's declared size, not the padded 8 by 16 objects. Frame k counts
from 0, as the sprite lists its frames; one past the last stops ldh run.
Name the sprite in the call, not a variable (D-STAMP-SPRITE-HANDLE); ldh run,
trace and test convert its art, so ldh run needs gbcli when a game stamps.

blit(pad, 2, 1) puts the canvas on the background at tile column 2, row 1,
once; after that, drawing changes pixels and never the map. Name the canvas
in the call: blit of a variable or parameter is refused (D-BLIT-CANVAS-HANDLE).
A canvas takes a tile of the 256 for each 8 by 8 block (128 by 96 pixels is 192
tiles), after the blank, font, map, sprite and picture tiles. The ROM places
every canvas, blitted or not, of every scene at once, so all scenes' canvases
share what is left; ldh check sees one scene's, ldh build (build_failed) all.

A parameter of type canvas takes any canvas, so a tool is one proc:
proc dab(c: canvas, x: u8, y: u8) { plot(c, x, y, 3) }. A handle can be
passed, stored in a var, drawn through and read; it cannot be blitted.
A canvas only one scene spells, and whose handle never flows, is that
scene's: ink 0 again at each start. Any other keeps its pixels across
goto. A saved one: save(0) writes its pixels, restore(0) brings them back
through the trickle (it needs sram:, and fits one save slot).

The trickle: drawing marks changed 8 by 8 tiles, and each tick sends at most
about 7 to the screen. pad.pending is true while any wait; wait until
!pad.pending holds a script for a whole picture. A cut { } body, and a
scene's first tick, land every tile at once with no budget.

Cost: a tick is 17,556 M-cycles. hline across 128 pixels is about 2,000,
vline down 96 about 2,600, plot 300 to 400, stamp of 8 by 8 about 4,200,
and the trickle about 5,000. fill across 128 by 96 is about 15,000 to
20,000, most of a frame: do it in a cut. A shape over many ticks is a task, std.draw (ldh help std draw).

ldh run --shot draws a canvas blank; ldh run --on rom --shot pad.png shows
the ROM's, a few ticks past the last key. Test pixels with ink_at.

```ldh
game Canvas { target: dmg, edition: 1 }

canvas pad 64x48

proc cross(c: canvas, x: u8, y: u8) {
  hline(c, x -| 2, x + 2, y, 3)
  vline(c, x, y -| 2, y + 2, 3)
}

scene Easel {
  cut { fill(pad, 1); blit(pad, 2, 1) }
  cross(pad, 20, 20)
  wait until !pad.pending
  let right = extent(pad, 0, 20, 1)
  if ink_at(pad, right, 20) == 1 { plot(pad, 0, 0, 2) }
  loop { yield }
}

start Easel
```

Codes: D-CANVAS-SIZE, D-BLIT-CANVAS-HANDLE, D-STAMP-SPRITE-HANDLE, D-FN-IMPURE, D-SAVED-TAG-CLASH
See also: drawing, saving
