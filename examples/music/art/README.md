# The music app's creatures

Four PNG sheets for each creature of the music app's band (the roster is [the interface doc](../../../project/2026-11-10-music-app-interface.md) ▸ Flair, the tricks and the band, item 5), named in lowercase (`froggy`, `big-miss-amelia`, …). An agent drew the first pass from Ben's photos and the doc's descriptions; Ben touches them up by hand in a pixel editor, and these PNGs are the source of truth from then on.

| file | frames, left to right |
|---|---|
| `NAME.png` | 32 × 32: rest, sing (mouth open), change (mouth half open, between notes) |
| `NAME-hats.png` | 32 × 32: the family's hats, drawn for this creature: pulse `eighth`, `quarter`, `half` (the crown's width is that share of the 16-pixel brim); wave `triangle`, `saw`, `round`, `square`; noise `hiss` (tall), `buzz` (short) |
| `NAME-tricks.png` | 32 × 32: `shades` (arp), `phones` (echo), `bowtie` (swing), `feather` (bend), `patch` (sync); `plain` draws nothing, so it has no frame |
| `NAME-chooser.png` | one 16 × 16 picture for the chooser |
| `NAME-shifts.json` | optional, and only when something is not zero: whole-pixel offsets of the hats and the tricks per pose, `{"hats": {"rest": [0, 0], "sing": [0, -1], "change": [0, 0]}, "tricks": {…}}`. `[dx, dy]` is right and down (negative is left and up), integers; every hat shares its part's offset, every trick likewise; a missing part or pose is `[0, 0]`. For art whose eyes move when the mouth opens. A part pixel shifted outside the 32 × 32 frame is dropped, and `check` and the editor warn. The language has no syntax for shifts yet: this file is their source of truth, `check` counts units with them, and `assemble` does not carry them into its sheets (a part's frames are the same over every pose) |

**The drums.** `drums.png` is the band's six drum icons, one row of six 16 × 16 cells in `std.sequencer`'s kit order (kick, snare, closed hat, open hat, tom, crash), named on `drums.chars.txt`'s last line. Transparent is paper: the icons sit on the drum editor's light ground. `python3 -I scripts/creature_art.py check examples/music/art` fails unless the sheet is six cells of the four shades, and `scripts/music_ui.py` reads it into the Stage's tiles (`DRUM` and the lane's beat bars); retouch it and regenerate the app's tiles as the fonts' are.

The orders are the ones `std.sequencer`'s sprites declare their parts in ([05](../../../project/design/05-kernel-sequencer.md)). Hats and tricks are **parts** ([04 §7 ▸ Sprite parts](../../../project/design/04-semantics.md)): each frame is drawn over every pose, a pixel it paints replacing the creature's and a clear pixel leaving it, so only the mouth may change between poses, and a part draws only in shades 1 to 3. Each creature keeps at least two clear pixels inside its cell on every side (rulings ▸ Thirty-sixth round 20), parts included.

**Shades.** A Game Boy sprite draws three shades and transparent (`gbcli help images` ▸ `dmg_palette`), so the sheets use exactly four pixel values:

| shade | pixel | means |
|---|---|---|
| 0 | transparent (alpha 0) | white: outside the creature *and* its white fur, eyes and patches, which the white ground behind it shows through |
| 1 | `#aaaaaa` | light gray |
| 2 | `#555555` | dark gray |
| 3 | `#000000` | black |

gbcli knows these three grays as the DMG's, so it reads each as exactly its shade. Paint white as transparent, never as opaque `#ffffff`: a fourth opaque shade is more than a sprite has. A transparent pixel of any color counts as shade 0. Because white is the ground showing through, a creature drawn over anything but a white ground shows that ground in its white parts.

**Checking.** `python3 -I scripts/creature_art.py check examples/music/art` fails on a sheet with the wrong size or frame count or any other pixel value, and prints each sheet's distinct 8 × 8 tiles, each creature's distinct 8 × 16 units under every hat and trick in the three poses the program declares (what the build stores, [09 ▸ Sprite parts](../../../project/design/09-assets.md)), and each family sprite's units and index; `python3 -I scripts/creature_art.py sheet examples/music/art OUT.png` draws a contact sheet of every pose, every part over the rest pose, and the chooser picture.

**Editing.** `editor.html` is a four-shade pixel editor for these sheets: open it in Chrome, Edge or Arc (Brave with brave://flags ▸ File System Access API enabled), pick this folder once, and it reads and writes the PNGs in place, only the sheets you changed. It shows each frame as its own grid, copies a frame to another slot, previews a pose with a hat and a trick, animates the bop, warns when a frame's 2-pixel clear margin is crossed, and counts the distinct 8 × 16 units the creature costs, and with `O` (onion skin) shows the rest pose at 30% opacity on a plain white ground (no checkerboard, white in dark mode too) behind the hats and tricks so a part can be drawn in place. Each frame has a Clear button (all transparent, undoable), and Cmd/Ctrl+V pastes a PNG from the pasteboard into the frame you last clicked: its top-left lands on the frame's top-left, cropped to the frame, each pixel snapped to the nearest shade (alpha under 128 and white become transparent), undoable. The Part shifts card sets each part's `[dx, dy]` per pose with number fields: the preview, the bop and the unit count use them, and the editor writes `NAME-shifts.json` on save only when it is not all zeros (and deletes it when it goes back to zeros). It always writes the four values above (shade 0 as alpha 0), and offers GB Studio's green DMG palette (`DMG_PALETTE` in its `src/consts.ts`), which changes only how it draws.
