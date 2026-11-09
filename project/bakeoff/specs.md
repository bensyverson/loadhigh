# Bake-off reference games

Five small games, each chosen to stress a different part of what a Game Boy game must express. Every notation in the bake-off implements all five from these specs. Plan: [../2026-11-07-notation-bakeoff-plan.md](../2026-11-07-notation-bakeoff-plan.md).

## Conventions shared by every game

- **Screen** 160×144 px = 20×18 tiles of 8×8. Coordinates are screen pixels, origin top left, unless stated.
- **Frame**: 60 per second. "Per frame" quantities happen once each frame.
- **Buttons**: Up, Down, Left, Right, A, B, Start, Select. **pressed** means it went down this frame (edge); **held** means it is down this frame.
- **Fractional values** (e.g. 0.25 px/frame) mean the notation must represent subpixel quantities somehow; how is the notation's choice.
- **Art and audio are by name only.** `sprite player 16x16 (idle, run1, run2, jump)` means a sprite sheet exists with those frames. `sfx blip` means a sound effect exists. Each notation decides how to *refer* to them; nobody draws pixels here. Sprite frames face right; facing left is a horizontal flip.
- **Text** uses a built-in 8×8 font on the background or window layer.
- **Random** means a deterministic pseudo-random source; the reference interpreter and the ROM must agree on it.
- **Target** is DMG unless the game says otherwise.

> **Corrections (2026-11-07, after round 1).** (1) A HUD "on the window layer at the top" (games 3 and 5) is not directly possible: the hardware window covers from a row *down* to the bottom. Read every top HUD as a non-scrolling band provided by the runtime (`hud(top, rows)` in common.md), which costs a mid-frame split. (2) In game 5's wave table, spawn x is the sprite's left edge; the V wave's numbers are therefore slightly off-center, which is acceptable. (3) Positions don't fit the original `fx` type; see common.md's revised number types.

Acceptance behaviors are numbered (P1, S1, …). They are written as observable facts so they can become game-level tests: given a state and an input sequence, after N frames, X is true.

---

## 1. Pong — the minimum

Stresses: the frame loop, simple physics, score, screen flow. The floor every notation must clear compactly.

**Screens.** Title → Play → Result → Title.

- **Title**: text "PONG" centered on row 6, "PRESS START" on row 12. Start → Play.
- **Play**: row 0 shows the scores as `P1 n   CPU n` (exact layout free). The field is rows 1–17 (y 8–143).
- **Result**: "YOU WIN" or "CPU WINS" centered. Start → Title.

**Entities.**

- **Player paddle** 8×24, x = 8, starts vertically centered in the field. Up/Down held moves it 2 px/frame, clamped to the field.
- **CPU paddle** 8×24, x = 144. Each frame it moves 1 px toward the ball's center y, unless already within 4 px of it. Clamped to the field.
- **Ball** 8×8. Velocity (vx, vy), integers.

**Rules.**

- A serve places the ball at the field center with vx = ±1 toward the player who lost the last point (toward the player for the first serve), vy = +1 or −1 at random. The ball waits 60 frames before moving.
- Ball moves by (vx, vy) each frame. Hitting the field's top or bottom edge negates vy (`sfx bloop`).
- Ball overlapping a paddle while moving toward it negates vx (`sfx blip`) and counts a **rally hit**. Every 4 rally hits within one point, |vx| increases by 1, to a maximum of 3. Rally hits reset each serve.
- Ball fully past the left edge: CPU scores. Past the right edge: player scores. `sfx point`, then serve.
- First to 5 → Result.

**Acceptance.**

- **P1** Title shows "PONG"; pressing Start reaches Play within 1 frame.
- **P2** Holding Up for 200 frames leaves the player paddle's top at y = 8.
- **P3** After a serve the ball does not move for 60 frames, then moves 1 px horizontally per frame.
- **P4** A ball at y = 8 moving up has vy = +1 on the next frame and `sfx bloop` plays.
- **P5** After the 4th rally hit of a point, |vx| = 2; after the 12th, |vx| = 3; it never exceeds 3.
- **P6** When the ball exits left, the CPU's score increments and the next serve heads toward the player.
- **P7** The fifth point for the player shows "YOU WIN"; Start then shows the title.

---

## 2. Sokoban — grid rules, levels, undo

Stresses: tile-grid logic, level data, discrete turn-based input, an undo history.

**Levels** (each tile is 16×16 px = 2×2 hardware tiles; a level is at most 10×8 cells and is centered on the screen below a one-row HUD). Legend: `#` wall, `.` target, `$` crate, `*` crate on target, `@` player, `+` player on target, space = floor.

```
level 1        level 2         level 3
#####          ######          #######
#@$.#          #    #          #.  # #
#####          # #@ #          #.$   #
               # $* #          #.## $#
               # .* #          #  $ @#
               #    #          #######
               ######
```

**Rules.**

- Direction **pressed** (not held) attempts one move. Moving into floor or target moves the player. Moving into a crate pushes it one cell if the cell beyond is floor or target; otherwise nothing happens. Walls block.
- The player sprite faces the last attempted direction (`sprite hero 16x16 (down, up, side)`; side flips for left).
- Each successful move increments the move counter, shown in the HUD with the level number: `L1  MOVES 12`.
- **B** undoes the last successful move (player and any pushed crate return; the counter decrements). At least 64 moves of history; beyond that the oldest are forgotten.
- **Select** restarts the level.
- When every crate is on a target: banner "CLEAR" for 90 frames, input ignored, then the next level. After level 3: "THE END" screen; Start → level 1.
- Push plays `sfx push`; a blocked move plays `sfx bump`.

**Acceptance.**

- **S1** Level 1, press Right: crate moves onto the target, the level is clear, "CLEAR" shows.
- **S2** Holding Right for 30 frames moves the player at most one cell.
- **S3** Pushing a crate into a wall or another crate changes nothing, plays `sfx bump`, and does not count a move.
- **S4** After any sequence of n successful moves (n ≤ 64), n presses of B restore the level's initial state exactly, and the counter reads 0.
- **S5** Select restores the initial state and clears the undo history.
- **S6** After level 3 is cleared and the banner ends, "THE END" shows.

---

## 3. One-screen platformer — physics and feel

Stresses: subpixel physics, tile collision, animation states, enemies, lives, a window-layer HUD. The genre where "game feel" lives in exact numbers.

**Map.** One 20×17-tile screen (rows 1–17; row 0 is the HUD on the window layer: `♥3  ●2/8`). The map is authored as data: solid blocks `#`, one-way platforms `=` (solid only from above), spikes `^`, coins `o` (8 of them), exit door `D` (2 tiles tall), player start `@`, walker start `w` (2 of them). Each notation includes an example map literal of its own; layout is free so long as all features appear.

**Player** (`sprite hero 16x16 (idle, run1, run2, jump, fall, dead)`), hitbox 12×15.

- Horizontal: Left/Right held accelerates 0.125 px/f² up to 1.5 px/f; with neither held, decelerate 0.25 px/f² to 0.
- Vertical: gravity 0.25 px/f², terminal 4 px/f. Each frame, velocities update first, then position moves by the new velocity.
- **Jump**: A pressed while grounded or within 6 frames of leaving a ledge (coyote time) sets vy = −4. Releasing A while vy < −1 sets vy = −1 (variable jump height). A pressed up to 4 frames *before* landing still jumps on landing (jump buffer).
- Collision against `#` from all sides; against `=` only when falling and the player's feet were above the platform last frame.
- Animation: grounded and still → idle; grounded and moving → alternate run1/run2 every 8 frames; rising → jump; falling → fall. Faces the direction of the last horizontal input.

**Walkers** (`sprite walker 16x16 (walk1, walk2, squashed)`): move 0.5 px/f, reversing at walls and at ledges (never walk off). Contact with the player: if the player is falling and the player's bottom is within 4 px of the walker's top, the walker is squashed (shows `squashed` for 30 frames, then disappears), the player bounces (vy = −3), `sfx stomp`. Any other contact kills the player.

**Coins**: touching one removes it, increments the count, `sfx coin`. When all 8 are collected the door opens (door tiles change to `door_open`), `sfx open`.

**Death**: from spikes or a walker. The player shows `dead`, input stops, and the player jumps up (vy = −3) and falls through everything off-screen; 90 frames after death, lives decrement. If lives remain, the player respawns at the start; collected coins and squashed walkers stay as they are. At 0 lives: "GAME OVER", Start restarts the whole game.

**Win**: touching the open door shows "YOU WIN". Start restarts.

**Acceptance.**

- **F1** From standing, holding Right for 12 frames reaches vx = 1.5 and it never exceeds 1.5.
- **F2** A full jump from flat ground (A held) rises exactly 34 px at its apex: the jump frame sets vy = −4 (instead of applying gravity) and moves 4 px; each later frame adds 0.25 then moves, so 4 + 3.75 + … + 0.25 = 34. The notation's arithmetic must reproduce this exactly.
- **F3** Tapping A for 1 frame produces a lower apex than holding it.
- **F4** Walking off a ledge and pressing A on the 5th frame after leaving it jumps; on the 7th frame it does not.
- **F5** Landing on a walker from above squashes it and bounces the player; touching it from the side kills the player.
- **F6** Collecting the 8th coin changes the door to `door_open`; touching it shows "YOU WIN".
- **F7** Dying with 1 life left shows "GAME OVER" after the death sequence.
- **F8** Falling onto `=` from above lands; jumping up through it from below does not collide.

---

## 4. Top-down adventure room — scripting, dialogue, flags, transitions, DMG/GBC

Stresses: sequential scripts (NPC wandering, typed-out text), dialogue with a choice, persistent flags, room transitions with fades, and target differences between DMG and GBC.

**Rooms.** Two rooms, 20×16 tiles each (rows 0–15 of the background; the window layer is used for dialogue). Room tiles: `wall`, `floor`, `door_locked`, `door_open`, `sign`, `grass` (decorative). Each notation authors both rooms as data.

- **Room 1**: walls around the edge, a locked door in the middle of the top wall, the player start, the NPC (Old Man) start.
- **Room 2**: walls, a doorway back down to room 1 at the bottom, a sign.

**Player** (`sprite hero 16x16 (down1, down2, up1, up2, side1, side2)`): d-pad held moves 1 px/f in 4 directions (no diagonals; the most recently pressed direction wins), blocked by walls, the NPC, and the locked door. Two-frame walk cycle every 8 frames while moving; faces last direction.

**Old Man** (`sprite oldman 16x16 (down, up, side)`): wanders. Loop: wait a random 90–120 frames, pick a random direction, walk 16 px at 0.5 px/f unless the next step is blocked (then stop early). Freezes while dialogue is open.

**Dialogue.** The window slides up to cover the bottom 4 rows (instant is acceptable). Text prints one character every 2 frames; holding A prints the rest of the page immediately. When a page is full, a blinking ▼ appears; A advances. While dialogue is open, nothing else moves.

**Talking.** A pressed while facing the Old Man, within 4 px:

- First time: "It's dangerous to go alone." / "Want my key?" with a choice `YES` / `NO` (Left/Right moves the cursor; A picks).
  - YES: "Take this KEY." Sets flag `has_key`. `sfx item`.
  - NO: "Suit yourself." Next time he asks again.
- After the key has been given: "Good luck."

**Door.** Walking into the locked door with `has_key` changes it to `door_open` (`sfx unlock`), and it stays open for the rest of the game. Walking through the open door: fade to white over 16 frames, load room 2 with the player at its bottom doorway facing up, fade in over 16 frames. Walking down through room 2's doorway returns to room 1 below the door, same fades. Flags and the door's state survive the trip.

**Sign** in room 2, A while facing it: "THE END?" (one page).

**GBC.** The same ROM runs on both. On GBC, the floor is green, walls brown, the hero uses a blue palette and the Old Man a red one. On DMG, everything uses the default four grays. Fades work on both.

**Acceptance.**

- **A1** Walking into a wall for 60 frames leaves the player touching it, not overlapping it.
- **A2** With dialogue open, the Old Man and player do not move for 300 frames of held d-pad input.
- **A3** Choosing NO, then talking again, asks the question again; choosing YES gives the key, and talking again says "Good luck."
- **A4** Without the key the door blocks; with it, the door opens and stays open after visiting room 2 and returning.
- **A5** Room transitions take 32 frames ± 4 and the player arrives facing away from the door.
  > **Corrected 2026-11-08** (rulings ▸ Twelfth round 17): was "32 frames ± 2". A `cut fade 16 { goto X }` is 34 frames, at the old bound's edge, and 36 when the cut also loads tiles (S3(e)); ± 4 covers both.
- **A6** On GBC the hero's palette differs from the Old Man's; on DMG both use the same gray palette.
- **A7** The page "It's dangerous to go alone." fully prints in 54 frames ± 2 without A held, and immediately when A is held.

---

## 5. Vertical shmup — pools, waves, patterns, the sprite budget

Stresses: object pools, time-scripted spawns, movement patterns, aiming, a boss with phases, scrolling, and the hardware limit of 10 sprites per scanline.

**Screen.** Background is a star field 32 tiles tall, scrolling down 0.5 px/f, looping forever. The window layer shows a one-row HUD at the top: `SCORE 001200  ♥♥♥`.

**Player** (`sprite ship 16x16 (center, bank)`): d-pad held moves 1.5 px/f in 8 directions (diagonals are not normalized), clamped to the screen below the HUD. `bank` frame while moving horizontally, flipped for left. A held fires a shot every 8 frames, max 4 player shots on screen (`sprite shot 8x8`, moves up 4 px/f, removed off-screen), `sfx shoot`. Hitbox 4×4 at the ship's center. 3 lives. On hit: explosion, then respawn at bottom center, invulnerable for 120 frames (blinks every 4 frames). 0 lives: "GAME OVER", Start restarts.

**Enemies** (pool: at most 8 at once; enemy bullets: at most 12 at once, `sprite ebullet 8x8`, removed off-screen):

- **dart** (`sprite dart 16x16`), 1 HP, 100 pts: enters from the top, moves down 1 px/f, x follows a sine wave of amplitude 24 px and period 120 frames around its spawn x.
- **turret** (`sprite turret 16x16`), 4 HP, 300 pts: drifts down 0.25 px/f; every 45 frames fires one bullet aimed at the player at 1.5 px/f (aiming may quantize to 16 or more directions).
- **boss** (`sprite boss 32x32`), 30 HP, 5000 pts: enters from the top to y = 24 over 120 frames, then moves left/right across the screen at 0.5 px/f, turning at the edges. Phase 1 (HP > 15): every 60 frames, one aimed bullet. Phase 2 (HP ≤ 15): every 40 frames, a 3-way spread (aimed, ±20°), and speed 1 px/f. Flashes on hit (one frame using a palette swap).
- Shots hitting an enemy remove the shot and deal 1 damage; at 0 HP the enemy explodes (`sprite boom 16x16 (f1..f4)`, 4 frames each), `sfx boom`, score added. Enemies and bullets touching the player's hitbox hit the player (unless invulnerable).

**Waves** (time from stage start, in frames; a wave waits until the previous one's enemies are all gone *or* its time has come, whichever is later):

| t | spawn |
|---|---|
| 60 | 5 darts at x = 24, 48, 72, 96, 120, spaced 20 frames apart |
| 360 | 2 turrets at x = 40 and 120 |
| 600 | 5 darts in a V: x = 80 first, then 64/96, then 48/112, 15 frames apart |
| 900 | boss |

Boss defeated → "STAGE CLEAR" for 180 frames → Title. **Title**: "STARFALL" / "PRESS START". **Start** during play pauses ("PAUSE"), Start again resumes.

**Sprite budget.** More than 10 sprites on one scanline must not make any object permanently invisible: rotate the sprite drawing priority each frame (flicker) so every object is drawn at least every other frame.

**Acceptance.**

- **H1** Holding A for 60 frames fires shots on frames 0, 8, 16, …, and never more than 4 exist at once.
- **H2** At t = 60 + 4·20 the fifth dart of wave 1 spawns; each dart's x stays within its spawn x ± 24.
- **H3** A turret's bullet travels toward the player's position at the moment it fired (direction error ≤ 360°/16).
- **H4** Wave 3 does not start before wave 2's turrets are gone, even after t = 600.
- **H5** The boss switches to the 3-way spread once its HP is ≤ 15.
- **H6** With 12 enemy bullets in a horizontal line, each is drawn in at least one of every two consecutive frames.
- **H7** After being hit, the player cannot be hit again for 120 frames.
- **H8** Pausing for 300 frames does not advance the wave clock.

---

# Round 2 (added 2026-11-07)

Games 6–9 cover pressures round 1 missed: maps larger than the screen, menus and data-heavy turn-based play, saving, a background-tile playfield, the link cable, and mid-frame (raster) effects. Round 1's spec errors are fixed in place above only where they affected correctness. Positions in round 2 are sprite top-left unless stated.

## 6. Scrolling platformer — camera, streaming, banking

Stresses: a world wider than the hardware's 32×32 background map, so columns must be streamed in as the camera moves within the per-frame VRAM write budget; level data large enough to live in switchable ROM banks; persistent changes to a streamed map; spawning by camera position; moving platforms.

Everything in game 3 (the player's physics, walkers, coins, lives, death) holds unless changed here.

- **Levels.** Two levels, each 128×17 tiles, authored as map literals (abbreviated literals with a repeat syntax are fine). The HUD is a band at the top, as in game 3. Level 2 is reached by touching level 1's exit door; it needs no coins. Each level's data, tiles included, is assumed too large to share one ROM bank with the code; how the notation says so (or whether the toolchain decides) is its choice.
- **Camera.** Horizontal only. It keeps the player's center between screen x 64 and 96 (a dead zone), clamped so it never shows past either end of the level.
- **Streaming.** Every column the camera reveals is already correct on the frame it first appears: no garbage, no pop-in. The player's maximum speed is 1.5 px/f; walkers and the camera can never outrun the streaming.
- **Coins** are map tiles. A collected coin stays gone when its column scrolls off-screen and back.
- **Spawning.** A walker's spawn cell activates when its column comes within 2 tiles of the screen's right edge, and its walker is removed when it falls 4 tiles behind the left edge. A walker that was squashed never respawns; one that was removed by distance respawns at its spawn cell next time.
- **Moving platforms** (`sprite lift 24x8`): a lift moves back and forth between two points, given in the map, at 0.5 px/f. A player standing on it is carried with it, horizontally and vertically, and can run and jump while riding.
- **Checkpoint** (`C` in the map): touching it sets the respawn point for that level.
- **Animated water** (`~`, deadly, like spikes): its tile graphic cycles through 4 frames every 16 frames, for every water tile at once.

**Acceptance.**

- **X1** With the player running right from the level start, the camera does not move until the player's center passes screen x 96, then keeps it at 96.
- **X2** Over a full run of level 1 at maximum speed, no frame shows a column whose tiles disagree with the map (a gbcli screenshot diff against the map, frame by frame).
- **X3** Collecting a coin, running 40 tiles right, and returning shows the coin still gone.
- **X4** A walker removed by distance reappears at its spawn cell when the camera returns; a squashed one does not.
- **X5** Standing still on a moving lift for 120 frames keeps the player on it, and the player's x changes with the lift.
- **X6** Dying after touching the checkpoint respawns the player there.
- **X7** No frame writes more tiles to VRAM than the runtime's per-frame budget (gbcli's profiler reports it).

## 7. RPG slice — overworld, menus, battle, data tables, saving

Stresses: a world scrolling in both axes, grid movement, menus and cursors, large data tables, formulas, turn order, text built from numbers and names, and battery-backed saves.

**Title.** "NEW GAME" and, only if a valid save exists, "CONTINUE". Up/Down moves the cursor (wrapping), A picks.

**Overworld.** One 40×40-cell map (16×16 cells) scrolling in both axes; the camera centers on the hero, clamped at the edges. Cells: `wall`, `water` (blocking), `floor`, `grass`, `inn`, `save_crystal`, `town_floor`. The hero (`sprite hero 16x16 (down1, down2, up1, up2, side1, side2)`) moves cell to cell: pressing or holding a direction walks one full cell at 1 px/f (16 frames), and input is read again only on arrival. Blocked moves turn the hero without moving.

- **Encounters.** Each completed step onto `grass` has a 1-in-12 chance of starting a battle.
- **Inn.** Stepping onto `inn` opens a dialog: "Rest for 10G?" YES/NO. YES with enough gold restores all HP and MP and takes 10G; without enough gold: "Not enough gold."
- **Save crystal.** Stepping onto it: "Save?" YES/NO. YES writes the save.
- **Start** opens a status menu over the overworld showing each party member's name, level, HP/max and MP/max, plus gold and potions. B or Start closes it.

**Party.** Two members, from this table (stats at level 1; each level adds the growth row):

| | HP | MP | ATK | DEF | SPD | growth (HP MP ATK DEF SPD) |
|---|---|---|---|---|---|---|
| HERO | 30 | 0 | 8 | 5 | 6 | 6 0 2 2 1 |
| MAGE | 20 | 12 | 4 | 3 | 8 | 3 3 1 1 2 |

XP needed for levels 2–5: 10, 30, 60, 100. Level 5 is the cap. The party starts with 20G and 3 potions.

**Enemies** (`sprite`s drawn as background tiles in the battle scene, 48×48):

| | HP | ATK | DEF | SPD | XP | G |
|---|---|---|---|---|---|---|
| SLIME | 12 | 5 | 2 | 3 | 3 | 2 |
| BAT | 9 | 6 | 1 | 9 | 4 | 3 |
| GOLEM | 30 | 9 | 7 | 2 | 12 | 10 |

A battle has 1–3 enemies, chosen by `rand`: count 1–3, each kind SLIME 50%, BAT 35%, GOLEM 15%. Same kinds are named "SLIME A", "SLIME B".

**Battle.**

- **Transition**: the screen flashes 3 times (palette inversion, 4 frames each), then the battle scene. Enemies along the top, the party's HP/MP in a box at the bottom, a message line above it.
- **Rounds.** At the start of each round, each living party member picks an action from a menu, FIGHT / MAGIC / ITEM / RUN, with a target menu where needed (Left/Right among living enemies, or Up/Down among party members). B goes back a step. Then everyone living acts in SPD order, highest first; ties go to the party, then to table order.
- **FIGHT**: damage = max(1, ATK × 2 − DEF + rand(0, ATK / 4)), integer division. A target that died earlier in the round is replaced by the next living enemy.
- **MAGIC** (MAGE only): FIRE, 4 MP, 10 + rand(0, 4) damage to every living enemy, ignoring DEF; HEAL, 3 MP, restores 20 HP to one ally, up to max. Without enough MP the menu shows "Not enough MP." and the choice is not taken.
- **ITEM**: a potion restores 30 HP to one ally. With 0 potions the item can't be chosen.
- **RUN**: 50% chance; on success, back to the overworld. On failure, "Couldn't escape!" and the round continues.
- **Enemies** always FIGHT a random living party member.
- **Messages** for every action, for example "SLIME A attacks! HERO takes 5 damage.", shown in a message box of at least 3 rows (messages wrap). Each holds for 40 frames or until A is pressed.

  > **Correction (2026-11-07, ruled in [../2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md) ▸ open question 10).** The example read "HERO takes 7 damage." and the layout said "a message line". A SLIME's FIGHT on a level-1 HERO is 5 × 2 − 5 + rand(0, 1) = 5 or 6, so 7 cannot happen (rpg/strain.md ▸ Spec numbers that don't add up); and the example is 37 characters on a 20-column screen, so a single line cannot hold it. The example now uses a reachable number and the box is at least 3 rows.
- **Death**: a member at 0 HP is down, skips turns, and can't be targeted by enemies, healed or given potions.
- **Victory**: "Won! 7 XP, 5G." Each living member gets the full XP. A level-up shows "HERO is now level 2!"
- **Defeat**: "The party fell..." then back to the title. Nothing since the last save is kept.

**Saving.** Battery-backed cartridge RAM (SRAM). A save holds the hero's cell, each member's level, XP, HP and MP, gold, potions, and a checksum. A save whose checksum fails is treated as absent.

**Acceptance.**

- **R1** For a fixed `rand` seed and input sequence, a battle's every message and number is identical between the reference interpreter and the ROM.
- **R2** With HERO SPD 6, MAGE SPD 8 and a BAT (SPD 9), the order is BAT, MAGE, HERO.
- **R3** The FIGHT/MAGIC/ITEM/RUN cursor wraps from RUN to FIGHT.
- **R4** Saving, power-cycling, and choosing CONTINUE restores every saved field exactly. Flipping one byte in SRAM hides CONTINUE.
- **R5** 1,000 steps on `floor` start no battle. Over 1,200 steps on `grass`, between 60 and 140 battles start.
- **R6** Reaching 10 XP raises HERO to level 2 with HP max 36 and ATK 10.
- **R7** Choosing FIRE with 3 MP shows "Not enough MP." and returns to the MAGIC menu without using the MAGE's turn.

## 8. Falling blocks — background-tile playfield, timing tables, link cable

Stresses: a playfield that lives in background tiles, not sprites; frame-exact input timing; a shuffled randomizer; line-clear animation within the VRAM write budget; and two-player play over the link cable.

**Field.** 10 columns × 18 rows of 8×8 blocks on the background, at screen columns 1–10. The side panel shows NEXT (a preview of the next piece), SCORE, LEVEL and LINES. The seven pieces (I O T S Z J L) each have their own block tile. The falling piece may be drawn as sprites or background tiles; the settled stack must be background tiles.

**Pieces.**

- **Randomizer**: a 7-bag. The seven pieces are shuffled, dealt in order, then reshuffled.
- **Spawning**: pieces spawn with their bounding box at columns 3–6 (zero-based), top row 0. If a new piece overlaps the stack, the game is over ("GAME OVER", Start → title).
- **Rotation**: A rotates clockwise, B counterclockwise, about the piece's fixed rotation center. If the rotated piece collides, try shifting it 1 left, then 1 right; if both collide, the rotation fails.
- **Horizontal**: Left/Right moves one column on press. Held, it moves again after 16 frames, then every 6 frames (delayed auto-shift).
- **Gravity**: the piece falls one row every G frames. G by level: 0→48, 1→43, 2→38, 3→33, 4→28, 5→23, 6→18, 7→13, 8→8, 9→6, 10+→5.
- **Soft drop**: holding Down falls one row every 2 frames (if that is faster than G), scoring 1 point per row.
- **Lock**: a piece that can't fall locks 30 frames after it first touched down. A successful move or rotation resets the timer, at most 8 times per piece.

**Lines.** Full rows flash (alternating the row's tiles with blank, every 4 frames, 3 times), then are removed, and the rows above drop. Score: 40 / 100 / 300 / 1200 for 1–4 lines, times (level + 1). The level rises every 10 lines.

**Two-player link mode** (title option "2P", needing a second Game Boy on the link cable).

- Both units start from the same randomizer seed, which the first unit to press Start sends.
- Each unit plays its own field.
- Clearing 2, 3 or 4 lines sends 1, 2 or 4 garbage rows to the opponent. They rise from the bottom of the opponent's field before its next piece spawns, each with one gap at a random column.
- The first to top out loses: "YOU WIN" / "YOU LOSE" on the respective screens.
- The units exchange one byte per frame over the link; the notation decides what the bytes mean. Both units must agree on every garbage row.

**Acceptance.**

- **T1** In any run, the pieces at positions 7k to 7k+6 are a permutation of the seven.
- **T2** Holding Right from frame 0 moves the piece on frames 0, 16, 22, 28, …
- **T3** At level 2, clearing 4 lines at once adds 3600.
- **T4** A piece resting on the stack, nudged left and right every 20 frames, locks after its 8th reset plus 30 frames.
- **T5** During a 4-line clear, no frame exceeds the VRAM write budget, and the playfield is never visibly torn.
- **T6** In link mode, clearing 4 lines adds exactly 4 garbage rows to the opponent's field, and both units' records of the gap columns agree.
- **T7** At level 0 with no input, a piece falls exactly one row every 48 frames.

## 9. Raster effects — the ceiling probe

Stresses: changing hardware registers partway down the screen, per scanline, with hard cycle limits. This isn't a full game. It's a probe of what the language can say about the frame *as it is drawn*, and where it must hand off to an escape hatch. Writing `CANNOT` is a legitimate answer here, provided the escape hatch is shown.

**Title screen: wavy water.** The background shows a title picture. Below screen line 96 the water ripples: each line's horizontal scroll is `2 × sin(line + t, 32)` px, where t is the frame count. Above line 96 nothing moves.

**Race: a pseudo-3D road.**

- **Status bar.** Lines 0–15 show a non-scrolling status bar: lap time `0'00"00` (minutes, seconds, hundredths) and speed.
- **Sky.** Lines 16–47 show distant mountains. They scroll horizontally at 1/4 the road's curve drift.
- **Road.** Lines 48–143. The road is a fixed background picture of a straight road. Each line's horizontal scroll is the road's curve offset for that line: offset(line) = curve × (143 − line)² / 256, where `curve` comes from the track.

  > **Correction (2026-11-07, ruled in [../2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md) ▸ open question 10).** The formula read `(line − 48)²`, which is zero at the horizon and largest at the car's line, so the near road swung out from under the car and the far road stayed put, the opposite of a pseudo-3D road; with step curves the near road jumped 90 px in one frame at each segment boundary (raster/strain.md ▸ "Likely spec error"). `(143 − line)²` anchors the road at the car and bends it toward the horizon. Q2 is unchanged: it compares against this formula.
- **Track.** A table of segments, each a length in distance units and a curve value: straight 300 → curve 0; left 200 → −2; straight 150 → 0; right 250 → +3; straight 100 → 0. The lap is the table's total; 3 laps.
- **Car.** `sprite car 32x16`, at the bottom center. Up accelerates (+0.05 per frame, max 4 distance units per frame); with Up released it coasts down (−0.02). Left/Right steers the car's x by 1 px/f. On curves the road drifts the car outward by curve × speed / 8 px/f. Off the road edges, speed is capped at 1.
- **Rivals.** Two rival cars at fixed speeds of 2.5 and 3. Each is drawn with one of three sprite sizes (`rival_far 8x8`, `rival_mid 16x8`, `rival_near 32x16`), picked by its distance ahead of the player (more than 60, 20–60, or less than 20 units). Their screen y comes from the same perspective as the road.
- **Finish.** After 3 laps, "FINISH" and the total time; Start → title.

**Acceptance.**

- **Q1** The status bar's pixels are identical in every frame of a lap, apart from the digits.
- **Q2** On a curve, the scroll that line 120 shows equals the formula's offset(120) exactly (gbcli can read the registers line by line).
- **Q3** No SCX write lands during a line's pixel transfer (mode 3), so no line is torn (gbcli's cycle-exact trace). A write during HBlank (mode 0) or the following line's OAM scan (mode 2) is correct.

  > **Correction (2026-11-07, ruled in [../2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md) ▸ open question 10).** Q3 read "no scroll write lands outside the horizontal blank". SCX's fine bits are read at the start of mode 3 (Pan Docs ▸ Scrolling, cited in raster/strain.md ▸ "Q3's wording is stricter than the hardware"), so a write that slips into the next line's mode 2 tears nothing, and the old wording failed runs that looked perfect. The criterion is now the hardware's.
- **Q4** Each line of the title water matches its formula in every frame.
- **Q5** The total time after 3 laps, with Up held throughout and no steering, is identical between the reference interpreter and the ROM.
