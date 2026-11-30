# The music app's interface (2026-11-10)

The example music program is a band of creatures, not a hex tracker (rulings ▸ Thirty-fourth round 10, Thirty-fifth round 5). This is the interface as ruled so far (rulings ▸ Thirty-sixth round), a first mockup of its screens, and what is still open. Leaf `ngJ8lC`. It is a design in progress: nothing here is in the shared design parts. `05-kernel-sequencer.md` was revised to it the same day (▸ Open, 4).

## The mockup

[mockups/music-app.umbra](mockups/music-app.umbra) holds five screens at Game Boy size (160 × 144, one unit a pixel), in four shades held as the variables `s0` to `s3` with two palettes (`dmg`, `pocket`). Render one with `woodcase shot project/mockups/music-app.umbra "Band View" --out band.png --scale 4`; the others are `"Creature View"`, `"Chooser"`, `"Song Options"` and `"Flair"`. The creatures are placeholder art, generated from ellipses by `spikes/s12/music_mockup.py` (`screens OUTDIR` writes each screen as a .pen subtree, `sprites OUTDIR` the band as text grids); the layouts are the point.

## The model

- **Four players, one per sound channel, in a fixed order of rows:** Lead (pulse 1), Harmony (pulse 2), Bass (wave), Drums (noise). A row's position is its channel; a small glyph (square wave, narrow pulse, wave, static) names the sound without a word of jargon.
- **Three families of creature.** A pulse creature fits either of the top two rows, a wave creature the third, a noise creature the fourth. Small animals lead; big ones play bass and drums; a few are weird (aliens, fairies, mythical creatures).
- **A pattern is the whole band's bar** of 16 steps. The lineup is per song; a creature's costume is per pattern. A specialist behavior (arpeggio, echo, swing, syncopation, pitch bend) attaches to a player and shows as a costume: sunglasses for the arpeggio, a hat for the wave shape.
- **An untouched pattern is a copy of the one you arrived from, and becomes its own at its first change.** Pressing right evolves the song; there is no copy and paste.
- **Notes are stored as scale degrees on steps.** A tapped note sounds at once and is stored on the nearest step. Changing the key or scale later re-voices the whole song.

## Starting up

There is no load screen. The app opens in the band view on pattern 1 of the last song that was open, playing (rulings ▸ Thirty-sixth round 14). Song slots, key, scale and tempo are all in the song's options and can change at any time (round 15). What a cartridge with no saved song opens on is not ruled; the integrator's default is an empty song in C major at 120.

## The buttons

Up and down pick from the list at the left edge. Left and right move through time.

| Button | Band view | Creature view |
|---|---|---|
| Up/down | pick a creature | pick a note |
| Left/right | a pattern at a time while playing; a beat at a time while paused | the same |
| A | bring the creature in | set a note; hold for a long one |
| B | sit the creature out | clear at the playhead; hold to keep clearing |
| Select, tap | zoom in on the creature | back to the band |
| Select, hold | the song's options | the flair screen |
| Start | play and pause | play and pause |

Paused, the app is a step editor: walk to a beat, pick a note, press A. **Left and right are time wherever a pattern can be seen, and select options elsewhere** (rulings ▸ Thirty-sixth round 28). In the flair screen they still change the pattern, so a creature can be dressed for one pattern after another without leaving; there, up and down pick a row, A steps its choice forward and B steps it back. The band chooser and the song's options show no pattern and no pattern number, and there left and right change the focused row's choice. Paused, left and right move one step (round 26). A long-press is never put on A, which must sound on the press.

**Holding A in the creature view (Ben, 2026-11-26).** Paused, left and right walk the cursor step by step (as above); A drops a note at the cursor's step and place, B removes the note there. While A is held, the arrows edit the note under the cursor, whether A just dropped it or it was already there (A held on an empty step drops the note on the keydown; on an existing note it keeps it and sounds it):

- **Right** extends it by one step (a pattern is 16 steps, so a note grows 1/16, 2/16, 3/16 of the bar, one step at a time, not by note values); **left** shortens it by a step, to a minimum of one. A note never extends past the next note: the extension stops at the step before it, so notes cannot overlap.
- **Up** and **down** move the note to the next or previous degree of the chosen scale, keeping its step and length, and move the vertical cursor (`place`) with it, within the voice's range.
- Released, A ends the audition; the cursor stays where the edit left it. Playing, A still taps at the playhead and holding it lengthens, as before (the extension rule applies there too). Leaf `BodBhJ`.

*Built 2026-11-26* (05-kernel-sequencer.md ▸ the note of that date): paused, a note stops at the bar's last step; A on a step with a note at another row moves that note to the cursor's row and keeps its length; up and down at the top or bottom of the rows leave the note and the cursor where they are; and the cursor does not walk while A is held, so the old "right steps the cursor along as the note grows" is gone.

*Added 2026-11-26* (Ben's clarification, 05's second note of that date): a step that a longer note covers, other than the note's first step, ignores A pressed alone (no new note, and the covering note is not clipped, replaced or moved). With A held there the arrows edit the covering note, not the step: right and left move the note's end (one step each, never below one step, never past the next note or the bar's last step), up and down move it along the scale with the vertical cursor following, and the cursor's step and the note's start stay put. A shortened note may end before the cursor's step, and A keeps editing the note it took hold of on the keydown. Only up and down sound it.

*Built 2026-11-26* (leaf `0pGDRz`, 05-kernel-sequencer.md ▸ the note of that date): four song slots, each a save of its own, with a fifth save that remembers the last slot used, so the app opens on that slot's song (an empty slot opens as the default song, empty in C major at 120); changing the slot in the song's options saves the song in hand first, and Start's pause saves into the slot in use. The focused row is a `focus` the screens can draw: Options' rows are slot, key, scale and tempo (up and down pick, left and right change), the chooser's the four creature rows, and Flair's the who, hat and trick rows, where A steps forward and B back. In Flair, B no longer leaves for the band view: Select continues the app's round of scenes (Stage, Chooser, Flair, Options, Stage).

*Built 2026-11-27* (leaf `j36SUh`, 05-kernel-sequencer.md ▸ the note of that date): the chooser, flair and the song's options are drawn, each its own scene with its own tileset and reached by `goto … seamless fade 4`: the chooser's four rows each have a 32 × 32 portrait (the row's sprite), the creature's name, its family's 16 × 16 candidates (the other pulse row's left out) with a mark under the chosen one, and the cursor bar on the focused row; flair shows the picked creature, its name, hat and trick rows with an icon for each choice and a mark under the chosen one, and the bar's roll; the options show the slot ("SONG n OF 4" and four numbers), the key's twelve, the scale as its steps out of twelve and the tempo as a slider. Not drawn yet: the mockup's tint of the focused row and the box round the chosen candidate, flair's pictures of the candidates for who it is, and the big numerals at the left of the options. (**Corrected 2026-11-29, leaf `Ds2ieE`:** the options' left column is drawn, at 16 px rather than the mockup's 32: a 32 px set is 210 tiles and puts ROM0 48 bytes over. The slot's row reads "SONG n OF 3" since the third saved song, and the scale's row names all eleven scales in full.)

*Built 2026-11-29* (leaf `drums6`; 05-kernel-sequencer.md ▸ Revision 1965): the drums have six sounds and a lane editor of their own. The noise voice's places 0 to 5 are the kick, the snare, the closed hat, the open hat, the tom and the crash; a kit is still three `Drum`s and the kernel holds the last three from them (the open hat and the crash are the closed hat's rate held longer, the tom the snare's rate lower), so a saved song keeps its instrument's shape and every old song still loads. The drums' creature view is the drum mode: six lanes, the crash's at the top and the kick's at the bottom, each with its icon and its step row; up and down pick a lane, left and right a step, A toggles a hit there and B takes it out, and a drum note lasts one step. The band view's drum row shows the same six lanes as 4-pixel pills. The icons are Ben's art, `examples/music/art/drums.png` with `drums.chars.txt`, checked and read like the creature sheets. Up, down and A are the pattern editor's buttons, so a mode this different costs one sentence to learn. (**2026-11-29, leaf `XWIRnk`:** the icons are 16 × 16, the lane's horizontal rule is gone so the beat bars run unbroken through each 16-pixel lane, the playhead's 2 px bar sits in a strip above the top lane, and a hit is a 6-pixel pill (05 ▸ Revision 1966).)

*Built 2026-11-29* (leaf `SvdQuG`; 05-kernel-sequencer.md ▸ Revision 1950): the band plays a song. A mode is pattern loop or song loop, and the banner's Play mark is a focus target reached by Up from the first row (Down from the last returns to it, and Down from the mark to the first row); A on it toggles the mode. In song mode the band turns to the next pattern at each bar's first tick, round the twelve built, and an untouched pattern still plays the pattern it was copied from; left or right still asks for a pattern at the bar's end. The song is **twelve** patterns, not sixteen: a 16-pattern song's save is 2,354 bytes and four slots in the save format's first 8 KiB bank are 2,044 apart, so sixteen waits on question 771 (b), the save code switching RAM banks across a slot. Three songs and the memory slot are the four saves. The banner draws twelve dots in two rows of six, and the pattern number is two digits in the 20 px Jersey face (each digit one tile column, so 10 to 12 fit the two cells at the right; the same in the creature view and Flair's banner). The options' slot row shows three numbers, its title "SONG n OF 3" (was "OF 4").

> **Revision 1973 (2026-11-29, leaf `EMRlIt`):** the song is sixteen patterns, and the paragraph above is the twelve-pattern build it grew from. The banner draws sixteen dots in two rows of eight (x 7 to 14), the pattern number reaches 16 (and pattern 10's units zero draws), and the save is `sram: 32768` with four 8,188-byte slots; patterns 9 to 16 are one `later: Pattern[8]`, so a save from the twelve-pattern build restores patterns 1 to 8 and its own 9 to 12 open untouched. The save routines run in a bank of their own with three ROM0 trampolines (90 bytes), since the banked paging costs 948 bytes and bank 0 had 21 bytes of plan room; the app's 79 blocks pass on both executors (2 skipped) and bank 0 links at 15,907 of 16,384. See 05-kernel-sequencer.md ▸ the Saving paragraph.

## The screens

**The pattern number** sits at the top right of the band view, the creature view and the chooser, at one size and in one color, with no leading zero: the one element that never moves (rulings ▸ Thirty-sixth round 13 and 16). The song's options do not show it.

- **Band view.** A 16-pixel banner (the song's name, as "Song 2", a play mark, and pattern dots: the current one large, changed ones medium, untouched ones small), then four 32-pixel rows: the creature at the left in a 32 × 32 cell, and its bar as a small piano roll across the other 128 pixels (16 steps of 8). A resting creature's notes are dimmed and it sleeps. (**2026-11-29, leaf `SvdQuG`:** twelve dots in two rows of six, the play mark dim in pattern loop and plain in song loop with a cursor beside it when focused, and the pattern number two digits. **2026-11-29, leaf `L8OQkl`:** the rows have no horizontal rules, and a note is a 4-pixel pill. **2026-11-29, leaf `drums6`:** the drum row's six lanes are four pixels apart, each hit a one-step pill, the kick's lane at the bottom.)
- **Creature view.** A 32-pixel header (the portrait, the name, the voice and costume), then a piano roll of 14 rows of 8 pixels: two octaves of a seven-note scale, labeled with real note names and octaves (C4 to B5 in C major; the names follow the key), with the tonic's rows tinted. The top bar is dark on every screen, and the note-name column is dark gray (Ben's suggestion, 2026-11-10), so the grid's rules end at a column of another color; the tonic's and the selected row's tints run through the column into the grid. (**2026-11-29, leaf `L8OQkl`:** there are no row rules; a note is a 4-pixel pill, the fourteen rows page by octave on Up or Down at the window's edge, and the header's fourth row shows the base octave. [The playtest](2026-11-28-music-app-playtest-2.md) ▸ Decisions 6. **2026-11-29, leaf `XWIRnk`:** a note is a 6-pixel pill in its 8-pixel row. **2026-11-29, leaf `drums6`:** on the drums it is the drum mode, six lanes (05 Revision 1965).)
- **Chooser.** Each slot stays a row. The focused candidate is the 32 × 32 portrait at the left; the candidates beside it are 16 × 16. Hovering a candidate makes it sing over the pattern that is playing.
- **Flair** (Ben named it, rulings ▸ Thirty-sixth round 19). One creature's rows: who it is (for the whole song), its hat and its trick (for this pattern), then its bar, so a change is seen and heard at once.
- **Song options.** Four rows: song slot, key, scale (drawn as its steps out of twelve), tempo. The left column shows one big glyph a row — the slot's number, the key's letter, the scale's size and the tempo — (**2026-11-29, leaf `Ds2ieE`:** 16 px, since a 32 px set would not fit ROM0; the row's inline key name is spelled from the key picker's own cells).

**Two sizes of creature, 32 and 16.** One size serves the band view, the creature view and the chooser's portrait. The chooser's candidates are smaller because of video memory, by arithmetic and not yet measured: a 32 × 32 creature is 16 tiles, the background can address 256, and twenty candidates at that size would be 320.

**Animation** (ruled, not yet designed). Each creature moves as it plays a note and bops to the beat; a creature sitting out sleeps and keeps still, so the band view shows who is playing without reading the rolls. The integrator's sketch: a bop is the creature drawn one pixel lower on the beat, and singing swaps a second mouth pose in on a note. What that costs in tiles and sprites is unmeasured.

**It teaches by showing.** The voice glyphs are the real waveforms and the specialists keep their real names (arpeggio, echo), so what a child learns here is what they meet later (rulings ▸ Thirty-sixth round 11).

**Fonts.** Three faces, each a tile set in the ROM: tall jersey-style numerals for the pattern number (Jersey 25 in the mockup), a chunky rounded face for names and titles (Pixelify Sans), and a five-pixel face for labels (Tiny5). The mockup's fonts are Google Fonts stand-ins for tile fonts still to be drawn.

## What the prototype showed

Spike S12 built the band view as a ROM that moves, plays and takes buttons: `spikes/s12/s12-band-view.gb`, which runs in any Game Boy emulator ([finding](2026-11-10-spike-s12-band-view.md), with every figure's command). What it means for this design:

- **The animation is cheap.** Each creature is eight sprites; the bop moves them and the sing pose swaps their tiles. The worst frame used 39% of the main loop's time.
- **Flair has to be drawn into the creature, not laid over it.** The band view already puts 10 sprites on one line, the machine's limit, when the selected creature bops onto the row below, and only 4 of the 40 sprites are spare. So a hat or sunglasses cannot be extra sprites: the creature's tiles are redrawn with its flair when the pattern changes. Not built or measured.
- **The lighter ground behind the selected creature cost sprites,** 2 to 4 of them, since a sprite has three shades and the art uses four. Ben ruled it out: the selection is the cursor bar alone (rulings ▸ Thirty-sixth round 23), and the mockup's band view now shows that.
- **A third pose fits; a fourth is at the edge** of the tiles sprites can use. The third is ruled: a half-open "changing notes" mouth for a couple of frames where one note gives way to the next, so a run of touching notes reads as several notes (round 22).
- **A roll the player edits is a fixed set of tiles** (corrected 2026-11-10: this said its tiles must be made as the song changes). Spike S13 counted every cell an edited roll can show: 91 tiles for both rolls, placed with map writes ([finding](2026-11-10-spike-s13-tile-census.md)).

## Flair, the tricks and the band

The integrator proposed these on 2026-11-10 and Ben ruled items 1 to 4 and 6 the same day (rulings ▸ Thirty-sixth round 29 to 32). Item 5, the roster, is still a proposal.

1. **Three things make a player's sound, and each has one place.** The creature is how a note starts and ends (its envelope, and a wobble for some): Froggy plucks, Bun holds, Mimi wavers. The hat is the wave's shape. The trick is a behavior over the notes. A child changes one thing and hears one thing change.
2. **The hat is the waveform, drawn as a hat.** A pulse creature has three: the crown's width is the duty cycle, an eighth, a quarter or a half of the brim (three quarters sounds the same as a quarter, so it has no hat). A wave creature has four, shaped as the wave is: triangle, saw, round, square. A noise creature has two: hiss (the long noise) and buzz (the short one). Each creature has its own drawing of each hat, and all keep the one feature that teaches, the crown's width for the pulse's width (rulings ▸ Thirty-seventh round 5).
3. **One trick at a time for each creature in each pattern,** from none, arp (sunglasses), echo (headphones), swing (bow tie), bend (feather) and sync (eye patch). One accessory slot keeps the picker a single row and the creature readable at 32 pixels.
4. **Echo stays on its own voice.** The note repeats three steps later at half volume and three after that at a quarter, wherever those steps are empty. It takes no second voice, so it never silences another creature, and the wave voice's three volumes are exactly enough.
5. **The roster is Ben's daughter's stuffed animals** (rulings ▸ Thirty-sixth round 33), fifteen so far, with more to come. Ben's photos of twelve are in `local/creature-photos/`, which is ignored and exists only on his machine; what they show is under the table (rulings ▸ Forty-second round 6 to 8). The split into families below is the integrator's proposal, by size as round 8 asks (small ones lead, big ones play bass and drums):

   | family | rows | creatures |
   |---|---|---|
   | pulse | Lead, Harmony | Froggy (smiley green frog), Big Miss Amelia (small dusty-pink bunny), Sophia (hot pink sea otter), Huggy (pink alien), Zoey (shaggy white dog) |
   | wave | Bass | Floppy (big light-pink bunny), Cinnamon (super round light brown bear), Snowy (big white bear), Sunny (big yellow sun), Beijo (orange tabby cat, the one real animal) |
   | noise | Drums | Stripey (tiger), Chocolate (brown bear), Jizo (gray dog with a white muzzle, belly and legs), Squirrel (plush squirrel), Breadcat (a cat that is a loaf of bread) |

   > **Corrected 2026-11-10 (rulings ▸ Forty-second round 6 and 7):** this table said fourteen, called Big Miss Amelia "Little Miss Amelia" and gray, and had no Beijo; the tile count below was 56 for fourteen.

   > **Corrected 2026-11-28 (Ben; Revision 1946):** Breadcat moved from the pulse to the noise family, evening the families at five each and giving the drums row its fifth candidate. It keeps its drawing and wears the noise's two hats now; its sound is a new three-drum kit. A saved song's `lineup` is an index within a row's family, so a pulse row saved at 3 or 4 now shows Huggy or Zoey rather than Breadcat or Huggy, and one saved at 5 clamps to Zoey; a noise row's 0 to 3 still mean Stripey, Chocolate, Jizo and Squirrel, and 4 is Breadcat.

   **What the photos show** (read 2026-11-10 from `local/creature-photos/`; no photo yet of Snowy or Sunny; Snowy is described from a stand-in):

   - **Froggy:** a lanky green frog with long thin arms and legs, bulging eyes on top of the head and a very wide open smile.
   - **Big Miss Amelia:** a slim dusty-pink bunny with long ears that hang past her shoulders, tiny eyes and a pale nose. Small, much smaller than Floppy: she is "Big" only beside Little Miss Amelia, a smaller bunny of the same kind.
   - **Sophia:** a hot-pink sea otter lying flat, with a cream face, a large black nose, round black eyes and flippers.
   - **Breadcat:** a slice of bread with a darker crust, two small ears, three whiskers a side, dot eyes and pink cheeks.
   - **Huggy:** a flat pastel tie-dye alien (pink, yellow, blue) with two long drooping ears, closed crescent eyes and one wide line of a smile.
   - **Zoey:** a shaggy cream-white dog, eyes half hidden under the fur, a black nose and flop ears.
   - **Floppy:** a big light-pink bunny, about twice Chocolate's height seated, with very long ears lined a darker pink and long legs.
   - **Cinnamon:** an egg-shaped light-brown bear with no neck, tiny round ears, a tan belly patch and an open pink mouth.
   - **Snowy:** no photo yet. Ben: "a white version of this face. He's kind of hunched over a bit", of `graygray-snowy-face-reference.png`, a gray bear of the same make: a broad soft head, a large round pale muzzle that sticks out, a small brown nose at its top, a short smile line, and small dark eyes set wide above the muzzle. Snowy is that in white, big, and hunched.
   - **Beijo:** an orange tabby with a white chest and muzzle, green eyes and a pink nose. The one real animal.
   - **Stripey:** an orange tiger with black stripes, white ear tufts and a white muzzle.
   - **Chocolate:** a dark brown bear with a wide lighter-brown muzzle. His eyes are small, dark and close above the muzzle, and nearly lost in the fur: the drawing will need to make them lighter or ring them.
   - **Jizo:** a gray-brown dog with a white muzzle, chest and legs, a black nose and flop ears.
   - **Squirrel (renamed from Ketchup, 2026-11-28):** the plush squirrel; the art stands as Ben drew it, unchanged by the rename.

   > **Corrected 2026-11-28 (Ben):** the noise creature was called Ketchup and described as a red bottle; it is Squirrel now, and only the name changed.

   **In reserve: Little Miss Amelia** (rulings ▸ Forty-second round 9). Like Big Miss Amelia but smaller and light gray, with an alter ego, Trash Friend, who looks the same (Ben: "Trash Friend looks like a smaller BMA"). At 16 pixels in four shades she would read as Big Miss Amelia's twin, so if she joins, her drawing needs a mark of its own. She is not in the fifteen; Ben would add her to fill out a family, on drums.

   **The two pulse rows share the pulse family's five** (rulings ▸ Thirty-sixth round 35): any of them can sing lead or harmony, and a creature is in one slot at a time, so the one in the other pulse row shows as taken. Five candidates fit a chooser row at 16 pixels. By arithmetic, fifteen 16 × 16 candidates are 60 tiles and the four 32 × 32 players on stage are 64 for each pose. The placeholder art (a frog, bunnies, a cat, a chick, an alien, bears, a hippo, an elephant, a ghost) stands in until the real ones are drawn. Two things to settle then: several of these are known by their color (hot pink, light pink, yellow, brown), which four shades of gray cannot show, and Ben held color until `ldh` supports the Game Boy Color (rulings ▸ Thirty-sixth round 34; [backlog](backlog.md)); and Breadcat should be drawn as the family's own bread cat, not as the branded character the toy is.
6. **The chooser of the whole band ("Pick your band") opens when a new song is started;** after that a creature is swapped in its own flair screen.

## Open

1. **A song view** that chains patterns is not in the first cut (rulings ▸ Thirty-sixth round 5).
2. **The creatures' art,** and the tile fonts. Each creature keeps a margin inside its 32 × 32 cell (rulings ▸ Thirty-sixth round 20); the placeholder elephant and bear run to the edge.
3. **How the app changes screens, and how flair reaches a creature** (leaf `uBdrg8`). Spike S13 settled the rolls (91 fixed tiles) and found two gaps ([finding](2026-11-10-spike-s13-tile-census.md)): the five screens need about 700 background tiles and one scene has 256, so only the band view and the creature view share a scene; and nothing in the design changed a sprite's pixels at run time, which flair needs. Ben ruled both (rulings ▸ Thirty-seventh round): the chooser, the song's options and flair are scenes reached by a seamless change that brings their tiles in a few a tick, and flair is a swap of tiles by parts, each creature's hat and accessory stored in ROM as versions of the tiles they draw in. Neither is in the design parts yet.
4. **The kernel.** [design/05-kernel-sequencer.md](design/05-kernel-sequencer.md), Revision 2 and after, is redesigned to this interface: the song, the engine, playing a note in, flair and the tricks. Ben ruled its five questions (open questions 86 to 90; rulings ▸ Thirty-sixth round 25 to 29): it is `std.sequencer` (applied in Revision 4); the bodies already matched the other four.
