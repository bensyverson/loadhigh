# Pixels: art written as text, a .pixels file

Art is a PNG from any tool, or a text file ending .pixels that you can
write by hand or with a script. The toolchain converts both through gbcli,
so gbcli's own page is the full reference: gbcli help pixels.

  sprite brush 8x8 from "art/brush.pixels" (star, ring, dot)
  tiles garden from "art/garden.pixels" (grass, wall)

A .pixels file starts with its format line, and each line's first word says
what it is:

  format gbcli-pixels 1   the first line
  size W H                the whole image in pixels, once, before any block
  color C VALUE           the legend: character C (printable ASCII but #)
                          is #rrggbb, #rgb or clear
  rows X Y                a block of pixel rows, its top left at X, Y
                          (the rows follow, one width, ended by a blank line)
  fill C                  paint every pixel C first (optional)

Blocks paint in file order, later over earlier, and a pixel no block paints
is an error. # starts a comment. A sprite sheet is its frames
side by side, left to right, each as wide as the declared size (sprite
dot 8x8 with 3 frames is 24 pixels wide, 8 high), named in the order the
declaration lists them. The colors become the four shades, lightest to
darkest: on the DMG use white #ffffff, light gray #aaaaaa, dark gray
#555555 and black #000000, and clear for what shows the background. A
sprite cannot show shade 0 (its color 0 is clear), so paint in the three
grays and black. A stamp onto a canvas reads shades 1 to 3 as inks.

  format gbcli-pixels 1
  size 8 8
  color . clear
  color 1 #aaaaaa
  color 3 #000000
  rows 0 0   # frame 0; frame 1 is another block, rows 8 0
  ........
  ..3333..
  .311113.
  .311113.
  .311113.
  .311113.
  ..3333..
  ........

Draw and check it from the shell, with no game needed:

  gbcli pixels art/hero.pixels                 check it; prints the frames
                                               and tiles it holds
  gbcli pixels art/hero.pixels --preview big.png   4x with an 8x8 grid, to
                                               look at; never put it in assets/
  gbcli pixels art/hero.png --text hero.pixels     a PNG as pixel text
  gbcli pixels art/hero.pixels --png hero.png      the text as a PNG

A file that does not read is pixels_unreadable with its line and column.
A script that writes the file (a generator beside the art) is a fine way
to make many frames. A font is its own text: gbcli help fonts.

A sprite with no from reads assets/sprites/NAME.png. A .pixels file is
ignored unless a sprite or a tiles line names it with from. A tiles line's names map to the 8 by 8 cells of its
.pixels file left to right: tiles garden from "art/garden.pixels" (grass,
wall) names cells 0 and 1.

```ldh
game Pixels { target: dmg, edition: 1 }

sprite brush 8x8 from "art/brush.pixels" (full, ring)
canvas pad 32x32

scene Easel {
  stamp(pad, brush, 1, 8, 8)
  loop { yield }
}

start Easel
```

See also: drawing, canvas, palettes
