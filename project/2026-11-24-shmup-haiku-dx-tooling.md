# Shmup DX test: tooling and assets

Date: 2026-11-24. Game: `examples/haiku-shmup/`. Commands are from the worktree root with `target/debug/ldh` (built with `cargo build -p ldh`).

## Art

- Four 8x8 sprites, hand-written as `.pixels` text: `examples/haiku-shmup/art/ship.pixels`, `foe.pixels`, `shot.pixels`, `bolt.pixels`. Each uses the DMG shades: `color 1 #aaaaaa`, `color 2 #555555` (ship and foe only), `color 3 #000000`, `.` clear. No shade 0 in any sprite, per `ldh help pixels`.
- No generator script. The sprites are small enough to type; a generator would have been more work than the art.
- The background is blank (shade 0, white). Text is the built-in 8x8 font. No tileset or map. The title and game-over screens call `clear(bg)` in the first tick or inside the cut.
- `gbcli pixels` was not run directly. The art passed `ldh build`'s gbcli conversion and the shots below.

## Shots (the background check)

I checked the background with `--shot` at three points, reading each PNG with the image viewer:

- Title, interpreter: `ldh run examples/haiku-shmup --logic-ticks 3 --shot <scratch>/final-title.png`. White background, black text "SHMUP" and "PRESS START". No gray on gray.
- Play, interpreter: `ldh run examples/haiku-shmup --keys-file examples/haiku-shmup/keys.txt --logic-ticks 300 --shot <scratch>/final-interp.png`. White background, black ship, foes and bolts, black score text. Matches the ROM frame.
- Play, ROM: `ldh run examples/haiku-shmup --on rom --keys-file examples/haiku-shmup/keys.txt --logic-ticks 300 --shot <scratch>/final-rom.png`. Same layout as the interpreter frame.

The scratch folder is `/private/tmp/claude-501/-Users-ben-git-loadhigh/922bf175-ca47-47f4-b741-d3874758c30f/scratchpad/`. The three PNGs are there, not in the repo.

## gbcli and the build

- `ldh build` ran gbcli; no direct gbcli call was needed. ROM: `examples/haiku-shmup/build/haiku-shmup.gb` (19,214 bytes, 2 banks). `build/` is ignored by its own `.gitignore`.
- The first build attempt failed with `D-ROM-OVERFLOW` and a `bank 1 overflows by 1,001 bytes` message (Foe[20] with Shot[4]). It is a cost of the on-hit pairs (see the language report).

## Measurement workflow (the real tool gap)

The per-tick cost was the binding limit, and `ldh budget --cycles` is not built. I used `ldh measure` in a loop instead:

- `ldh measure examples/haiku-shmup --logic-ticks 1200 --keys-file examples/haiku-shmup/keys.txt` for the worst tick across a long keyed session (about 5 seconds each).
- `keys.txt` is kept in the game folder (`examples/haiku-shmup/keys.txt`). It starts the game, holds A, and sweeps the ship left and right. It is the file the measure help recommends. It is not a test; it drives the cycle figure only.
- To find which feature costs what, I made throwaway copies of the game in the scratch folder (`dbgA`, `dbgB`, `dbgC`) with one feature removed each, and measured them. Those copies are not in the repo.

Measured worst Play tick, long keyed session, 1200 logic ticks, frame 17,556 M-cycles:

| Configuration | Worst Play tick |
|---|---|
| Manual collision, Foe[24], Shot[8], Bolt[16], OAM cycle on | 33,907 (193%) |
| Manual collision, Foe[16], Shot[6], Bolt[8] (600 ticks) | 27,601 (157%) |
| Engine on-hit shots, Foe[12], Shot[4], Bolt[4], OAM cycle on, 6-wide rows of 4 rows (1200 ticks) | 19,905 (113%) |
| Same, OAM cycle on, 600 ticks | 18,622 (106%) |
| Same, OAM cycle removed, 600 ticks | 16,120 (92%) |
| Foe[16] / Shot[4] / Bolt[4], OAM cycle removed, 6-wide rows (1200 ticks) | 19,587 (112%) |
| Foe[12] / Shot[4] / Bolt[4], no bolt-ship or foe-ship hits, 6-wide rows (1200 ticks) | 18,300 (104%) |
| Foe[12] / Shot[4] / Bolt[4], OAM cycle removed, 6-wide rows (1200 ticks) | 16,602 (95%) |
| Shipped: Foe[12] / Shot[4] / Bolt[4], 3 rows of 4, 1200 ticks | 14,815 (84%) |
| Foe[14] with the shipped layout (tried, reverted; 12 is the most a 3x4 wave can have alive) | 15,133 (86%) |

Measurement notes:

- The manual pool loop costs about 900 to 1,200 M-cycles per foe per tick (`Foe.every frame`, own), so it was the first thing to go.
- The engine `on hit` between pools is much cheaper per tick (about 160 per foe), but the unrolled code is about 176 bytes per pool-slot pair in one section, and `Play walk` went to 34,304 bytes at 8x24 pairs, past the 16 KB bank.
- Bolts cost about 1.8k M-cycles at the worst tick with 4 slots (removing their spawn dropped the worst tick from about 19.3k to about 17.7k at the time).
- `sprites cycle keep Ship` cost about 3.3k M-cycles per tick (21,336 down to 18,069 when removed in a copy). It was only needed because the 49-object scene was over OAM.

The worst tick of the shipped game is 84% of the frame on the long session. The measure run is authoritative (`ldh measure`); none of the figures above were checked with `--cycles` because it is not built.

## Scripts

- No script in the repo. The shipped game needs none.
- One throwaway analysis script, in the scratch folder: `/private/tmp/claude-501/-Users-ben-git-loadhigh/922bf175-ca47-47f4-b741-d3874758c30f/scratchpad/overlap.py`. It reads `ldh trace` JSON (one record per tick) and prints, per tick, the shot and foe positions and any shot/foe pair within 6 px. Why: `ldh run --state` prints only the final tick, and I needed to see whether shots and foes overlapped while the score stayed at zero. `ldh trace` gave the per-tick record; no existing tool compared positions across actors. I did not put it in `scripts/` because it is a one-off debugging aid, not an analysis tool; say so if you want it kept.

## Tooling friction

- The worktree isolation guard refused several of my Bash calls: a `cd ... && cat > file <<EOF` heredoc, a `for` loop over `$M`, and a `cp -r ... && cp -r ...` chain, each reported as "too complex to verify that it stays inside the worktree". I split them into single commands, and the work was not affected, but it added round trips. A DX user with a plain shell would not hit this.
- `sed -i` on macOS needs `sed -i ''` (BSD sed); a `\n` in the replacement was rejected. I used the Edit tool for multi-line changes.
- `ldh run --state` prints about 300 lines for 20 live actors. I read it as text and used `ldh trace` for the per-tick view; `--json` exists but I did not use it.
