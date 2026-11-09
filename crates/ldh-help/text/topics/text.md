# Text on screen, templates, say and menu

text "HP {hp:3}" at (col, row) draws a template at a tile position; {x:3} pads
a number to three places. center(s, row) centers a line. say, dialog and menu
wait for the player.

```ldh
game Text { target: dmg, edition: 1 }

var hp: u8 = 7

scene Play {
  center("TEXT", 2)
  text "HP {hp:3}" at (1, 4)
  wait press a
  hp += 1
  goto Play
}

start Play
```

See also: drawing
