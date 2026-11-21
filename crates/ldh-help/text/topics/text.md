# Text, fonts, say, dialog and menu

Strings are literals and templates, shown and never built at run time. A
template's holes are filled when it is shown.

  text "HP {hp:3}" at (1, 0)     draw at column 1, row 0 (tiles)
  text "..." at (1, 0) on bg     on the background (map cells), or on fixed
  center("PAUSED", 8)            centered on row 8
  clear(bg)                      blank a layer: bg or fixed
  await say "Hello!"             type into the message box; waits for A
  let c = await menu ["FIGHT", "RUN"]   a cursor menu; c is a Choice
  await dialog "Stay a while?" choice ["YES", "NO"]

Holes: {n} digits, {n:3} width 3, {n:03} zero-padded, {n:+} signed, {b}
true or false, {v} an fx or px as the shortest decimal that reads back
(0.1, 0.004), {v:.2} rounded to 2 places (0 to 8), {e} an enum value's or
row's name (no format; {r as u8:3} pads a row's number), {s.name} a text field. A hole shown at once holds any
expression but a proc call (rand too): let it first. A literal brace is
\{ or \}. A template is stored wherever it is not the operand of say,
text ... at or a menu item (a let, a field, an argument, a result), and a
stored template's holes must be names, field paths, cells, constants or
members: compute anything else into a let first. A stored hole naming a
local or a parameter, or indexing by one, takes its value when stored, so
fn label(x: u8) -> text { return "HP {x}" } works; any other is read when
shown, so "HP {player.hp}" tracks the field, and a template may mix both.
A text in a local or parameter is copied as the glyphs it shows when
stored, so fn greet(n: text) -> text { return "HI {n}" } works and
s = "{s}" in a loop never nests. A text shown past 128 glyphs (a say's too),
or copied past 1024, stops the run, as does one whose holes reach itself.

Text goes to the fixed layer when the scene has one (hud, messages), else
to the background. say and dialog need a box: messages rows 4 at row 14.
The fixed layer shows only its declared rows, for text and menu alike:
hud top 1 overlay 9 for a PAUSE banner on row 9 (D-FIXED-ROW-UNDECLARED).
A scene with neither has none, so on fixed shows nothing there, and a text
running on past column 31 must stay in declared rows too.

menu gives a Choice: .Pick(index) or .Back (B pressed). Options: at (c, r),
wrap, axis horizontal, disabled [1], start i. menu targets foes lists the
names in an array of records with name and hp, leaving out those at hp 0;
.Pick, start and disabled name the array's own indexes.

Fonts: the built-in font is fixed, 8 by 8, ASCII 32 to 126. Declare others:
  font talk variable from "assets/fonts/talk.yaff"
  messages rows 4 at row 14 font talk
Text in a variable font draws over ticks, so it waits: it may stand only
where a wait may, and never in a hud or with holes. speed N types a letter
every N ticks; speed max as fast as the tick's write budget allows.

Traps: text in a fixed font draws at once and costs write budget: a long
redraw every tick can go over it. A template that can pass 128 glyphs warns.
A Choice is a union: test it with is .Back or match, never ==. A text is
shown, never compared: == on one, or a text pattern in a match, is
D-TEXT-EQUALITY; keep what it stands for in an enum.

```ldh
game Words { target: dmg, edition: 1 }

enum Mood { calm, angry }
var gold: u16 = 120
var mood: Mood = Mood.calm

scene Shop {
  messages rows 4 at row 14
  text "GOLD {gold:5}" at (0, 0) on bg
  await say "Welcome! Buy a sword?"
  let c = await menu ["BUY", "LEAVE"] at (1, 15)
  match c {
    .Pick(i) => {
      if i == 0 && gold >= 100 { gold -= 100; mood = .angry }
    }
    .Back => {}
  }
  await say "You feel {mood}."
  goto Shop
}

start Shop
```

Codes: D-TEMPLATE-HOLE-NOT-ADDRESSABLE, D-PROC-IN-EXPRESSION, D-VARIABLE-FONT-NO-WAIT, D-VARIABLE-FONT-FIXED-ONLY, D-SPEED-FIXED-FONT, D-TARGETS-SHAPE, D-FONT-MISSING-GLYPH, D-TEXT-TOO-LONG, W-TEXT-OVERFLOWS, L-WORD-WIDER-THAN-BOX
See also: drawing, scenes, saving
