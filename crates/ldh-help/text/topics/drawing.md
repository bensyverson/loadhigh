# Maps, tiles, sprites and animation

The screen is 160 by 144 pixels: 20 by 18 tiles of 8 by 8. Still art is
tiles on the background; moving art is sprites. Art comes by name, from
assets/sprites/NAME.png, assets/tiles or assets/bg; the toolchain converts it.

  tiles garden (grass, wall, seed, water, water2)   a tileset's kinds
  tileprops garden { solid: [wall], pickup: [seed] }
  map field cell 8 ram legend { '#': wall, '@': grass spawn Hero } """..."""
  sprite hero 8x8 (stand, walk1, walk2) { walk: [walk1, walk2] every 8 }
  sprite dot 8x8 from "assets/sprites/dot.pixels" (d)   ldh help pixels
  animtiles waves (water, water2) every 16   swap a kind's pixels in place

A map is text with a legend; {#*10} repeats # ten times. cell 16 makes each
character a 16 by 16 block. A map you write to needs storage: ram keeps a
copy in RAM, edits 64 keeps a log of 64 changes for a big map.

  props_at(field, x, y).solid    a cell's tileprops; tile_at reads its kind
  settile(field, x, y, garden.seed)   change one cell (a ram or edits map)
  repaint(field, x, y)           redraw one cell's current tile (settile of
                                 what tile_at reads); needs no tileset type
  clear_edits(level)             put back every cell an edits map logged
  blit(title_art, 0, 2)          draw a picture as background tiles
  camera = (x, y)                scroll a map larger than the screen

An edits log lasts across scenes (until clear_edits); a ram map reloads at
each scene start. Edits read dearer than ram: ldh measure both.

The camera may move 8 px (a column) a tick; faster shows an undrawn column.

On an actor: frame = stand picks a frame of its sprite (hero.stand from
elsewhere), frame = k as hero frame k of its list (ldh run stops past the
last), frame as u8 the index; a sprite's name types its frames, two
sprites' never mix; match f as u8 { 0 => .. } picks by index (no hero.a arm).
anim walk plays an animation (the one already playing goes on; a new one
starts over); anim none stops it; flip, visible and pal do what they say. A
sprite part, part hat (bare, cap), swaps tiles in every frame: hero.hat = .cap.
A later part may move per pose: under it, shift who.frog (sing: (0, -2)) except
(bare) lifts it 2 px in frame sing while who wears frog (ldh help D-PART-SHIFT).

Each tick may write about 170 bytes of background (a write of n bytes costs
n + 5). A scene's first tick, and the body of a cut, are free. For a bigger
change: cut { }, a double map (map well double: redraws show at once,
late), or allow tear { } to let it show over several frames. A write reaches
VRAM at the next VBlank: after gbcli run --frames, run one frame more to compare.

Traps: settile and repaint on a map with neither ram nor edits are refused. A redraw
over the budget in one tick is refused when its size is known, and stops
ldh run when it is not. More than 10 sprite objects on one line drop out.

```ldh
game Drawing { target: dmg, edition: 1 }
sprite hero 8x8 (stand, walk1, walk2) { walk: [walk1, walk2] every 8 }
tiles garden (grass, wall, seed, water, water2)
tileprops garden { solid: [wall], pickup: [seed] }
animtiles waves (water, water2) every 16
map field cell 8 ram legend { '.': grass, '#': wall, 's': seed, '~': water, '@': grass spawn Hero } """
{#*20}
#@....s....~~~.....#
{#*20}
"""
fn cell(v: px) -> u8 { return (v as i16 / 8) as u8 }

actor Hero 8x8 sprite hero {
  every frame {
    let x = cell(pos.x + 4)
    let y = cell(pos.y + 4)
    if held.right && !props_at(field, x + 1, y).solid { pos.x += 1; anim walk } else { anim none; frame = stand }
    if props_at(field, x, y).pickup { settile(field, x, y, garden.grass) }
  }
}
scene Play {
  map field
  wait press start
  goto Play
}

start Play
```

Codes: D-MAP-NEEDS-STORAGE, D-WRITES-EXCEED-BUDGET, D-UNKNOWN-FRAME, D-TILE-AT-TILESETS, D-ANIMTILES-FRAME-PLACED, D-ANIMTILES-OVER-BUDGET, D-DOUBLE-WINDOW-ROWS, W-OAM-OVERSUBSCRIBED, D-ASSET-MISSING, D-PART-SHIFT, W-PART-CLIPPED
See also: pixels, canvas, text, palettes, raster, actors
