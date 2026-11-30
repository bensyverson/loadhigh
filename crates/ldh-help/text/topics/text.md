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
stored, so fn greet(n: text) -> text { return "HI {n}" } works.

Text goes to the fixed layer when the scene has one (hud, messages), else
the background; say and dialog need a box: messages rows 4 at row 14. A
box row holds 18 characters (column 19 is the ▼): a 19-character say line
wraps, so shown of it is false; W-TEXT-WRAPS names a fixed font's wrap. The
fixed layer shows only its declared rows, for text and menu alike
(D-FIXED-ROW-UNDECLARED), and center draws on the background: on a hud
overlay row use text ... at (c, r). A top hud 1 overlay 9 puts PAUSE on 9.

menu gives a Choice: .Pick(index) or .Back (B). Options: at (c, r), wrap,
axis horizontal (default vertical), disabled [1], start i; wrap is the
cursor's, past an end, and never wraps a label; one item a row,
so a 4-row box shows 4. dialog gives the same Choice across the box's last
row. A menu or choice row has no ▼, so it may end in column 19: an item
takes its cursor's cell and up to 18 glyphs, and a wider one, or a dialog
row past column 19, is D-CHOICE-TOO-WIDE; a hole's width is unknown (W-CHOICE-WIDTH). menu targets foes lists records' names above hp 0; .Pick, start and disabled name its indexes.

Fonts: with none in the header, text uses the built-in 8 by 8 font (ASCII
and its marks); declare a fixed font for your own, or name one for a box:
  font arcade fixed from "assets/fonts/arcade.yaff"
  game Shop { target: dmg, edition: 1, font: arcade }
Text in a variable font draws over ticks, so it waits: only where a wait
may, never in a hud or with holes; a dialog choice needs a fixed-font box.
speed N types a letter every N ticks, speed max as fast as the write budget
allows; with none, say and dialog type 2 ticks a letter. Fixed-font text,
built-in too, refuses speed (D-SPEED-FIXED-FONT); dialog takes no speed.

Traps: a fixed font draws at once and costs write budget, so a long redraw
each tick can go over it; the built-in font has no outline, so center over
dark art shows white blocks. A Choice tests with is .Back or match, never ==, and a text is shown, not compared (D-TEXT-EQUALITY).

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

Codes: D-TEMPLATE-HOLE-NOT-ADDRESSABLE, D-PROC-IN-EXPRESSION, D-VARIABLE-FONT-NO-WAIT, D-VARIABLE-FONT-FIXED-ONLY, D-SPEED-FIXED-FONT, D-TARGETS-SHAPE, D-FONT-MISSING-GLYPH, D-TEXT-TOO-LONG, D-CHOICE-TOO-WIDE, W-TEXT-WRAPS, W-CHOICE-WIDTH, W-TEXT-OVERFLOWS, L-WORD-WIDER-THAN-BOX
See also: drawing, scenes, saving
