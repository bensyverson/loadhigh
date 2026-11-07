# Shared runtime for every notation

Every notation in the bake-off compiles to the same imaginary runtime and may use the same library. That keeps the comparison about **notation**, not about whose library is bigger. A notation spells these in its own syntax; the C baseline calls them as functions.

> **Revision 2 (2026-11-07, after round 1).** Fixed the number types (positions didn't fit), and added HUD bands, number text, hitbox anchors, tile queries, tile palettes, maps on screen, cameras and streaming, saving, the link cable and register access. Round-1 files were written against revision 1. See [../notes/calibration.md](../notes/calibration.md).

## The frame

Each frame: sample input → run game logic → update the screen from state. Logic never waits inside a frame; a notation that has "waiting" means "resume on a later frame". The runtime moves sprites to the hardware and writes queued background changes during VBlank, within a **per-frame VRAM write budget**; a frame that queues more than the budget is a budget violation, reported by the build and by gbcli.

## Numbers

- `u8 i8 u16 i16`, `bool`.
- **`fx`**: signed 8.8 fixed point (±127.996, steps of 1/256), for velocities, accelerations and small quantities. Literals with a decimal point are `fx`.
- **`pos`**: signed 16.8 fixed point, for positions in pixels. Any position, map or screen, fits.
- **`v2`** is a pair `(x, y)` of `pos`; `vel2` is a pair of `fx`. Mixing them converts.
- No floats exist. Integer division truncates toward zero.

## Library (same names, same meaning, everywhere)

| name | meaning |
|---|---|
| `rand(a, b)` | integer in a..b inclusive, deterministic; `seed(n)` resets it |
| `sin(t, period)` | fx in −1..1, one cycle per `period` frames |
| `aim(from, to, speed, dirs=16)` | vel2 of magnitude `speed` from `from` toward `to`, quantized to `dirs` directions; `rotate(v, deg)` turns one |
| `abs min max clamp sign` | as usual |
| `overlaps(a, b)` | hitbox intersection of two objects |
| `move(obj, map, solid=[tiles], oneway=[tiles])` | moves `obj` by its velocity, stopping at solid tiles axis by axis; returns `{hitx, hity, ground}` and zeroes the blocked velocity component |
| `tile(map, x, y)` / `settile(map, x, y, t)` | read/write a map cell (cell units); writes persist even when the cell is off-screen |
| `tiles_under(obj, map)` | the set of tile kinds the object's hitbox overlaps; `cells_under(obj, map, kind)` lists those cells |
| `text(s, col, row)`, `center(s, row)` | 8×8 font text; `layer=win` or `layer=hud` to target those layers. Strings interpolate `"{expr}"`; `"{n:06}"` zero-pads a number to 6 digits. The font has ASCII plus `♥ ● ▼ ▶` |
| `clear()` | blank the screen |
| `sprite(name, frame, x, y, flip=false, pal=0)` | draw a sprite this frame (multi-tile sprites are handled for you); `pal` is a palette name |
| `play(sfx)` | start a sound effect |
| `fade(out|in, frames, color=white|black)` | palette fade, takes `frames` frames |
| `flash(times, frames)` | invert the palette `times` times, `frames` each |
| `window(row)` | show the window layer from `row` to the bottom; `window(off)` hides it |
| `hud(top|bottom, rows)` | reserve a non-scrolling band of `rows` rows at the top or bottom, drawn from the window layer; `layer=hud` text goes there. A top band costs a mid-frame split, handled by the runtime |
| `show(map)` | make `map` the background. Maps larger than the screen are streamed as the camera moves, within the write budget |
| `camera(x, y)` | the map position at the screen's top left (below a top HUD); the runtime scrolls and streams |
| `scroll(x, y)` | raw background scroll, for maps that fit the hardware's 32×32 |
| `dialog(pages, choice=[...])` | open the window, type out each page (1 char / 2 frames, A held = instant, ▼ + A to advance), return the chosen index or −1 |
| `flicker()` | call once per frame: rotates sprite priority (the 10-per-line limit) |
| `target()` | `dmg` or `gbc` at run time |
| `save(slot)` / `restore(slot) → bool` | write / read every variable the notation marks as saved to battery RAM, with a checksum; `restore` returns false (and changes nothing) if the checksum fails |
| `link(byte) → byte` | send one byte over the link cable and receive the other unit's byte for this frame; `linked()` tells whether a partner is present |
| `reg.scx reg.scy reg.wx reg.wy reg.bgp reg.lyc` | raw hardware registers, writable. How code runs at a given scanline is the notation's business |

`fade`, `flash` and `dialog` span many frames. A notation that can wait calls them and resumes when they finish, and can capture the result (`let i = await dialog(...)`). A notation that cannot (each frame's logic runs to completion) gets a **`Handle`** instead (`h = fade(...)`; `none` means no handle) and calls `step(h)` once per frame, which returns `running` or the result. The C baseline may simply block (loop with `wait_vbl()` inside), as GBDK games do.

## Assets

Declared by name only, never drawn: `sprite hero 16x16 (idle, run1)`, `tiles wall floor`, `sfx blip`.

- **Palettes**: `palette blue` declares a GBC palette. `tilepal wall brown` gives a tile kind a palette, and a sprite's `pal` names one. On DMG, palettes are ignored: everything uses the default grays.
- **Sizes and hitboxes**: an object declared `16x16 hitbox 12x15` has its hitbox bottom-centered in the sprite, unless an offset is given as `hitbox 12x15 at 2,1` (from the sprite's top left).
- **Tile animation**: `animtiles water (w1, w2, w3, w4) every 16` cycles every tile of that kind together.

## Maps

A map is a text literal plus a legend from character to tile or spawn. Its size is the literal's size; a row may use `{c*n}` to repeat a character n times. Spawn characters place an object and leave the legend's `under` tile (default: the first tile listed) beneath it. A map may declare `bank auto` or `bank N` to say where its data lives in ROM.

## Grids, directions and history

- A map may declare `cell 16`: one cell is 16×16 px (2×2 hardware tiles). Objects on a cell map have `cell` (integer v2) as well as `pos`, kept in sync.
- `Dir` is an enum `up down left right`, usable as a unit v2 (`cell + dir`). `face(obj, dir)` sets the frame and flip for a sprite with `down`, `up`, `side` frames.
- `at(Kind, cell)` returns the object of that kind on a cell, or none. `all(Kind, cond)` / `any(Kind, cond)` test every live object, with `it` bound to each.
- `load(map)` resets a map's tiles to its literal, shows it, and respawns its objects.
- `ring<T, N>`: a fixed-capacity stack that forgets its oldest entry when full; `push`, `pop` (none when empty), `size`, `clear`.
- `freeze(frames)`: nothing runs and input is ignored for that many frames (multi-frame, like `fade`).
