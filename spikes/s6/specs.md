# S6 game specs: Bricks, Crossing and Hornets

Written by the main thread on 2026-11-08, after the S6 freeze (`1612f8b`; spikes/s6/FREEZE.md), for S6(2) (job leaf `EeOOjp`). No agent sees this file before its S6(3) run. Each subject writes both games from the frozen primer alone. The shape follows project/bakeoff/specs.md.

## Conventions shared by both games

- **Screen** 160×144 px = 20×18 tiles of 8×8. Coordinates are screen pixels, origin top left.
- **Frame**: 60 per second. "Per frame" quantities happen once each frame.
- **Buttons**: Up, Down, Left, Right, A, B, Start, Select. **pressed** means it went down this frame; **held** means it is down this frame.
- **Fractional values** (such as 1.5 px/frame) must be represented exactly.
- **Art and audio are by name only.** `sprite ball 8x8 (b)` means a sheet with that frame exists; `sfx tick` means a sound exists. Nobody draws pixels.
- **Random** means the language's deterministic random source.
- **Target** is DMG.

Acceptance behaviors are numbered (K1, C1, …) and written as observable facts: given a state and an input sequence, after N frames, X is true.

---

## A. Bricks

A paddle at the bottom keeps a ball in play; the ball breaks the bricks it hits.

**Screens.** Title → Play → Over → Title.

- **Title**: "BRICKS" centered on row 5, "PRESS START" on row 11. Start → Play.
- **Play**: row 0 shows `SCORE n` at column 0 and `BALLS n` at column 12. The field is rows 1–17 (y 8–143), with walls at its left (x < 8), right (x ≥ 152) and top (y < 16) edges, drawn as background tiles.
- **Over**: "GAME OVER" on row 7 and `SCORE n` on row 9, centered. Start → Title.

**Art.** `sprite paddle 24x8 (p)`, `sprite ball 8x8 (b)`, tiles `wall`, `floor`, `brick_red`, `brick_green`, `brick_blue`. Sounds `sfx bounce`, `sfx crack`, `sfx lose`.

**Entities.**

- **Paddle** 24×8 at y = 128, starting centered (x = 68). Left/Right held moves it 2 px/frame, clamped between the walls (8 ≤ x ≤ 128).
- **Ball** 8×8, velocity (vx, vy) in px/frame. It starts each life resting on the paddle's center (x = paddle x + 8, y = 120) and moves with the paddle until A is pressed, which launches it with (vx, vy) = (1, −1.5).
- **Bricks**: background tiles, one 8×8 tile per brick, in rows 3–6 (y 24–55), columns 1–18. Row 3 is red, rows 4–5 green, row 6 blue: 72 bricks.

**Rules.**

- The ball moves by (vx, vy) each frame. Hitting a wall negates the matching component (`sfx bounce`).
- **Bricks.** When the cell under the ball's center holds a brick, the brick is removed (the cell becomes `floor`), `sfx crack` plays, and vy is negated; at most one brick breaks per frame. Red is worth 30 points, green 20, blue 10.
- **Paddle.** The ball overlapping the paddle while moving down bounces up (`sfx bounce`): vy becomes −1.5, and vx depends on where it struck, measured from the ball's center to the paddle's left edge: 0–7 px gives vx = −1.5, 8–15 gives −0.5 or +0.5 keeping the sign vx had, 16–23 gives +1.5.
- **Losing a ball.** The ball fully below y = 144 is lost (`sfx lose`); BALLS decreases by 1. With balls left, the next ball rests on the paddle. At 0 → Over.
- **Clearing.** When the last brick breaks, all 72 return, the ball rests on the paddle, and vy's magnitude on later paddle bounces is 2 instead of 1.5 (once per clear, no further increase).
- Play starts with 3 balls and score 0.

**Acceptance.**

- **K1** Title shows "BRICKS"; pressing Start reaches Play within 1 frame, with `BALLS 3` and `SCORE 0`.
- **K2** Holding Right for 100 frames from the start leaves the paddle at x = 128; the resting ball's x is then 136.
- **K3** After A, the ball's y decreases by 1.5 each frame until its first collision.
- **K4** A ball moving up whose center enters a red brick's cell removes that one cell, adds 30 to the score and plays `sfx crack`; its vy is positive on the next frame.
- **K5** A ball striking the paddle 2 px from its left edge leaves with vx = −1.5 and vy = −1.5.
- **K6** Letting the first ball fall leaves `BALLS 2`, and the next ball does not move until A is pressed.
- **K7** Losing the third ball reaches Over, which shows the final score.
- **K8** Breaking the 72nd brick redraws all 72 and a later paddle bounce leaves with vy = −2.

---

## B. Crossing

A hopper crosses lanes of traffic, then rides logs over a river to reach one of the homes at the top.

**Screens.** Title → Play → Over → Title.

- **Title**: "CROSSING" centered on row 5, "PRESS START" on row 11. Start → Play.
- **Play**: row 0 shows `SCORE n` at column 0, `L n` (lives) at column 12 and `T n` (the timer) at column 16. (**Revised 2026-11-09:** was `SCORE n`, `LIVES n` and `TIME n` with no columns, which needs at least 23 columns against the screen's 20; S6 finding ▸ CANNOT.) Below it are eight 16-px lanes (the lane table), then an 8-px grass verge at y 136–143.
- **Over**: "GAME OVER" on row 7 and `SCORE n` on row 9, centered. Start → Title.

**Lane table** (each lane 16 px tall, y is the lane's top):

| lane | y | kind | moves | speed (px/frame) | objects |
|---|---|---|---|---|---|
| homes | 8 | home bank | — | — | 4 homes at x 16, 56, 96, 136, each 16 px wide; the rest is hedge |
| river 1 | 24 | logs | right | 0.5 | 2 logs 32×16 |
| river 2 | 40 | logs | left | 1 | 2 logs 32×16 |
| bank | 56 | safe | — | — | — |
| road 1 | 72 | cars | left | 1 | 2 cars 16×16 |
| road 2 | 88 | trucks | right | 0.5 | 2 trucks 32×16 |
| road 3 | 104 | cars | left | 1.5 | 2 cars 16×16 |
| start | 120 | safe | — | — | the hopper starts here |

**Art.** `sprite hopper 16x16 (sit, hop)`, `sprite car 16x16 (c)`, `sprite truck 32x16 (t)`, `sprite log 32x16 (l)`, tiles `hedge`, `home`, `home_full`, `water`, `grass`, `road`. Sounds `sfx hop`, `sfx splat`, `sfx splash`, `sfx home`.

**Entities.** (Every lane fits the sprite limits with the hopper in it: at most 10 objects on any line, 34 in all.) (**Revised 2026-11-09:** road 1 had 3 cars, evenly spaced 58⅔ px apart on its 176-px loop, a spacing no exact fraction gives and the conventions demand exact ones; Haiku wrote a CANNOT for it, S6 re-run finding ▸ What the inventions were. 2 cars sit 88 px apart, and the count was 36.)

- **Hopper** 16×16, starting at (72, 120), the start lane. A pressed direction starts a hop of exactly 16 px in that direction, taking 8 frames at 2 px/frame and showing frame `hop`, then `sit` (`sfx hop`). Presses during a hop are ignored. A hop that would leave the screen sideways (x < 0 or x > 144) or go below the start lane does nothing.
- **Traffic and logs** move by their lane's speed each frame and wrap: an object that has left the screen entirely on one side reappears just off the other side, so each lane is a loop 160 + the object's width px long. At Play start, a lane's objects are evenly spaced around its loop, the first at x = 0.

**Rules.**

- **Road.** The hopper overlapping a car or truck dies (`sfx splat`).
- **River.** Between hops, a hopper in a river lane must overlap a log by at least 8 px horizontally, or it dies (`sfx splash`); while on a log it moves with the log at the log's speed. Carried past either screen edge (x < 0 or x > 144), it dies.
- **Homes.** A hop that ends in the homes lane overlapping an empty home by at least 8 px fills it (the tiles become `home_full`), scores 50 plus 10 for every whole second left on the timer (`sfx home`), and returns the hopper to the start. A hop that ends on hedge or on a full home dies.
- **Timer.** `T` starts at 30 for each life and counts down one per 60 frames; at 0 the hopper dies.
- **Score.** 10 points for each hop that reaches a lane further up than any lane reached since this life began.
- **Dying** costs a life, shows the hopper with frame `sit` for 60 frames during which nothing else moves, then returns it to the start with a fresh timer. Play starts with 3 lives; dying at 1 life → Over.
- **Rounds.** When all 4 homes are full, they empty, and every lane's speed is multiplied by 1.5 (once; no further increase).

**Acceptance.**

- **C1** Title shows "CROSSING"; pressing Start reaches Play within 1 frame, with `L 3`, `T 30` and `SCORE 0`.
- **C2** One Up press moves the hopper's y from 120 to 104 over exactly 8 frames, and the score becomes 10.
- **C3** Pressing Up again on the 4th frame of a hop does nothing; the hop still ends 16 px up.
- **C4** A car in road 3 moves 1.5 px left each frame, and after leaving the left edge reappears at the right edge.
- **C5** A hopper overlapping a car loses a life: `L 2`, then after 60 frames it is back at (72, 120) with `T 30`.
- **C6** A hopper that lands on a river 2 log moves 1 px left per frame with it.
- **C7** A hopper that lands in a river lane with no log under it loses a life and plays `sfx splash`.
- **C8** Filling a home with 20 seconds left adds 250 to the score and turns that home's tiles to `home_full`.
- **C9** After the 4th home fills, all homes are empty and road 1's cars move 1.5 px per frame.
- **C10** Not moving for 30 seconds loses a life.

---

## C. Hornets

Added 2026-11-09 by the main thread, after the edition-2 freeze (`83e5da3`; spikes/s6/FREEZE.md), as the re-run's third unseen spec (rulings ▸ Fourteenth round 1; leaf `9QWfXU`). No agent saw it before its run.

A ship at the bottom shoots hornets that drift down and drop stings.

**Screens.** Title → Play → Over → Title.

- **Title**: "HORNETS" centered on row 5, "PRESS START" on row 11. Start → Play.
- **Play**: row 0 shows `SCORE n` at column 0 and `SHIPS n` at column 13. The field is rows 1–17 (y 8–143), all `sky` tiles.
- **Over**: "GAME OVER" on row 7 and `SCORE n` on row 9, centered. Start → Title.

**Art.** `sprite ship 16x16 (s)`, `sprite shot 8x8 (dot)`, `sprite hornet 16x16 (fly1, fly2)`, `sprite sting 8x8 (st)`, tile `sky`. Sounds `sfx zap`, `sfx pop`, `sfx boom`.

**Entities.**

- **Ship** 16×16 at y = 120, starting at x = 72. Left/Right held moves it 2 px/frame, clamped to 8 ≤ x ≤ 136. Pressing A fires a shot (`sfx zap`) unless 3 shots are already on screen.
- **Shot** 8×8, appears at (ship x + 4, 112) and moves up 4 px/frame; it is removed once its y < 8.
- **Hornet** 16×16, at most 4 at once, showing `fly1` and `fly2` alternately, 8 frames each. Every 40 frames of Play, if fewer than 4 are present and the ship is not recovering, one enters at y = 8 and a random x among 8, 16, …, 136, with vx randomly 1 or −1 and vy = 0.75. It moves by (vx, vy) each frame, negating vx when its x would leave 8 ≤ x ≤ 136. It is removed once its y ≥ 136.
- **Sting** 8×8, at most 4 at once. Each hornet drops one at (its x + 4, its y + 16) every 90 frames after it enters, if fewer than 4 are present. A sting moves down 2 px/frame and is removed once its y ≥ 144.

**Rules.**

- **Hits.** A shot overlapping a hornet removes both, adds 50 to the score and plays `sfx pop`; one shot removes at most one hornet.
- **Speed.** After every 10th hornet shot, vy of hornets that enter later rises by 0.25, to at most 1.5.
- **Losing a ship.** A hornet or sting overlapping the ship, unless it is recovering, costs one ship (`sfx boom`): `SHIPS` decreases by 1, every hornet and sting is removed, and the ship recovers for 60 frames, blinking (shown and hidden alternately, 4 frames each, starting and ending shown); while recovering it cannot be hit and no hornet enters. Losing the last ship → Over.
- Play starts with 3 ships and score 0.

**Acceptance.**

- **H1** Title shows "HORNETS"; pressing Start reaches Play within 1 frame, with `SHIPS 3` and `SCORE 0`.
- **H2** Holding Left for 40 frames from the start leaves the ship at x = 8.
- **H3** Pressing A on four consecutive frames puts exactly 3 shots on screen and plays `sfx zap` three times.
- **H4** The first hornet enters on frame 40 of Play, at y = 8, and is at y = 15.5 ten frames later.
- **H5** A shot overlapping a hornet removes both and the score becomes 50.
- **H6** A sting overlapping the ship leaves `SHIPS 2`, no hornets or stings on screen, and the ship hidden 4 frames later; no hornet enters during the next 60 frames.
- **H7** After the 10th hornet is shot, the next hornet to enter moves down 1 px per frame.
- **H8** Losing the third ship reaches Over, which shows the final score.

