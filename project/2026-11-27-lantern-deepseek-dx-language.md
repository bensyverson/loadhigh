# Report: the language

Date: 2026-11-27. Game: `The Lantern` in this folder.

> **Correction (2026-11-27, main thread):** `//` is a comment to the end of the line,
> and `ldh check` accepts it (tested on a two-line program; the design's own examples
> use it). So the language does have comments. What is missing is any mention of one
> in `ldh help`, which is the finding kept below; `#` is right to refuse, since it is
> a `.pixels` comment.

## What went well

- `scene`, `say`, `dialog`, `menu` and `Choice` are exactly the right size for a
  text-led game. `dialog` returning a `Choice` (see below) made the old woman and the
  gatekeeper short and natural.
- `match` on `Choice` with `.Pick(i)` and `.Back`, `break` out of a `loop` inside a
  `match`, `goto` from inside a `match`, and `cut fade 16 { goto Scene }` all worked
  as written.
- Fields must come before the script; I got one `D-ORDER` error and its `fix:` line
  was correct. That is the best diagnostic I saw.
- Actors are cheap for static figures: `spawn Woman(pos: (24, 72))` with
  `every frame { frame = sit }` did what I needed, and `W-KIND-NEVER-SPAWNED` caught
  the missing spawn before I could build a scene with no woman.
- `saved` vars plus `restore(0)`/`save(0)` and `power_cycle` in a test work on both
  the interpreter and the ROM. T5 restarts the machine, presses START, chooses
  CONTINUE, and lands back in Hilltop with `place == 4`; it passed `--on both`.
- `text "                " at (1, 14)` draws spaces and clears a fixed row. I used it
  to replace the title text with the CONTINUE/BEGIN menu. It is not documented, but
  it works and looks clean.
- `speed max` on `say` makes a line arrive in about a tick, which is great for both
  play and tests.

## Findings

### 1. There are no comments, and `#` is a syntax error

Tried, at the top of `game.ldh`, a comment block beginning with `#` (the `.pixels`
format uses `#` comments, so I assumed `.ldh` did):

```
game.ldh:5:1: error[D-SYNTAX]: unexpected `#`; expected a token; no token starts with this character
  remedy: rewrite it as ldh help shows
```

The same for lines 7 and 9. I removed the comments. There is no `ldh help comments`
topic, and none of the help topics shows a comment in an example. Expected: a
documented comment syntax (`//`, `--`, `#`, or `;;`), or an explicit sentence that
the language has no comments.

### 2. The message box is 18 columns wide, not 20; a long sentence wraps, and `shown`
then fails

Tried `await say "The woods are loud." speed max` in a `messages rows 4 at row 14`
scene. `ldh check` accepted it. `ldh run --shot` showed:

```
The woods are
loud.
```

19 characters do not fit; 18 do. I shortened the line to `"The woods are loud"`
(18) and `shown("The woods are loud")` passed.

Expected: `ldh help text` say the usable width of the box is 18 columns, or `ldh
check`/`ldh lint` warn that a sentence will wrap. The failure mode is confusing
because the sentence is short enough for the 20-tile screen but not for the box, and
`shown(t)` in a test reports a false negative rather than "this line wrapped".

This also means a test string must be an entire unwrapped line: `shown("loud.")` from
the second row might be true, but `shown("The woods are loud.")` is not.

### 3. `speed` works on `say` but not on `dialog`, and the default dialog speed is not
stated

Tried, after failing with `messages … speed max` and a scene-level `speed max`:

```
await say "SHORT LINE" speed max          -- accepted; line appeared in about 1 tick
await dialog "Carry the light?" choice ["YES","NO"] speed max
  dlg2.ldh:6:64: error[D-SYNTAX]: unexpected `speed`; expected a new line, `;` or a closing bracket
```

The dialog question is typed out at roughly two ticks per letter: a 16-character
question took about 32 ticks, and my test used `tick 70` before pressing A. Expected:
either `dialog` accept the same `speed` suffix, or `ldh help text` state its default
speed. Also a line in the syntax block showing where `speed` belongs would have saved
three attempts; it lives only in the variable-font prose.

### 4. `dialog` returns a `Choice`, but the help only says that about `menu`

`ldh help text` shows:

```
await dialog "Stay a while?" choice ["YES", "NO"]
```

with no assignment, and separately says "menu gives a Choice". I assumed a dialog
also gives a choice result and wrote:

```
let d = await dialog "Carry the light?" choice ["YES", "NO"]
match d {
  .Pick(i) => { ... }
  .Back => { ... }
}
```

`ldh check` accepted it and it worked on both machines. Expected: one sentence saying
`dialog` returns a `Choice` exactly as `menu` does, including `.Back`, so the result
is not a surprise.

The layouts also differ: `menu` is vertical by default (the help offers
`axis horizontal`), while `dialog` choices are shown horizontally. Neither default is
stated in the text topic; I learned them from screenshots. Expected: state both
defaults.

### 5. Dialog choice labels are clipped at the box edge with no warning

I used:

```
let d = await dialog "Why the hill?" choice ["TO LIGHT IT", "TO LOOK"]
```

`ldh check` was happy. `ldh run --shot` showed the second label as `TO LO` at the
right edge; the rest was drawn off the box. I kept the before-fix frame as
`shots/07-gate-dialog-clipped.png`; the current `shots/07-gate-dialog.png` shows the
shortened labels. Shortening to `["LIGHT IT", "LOOK"]` made both visible.

Expected: `ldh check`/`ldh lint` reject or warn about a choice label that does not fit,
or the docs state the total width available to `choice` items and whether `wrap`
exists for dialog. Silent clipping is bad for a text-led game, because the player
cannot read the option they are choosing.

### 6. `{##*20}` in a map gives a checker gap, not a syntax error

I tried to repeat two characters with the map repeat syntax:

```
map room cell 8 legend { ... } """
{##*20}
#...................#
...
{##*20}
"""
```

and got:

```
tiles.ldh:5:1: error[D-CHECKER-GAP]: the checker cannot type this yet: a map cell whose character the legend lacks: room
  remedy: write it another way for now: this is a gap in ldh check, not a rule of the language
```

`ldh help drawing` shows only `{#*10}` (one character repeated). Expected: either
support a multi-character repeat, or report `D-SYNTAX` at the `{##` with "repeat
takes one character"; `D-CHECKER-GAP` wrongly suggests the language cannot type a
map, and the "legend lacks" message points at the map name, not the repeat. Writing
20 literal `#` rows worked.

### 7. Tile-sheet cell order is undocumented

`ldh help pixels` explains that a sprite sheet's frames are side by side and named in
declaration order, but says nothing about `tiles NAME from "art/world.pixels"
(floor, wall, …)`. I assumed the names map to 8×8 cells left to right and verified it
by rendering: the window, bed, stove and gate landed where the names said. Expected:
one sentence in `ldh help pixels` (and/or `ldh help drawing`) saying tile names map to
the image's 8×8 cells in order. If the assumption had been wrong, every map would
have been silently wrong with no diagnostic.

### 8. Text over dark art gets a white 8×8 cell around every glyph

I tried `center("DARK", 6)` over an all-black map. The shot showed the word in black
glyphs, each on a white tile-sized square. It is readable but visually noisy. The
message box and fixed layer are white, so I moved the title into rows 14–16 with
`text` and it looked right. There is no font colour, inverse, or outline option in
the text help (only the variable-font `font` asset). Expected: either a documented way
to draw inverse text on a dark background, or a note that `center` over dark art will
show white glyph cells, so a designer should keep the title in the box.

### 9. A press immediately after `shown(t)` can be lost; tests need a small settle
tick

In a test I did:

```
expect within 30: shown("The stove is cold.")
press a
expect within 30: shown("GET UP")
```

The second expect failed with:

```
shown("GET UP") is still false after 30 ticks
```

A manual run with the A press a few ticks later showed the same menu. Adding `tick 3`
after each `expect within …: shown(...)` before the press made the test pass. The
test help says "two presses need a tick between them to be two edges" and "after
expect within 10: done, poll the screen too", but not that `shown` can become true
while the say's A-wait is not quite ready, so the press is swallowed. Expected: state
the settle tick (or make `shown` true only when the wait can accept A). This cost the
most debugging time in the test suite.

The same effect with dialog is worse because dialog cannot take `speed`: `shown` of
the question is not something I could speed up; I waited 70 ticks.

### 10. `menu` / `dialog` inside the message box: how many items fit is not stated

`menu ["GET UP", "LOOK", "SLEEP"] at (2, 15)` is vertical and used rows 15, 16, 17,
which fits the 4-row box. A fourth item would presumably run past row 17 or wrap.
`dialog` choices are horizontal and share the 18-column width. Expected: the text
help state the rows/columns available to `menu` and `dialog` choices within a
`messages rows 4` box (or provide a lint for items that do not fit). This is adjacent
to the clipping in finding 5.

## Limits I did not hit, but noted

- `text` in a variable font must wait and cannot have holes in a hud; I used the
  built-in font throughout, so this did not affect the game.
- `restore` without `has_save` first is flagged; I guarded it in Title and the save
  test passed.
- Only top-level vars are saved; my three saved vars (`place`, `answer`, `lit`) are
  exactly the game's state, so the save record is small.

## Requests, in one line each

1. Document comments (or add `//`).
2. Document the 18-column message box and warn on wrapping sentences.
3. Show `say … speed N` in the syntax block; accept `speed` on `dialog` or state the
   default.
4. Say that `dialog` returns a `Choice` and state default layouts.
5. Check that dialog choice labels fit, or document the width.
6. Treat `{##…}` as a syntax error and make `D-CHECKER-GAP` point at the repeat.
7. Document tile-sheet cell order.
8. Offer inverse text or document the white glyph cell on dark art.
9. Document the settle tick after `shown` before a press.
10. State how many menu/dialog items fit in a box.
