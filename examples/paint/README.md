# Paint

A tiny paint toy for the Game Boy, built with LoadHigh. A D-pad is poor at freehand drawing, so you draw with stamps and letters: four shapes (star, heart, smiley, tree) in four inks, and A to Z.

## Play

| Button | Does |
|---|---|
| D-pad | moves the brush (it blinks over the picture) |
| A | stamps the shape, or types the letter and steps right |
| B | undoes the last stamp (the last 8 are kept) |
| SELECT | next shape, then the letters one by one, then back to the star |
| START | menu: INK (next of 4; 0 leaves shapes hollow), CLEAR, SAVE, LOAD |

The title offers CONTINUE once a picture is saved; it survives power-off (battery save, `sram: 8192`).

## Build and test

    ldh test examples/paint --on both     # 7 tests, interpreter and ROM
    ldh build examples/paint              # writes build/paint.gb
    ldh measure examples/paint --logic-ticks 400 --keys-file keys.txt

`art/brush.pixels` is generated: `python3 -I art/make_art.py`.

The picture is 128 by 64 pixels: `ldh budget` shows the canvas starting at background tile 128 of 256 (the first 128 are taken before it), so one canvas of 128 tiles is what fits.
