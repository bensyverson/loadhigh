# Rogue (Ogre Wilds): feedback on `ldh` and its help text

> **Correction (2026-11-23, main thread):** the game no longer declares `palette blank`; it hides the screen with `await fade out 1` and `fade in 8`, so it checks without the three warnings this report describes.

Agent rogue94, 2026-11-23. I built `examples/rogue/` (a seeded, streamed open-world roguelike with a hand-made ogre lair) using only `ldh help`, `ldh VERB --help` and gbcli's help. `ldh` is `target/debug/ldh` at b969864f, with `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli`. This report covers the CLI and help. Tooling and assets are in [2026-11-23-rogue-tooling.md](2026-11-23-rogue-tooling.md); the language is in [2026-11-23-rogue-language.md](2026-11-23-rogue-language.md).

## What worked well

- **`ldh help` as the only manual got me most of the way.** The topic pages are dense and each has a runnable example. `ldh help std bigsprite`, `std wipes`, `std framing` and `recipes floor` matched this game's needs almost one to one.
- **The fix-its are excellent.** For D-PROC-IN-EXPRESSION, D-ELSE-ON-NEW-LINE and D-WRITES-EXCEED-BUDGET, the remedy and the `fix:` line were exactly what I did. `ldh fix` applied 28 else-joins in one go.
- **The test failure output carries values.** `expect lair_x == 0` printed `lair_x is 45`, and I used that on purpose as a probe to learn deterministic values (the seed's lair position) for the tests. A debug check in a test expression said `45 * 100 does not fit u8 (the ROM gives 148)`. That is very good.
- **Exit codes and the `unsupported:` messages named the construct.** Each backend gap told me which line was involved and what to do (`ldh run` meanwhile), and I could work around every one.
- **`ldh measure` and `ldh budget --rom/--wram` gave real numbers** that drove real decisions (see the tooling report).

## Problems, in the order I hit them

1. **`ldh check` passes a game whose art is missing.** I wrote `tiles land (...)`, `sprite hero ...` and three `picture ... from "assets/bg/..."` with no files. `check` was clean; only `run --shot` failed, inside gbcli (`hero.png isn't a PNG gbcli can read`). D-ASSET-MISSING exists in `ldh help codes` but never fired. I expected check to name every missing asset path.
2. **The asset paths are never stated.** Nothing in `ldh help drawing` says that `tiles land` reads `assets/tiles/land.png`, that a tileset is one row of kinds each one cell wide (a `cell 16` kind is a 16x16 block), or that `sprite hero 16x16 (...)` reads `assets/sprites/hero.png` with frames left to right. I learned it from the gbcli error and by reading `examples/sokoban` and `examples/rpg`.
3. **`--shot` does not accept pixel text.** gbcli's help says `assets/tiles/land.pixels` is as good as a PNG. With `land.pixels` in place, `ldh run --shot` failed looking for `land.png`. I keep pixel text in `art/` and convert it to PNG in `assets/`.
4. **There is no font, and the help says there is.** `ldh help text`: "the built-in font is fixed, 8 by 8, ASCII 32 to 126". The first shots warned `the shot draws "1ABC..." blank: ... ldh-std ships no built-in font yet`. The fix, `font main fixed from "..."` plus `font: main` in the `game` header, appears in no help page. I found it by grepping `examples/adventure`. A help page should say plainly that there is no built-in font yet and give the two lines.
5. **A variable-width font declared `fixed` is accepted, then breaks the build.** gbcli's starter font (widths 2-6) passed `check`. `ldh build` then said `sprite tiles past the 256 the object block holds (229 glyphs, then the sheets from tile 230 ...)`. "229 glyphs" was misleading: padding the font to a true 8 px (`tools/fixed_font.py`) changed nothing. The 229 was background tiles plus font, all sharing the object block. Two fixes: refuse a non-fixed font declared `fixed`, and word the message as "229 background and font tiles".
6. **Once a font is declared, `ldh check` needs gbcli.** Without `LDH_GBCLI` set, it failed with `gbcli speaks protocol 9, and this ldh was built against protocol 12`. That is reasonable, but the first `check` that needs gbcli was a surprise. Say so in `ldh check --help`.
7. **`unsupported: ... state overruns WRAM` with no way to see why.** A 64x64 cell RAM map is 4,096 bytes, and `ldh budget --wram` showed 5,243 of 8,192 for 64x60. At 64x64, both `build` and `budget` exited 5 with the same one line. I bisected map sizes with `ldh ir` (its first line shows the scene union) and the LIR JSON's `memory.symbols`. The real limit is that the map shadow must end below `$D000`, where the write queue sits; in this game that allows about 2,816 bytes, so 56x48. `budget` should still print the breakdown when the build would fail, and the message should name the 4 KiB-below-`$D000` limit.
8. **D-ROM-OVERFLOW lists the top five and then "…".** Bank 0 overflowed by 1,537 bytes, and `--json` held the same truncated string. I could not see my own contributions (sprite tiles, text, handler code), so I worked by trial and error. Three findings are worth putting in the help:
   - **`picture` tiles go in bank 0.** Three 48x48 pictures cost 1,490 bytes. The fix was to make the ogre tile kinds.
   - **`menu` brings in the `textwait` machinery,** 1,316 bytes of bank 0, for a single two-item menu on the title. I replaced it with a hand-rolled choice.
   - **Moving a handler's body into a proc adds a trampoline in bank 0.**
   A `--rom` listing that works while overflowing, by section with sizes, would have saved an hour. When it builds, plain `ldh budget` prints about 60 lines of bank-switch sites first, which buries the bank totals.
9. **`ldh test --on rom` gives a tick only a few frames.** World generation in one tick took 1.67M M-cycles (about 95 frames). The interpreter was fine, but the ROM test failed with `gbcli: budget_exhausted: the budget ended the run at frame 24; u16[$C001] == 1 ... never held`. That message says nothing about a slow tick; `ldh measure` said it better ("tick 62 did not end within 10 frames"). Neither `ldh test --help` nor `ldh help tests` states the per-tick frame allowance. I split generation into many short ticks (see the language report). A test that runs on real hardware, just slowly, should not be an error; at least, the message should say "tick N took more than K frames on the ROM".
10. **`ldh test --on rom` passes while the cartridge shows no background.** All 14 tests pass on both. But `gbcli view tiles` on the built ROM shows only the font and sprite tiles: the land tileset is never loaded into VRAM, so the world and lair draw as blank white. The repo's own `examples/sokoban` ROM does the same (only the crate sprites show). The tests compare map cells, not pixels, so nothing catches it. This is the biggest finding: either tile art is not lowered yet (and `build` should say "unsupported"), or it is a bug.

## Help text gaps (each was a question I had to answer elsewhere)

- **The tile kind's type is `land.Tile`.** I wrote `t: land`, and `check` said `D-CHECKER-GAP: a parameter with no type` (as if I had written none). I found `forest.Map` and `ldh help D-TILE-AT-TILESETS` only later, and `land.Tile` from a D-TYPE-MISMATCH message. `help types` should list `TILESET.Tile` and `TILESET.Map`.
- **A map takes exactly one tileset** (`tiles a, b` is a syntax error). `help drawing` should say so.
- **A `tiles` list must be on one line, with no trailing comma.** `tileprops` allows both a trailing comma and line breaks inside `[...]`.
- **`ldh check DIR` with two `.ldh` files does not resolve `use helpers`,** yet L-LONG-FILE's remedy says "split it into modules by topic and use them". Following that remedy leads to D-UNKNOWN-NAME.
- **No page says that locals can't live across a wait on the ROM.** `unsupported: rogue.ldh:813: the backend does not lower this use of a local yet` named the line of the later read, not the variable. It was a `var acted` set before an `await` and read after; I moved it into a scene field.
- **The std wipes page warns that `show` bands are interpreter-only.** That was clear and saved me time. But the brief's "screen wipe" then had to be hand-made (see the language report).

## Smaller CLI notes

- **`ldh fix` joined my `} else if` chains into one 200-column line,** for example the World loop's input chain. `ldh fmt` did not re-break them. I re-broke them by hand.
- **`ldh run --keys` warns on every run** about key events at or past the last tick. That is useful, but the warning is noisy when one key script serves several shots of different lengths.
- **A blank palette warns three times.** `palette blank (white, white, white, white)` is deliberate (I hide the world while it grows), but it gives three W-PALETTE-COLORS-MERGE warnings, and there is no way to say "I mean it".
- **`ldh measure` would benefit from per-tick detail.** Its remedy says "see the tick's top statements in the report", but neither the text nor `--json` holds any statements. I timed variants by cutting code out of a copy (a scratch script, not in the repo).
