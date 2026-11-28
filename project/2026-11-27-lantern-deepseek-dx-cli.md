# Report: the CLI and its help text

Date: 2026-11-27. Game: `The Lantern` in this folder.

Commands used: `ldh`, `ldh help` (topics `text`, `scenes`, `saving`, `tests`, `pixels`,
`drawing`, `input`, `types`, `scripts`, `waiting`, `recipes`), `ldh check`, `ldh lint`,
`ldh fmt --check`, `ldh budget`, `ldh test`, `ldh run`, `ldh build`, every one of those
verbs' `--help`, plus `gbcli --help`, `gbcli help pixels`, `gbcli doctor` and
`gbcli pixels`. I did not read any other folder, source tree or web page.

## What was clear

- `ldh help` with no topic is a good index. The split between *read* verbs and *act*
  verbs, and the "built so far" line, told me exactly what I could use.
- `ldh check` is the star. Errors carry the file, line, column, a code, a remedy, and
  often a literal `fix:` line. One example I hit:
  `error[D-ORDER]: the script at :96 comes before field cont at :100`, with
  `fix: game.ldh:96:1 insert cont: bool = false` and the matching delete. I applied it
  verbatim and it worked.
- `ldh test --on both` prints one row per test and an `interp`/`rom` pair under it.
  `6 tests on both: 6 pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error` is
  unambiguous.
- `ldh run --shot` worked on the interpreter and `--on rom --shot` wrote the real
  cartridge picture with a fingerprint. `--keys-file` and the `A@10` key tokens were
  stable enough to drive a 1,120-tick playthrough.
- `ldh build . --out build/lantern.gb` wrote the ROM, symbols and layout without any
  setup. `gbcli doctor` showed RGBDS 1.0.4 already installed.
- `ldh help recipes` is a very good entry point. The `choice` recipe is exactly the
  shape I used for the old woman and the gatekeeper.

## Findings

### 1. The loop recipe starts with a verb that is not built

Tried `ldh help recipes loop`, because the README points to recipes for a first game.
It says:

```
ldh new mygame --kernel platformer makes a game that runs.
```

Then:

```
$ ldh new --help
ldh: not_built: ldh new is not built yet
remedy: built verbs: help, check, lint, budget, ir, fmt, fix, run, test, build, trace, measure; `ldh` lists what each does
```

Expected: the recipe should not tell a new user to run a verb that is not built, or
`ldh new --help` should explain its status before the recipe recommends it. A
first-time user following the recipe hits a wall immediately.

### 2. `doctor` and `version` are listed as if they work, then say not built

`ldh` with no arguments prints:

```
help       help, doctor, version
           no game, build or network needed
```

But both:

```
$ ldh doctor
ldh: not_built: ldh doctor is not built yet
$ ldh version
ldh: not_built: ldh version is not built yet
```

Expected: the top-level list mark them as not built (as it does for the other
verbs), or implement them. `version` is the one I missed most, because a bug report
wants a tool version.

### 3. `--sav` is printed in a runnable-looking example but is not built

`ldh help recipes save` ends with:

```
Run: ldh run save.ldh --logic-ticks 30 --keys "A@5" --sav save.sav --state  (ldh run --sav is not built yet; ldh run runs without it)
```

`ldh run --help` also lists `--sav` under exit 2 as not built. Copying the example
fails on its own flag. Expected: the example omit `--sav`, or show the `power_cycle`
test that actually exercises saving. (For my game, `ldh test` with `power_cycle`
tested the save on both machines, so there is a working path to document.)

### 4. The message box's usable width is not documented, and wrapping is silent

Tried: `messages rows 4 at row 14`, then a 19-character line,
`await say "The woods are loud." speed max`.

Behaviour: `ldh check` accepted it. `ldh run --shot` showed the line wrapped as
`The woods are` / `loud.` — the box is 18 columns wide, not 20. `shown("The woods are
loud.")` then failed in the test, because `ldh help tests` defines `shown(t)` as true
while `t` stands on one screen row. I measured 18 columns from the screenshot and
shortened the line to 18 characters.

Expected: `ldh help text` state the usable width of `messages rows 4 at row 14`
(18 columns); or `ldh check`/`ldh lint` warn that a sentence will wrap. This matters
both for writing and for writing tests, because `shown` silently becomes false.

### 5. `speed` is documented only inside the variable-font paragraph, and its
placement is not shown

I tried, in order:

- `messages rows 4 at row 14 speed max` →
  `spd.ldh:4:29: error[D-SYNTAX]: unexpected 'speed'; expected a new line, ';' or a closing bracket`
- a scene setting `speed max` →
  `spd.ldh:5:9: error[D-SYNTAX]: unexpected 'max'; expected '(' or an assignment operator`
- `await say "SHORT LINE" speed max` → accepted, and the line appeared within 2 ticks.
- `await dialog "Carry the light?" choice ["YES", "NO"] speed max` →
  `dlg2.ldh:6:64: D-SYNTAX: unexpected 'speed'; expected a new line, ';' or a closing bracket`

`ldh help text` says "speed N types a letter every N ticks; speed max as fast as the
tick's write budget allows", but only in the paragraph about variable fonts, and never
in a code line. I had to guess. Expected: show `await say "..." speed 1` in the syntax
block, say whether `dialog` and `menu` accept speed, and say whether speed works with
the built-in font (it does — that is what I shipped).

### 6. `ldh lint` fails a game for a line-count advisory, and its remedy points at a
feature the scenes help says not to use

The single-file version of the game (424 lines) produced:

```
lantern.ldh:1:1: lint[L-LONG-FILE]: lantern.ldh is 424 lines; a module stays under 400
  remedy: split it into modules by topic and use them
```

and `ldh lint` exited 1. But `ldh help scenes` says: "A game folder is one program:
every .ldh file in it, and names are shared between them; but each file names its own
std modules (use std.sound), and use FILE is no use." So "use them" is misleading,
and there is no `ldh help modules` or two-file example. I split the tests into
`tests.ldh` in the same folder; `ldh lint .` then exited 0 (327 + 96 lines). Expected:
the remedy say "put another .ldh file in the same folder", and the help show a
two-file game (one file of declarations, one of tests).

### 7. `ldh build` does not mention the `.map` file it writes

`ldh build` wrote `build/lantern.gb`, `build/lantern.sym`,
`build/lantern.layout.json`, *and* `build/lantern.map` (RGBDS map). `ldh build --help`
names the ROM, its `.sym`, and `FILE.layout.json` only. Expected: include the `.map`
in the list, or say it comes from gbcli. Minor, but the build folder otherwise looks
like it has an unexplained 41 KB file.

### 8. A file may hold only tests, but the help does not say so

After the split, `tests.ldh` contains no `game` header, only the six `test` blocks.
`ldh check .`, `ldh test . --on both`, `ldh build . --out build/lantern.gb` and
`ldh run .` all accepted it and found the game in `lantern.ldh`. This is a good
design. Expected: the scenes/help text say this explicitly, so a user who hits
`L-LONG-FILE` has an obvious next step.

## Not a finding, but worth keeping

- `ldh run --shot` on the interpreter and `--on rom --shot` agree visually; the ROM
  title shot's fingerprint was `bcac4a806c4a65c2`.
- `ldh budget` gave a clear fit: 18,110 of 4,194,304 bytes, 2 of 256 banks, 24 tiles
  per scene, and 1,546 of 8,192 bytes of WRAM.
- `ldh fmt --check .` exited 0 on the final tree.
