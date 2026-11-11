# Flash the screen

Swap the background's palette for a few ticks, then swap it back.

```ldh
game Flash { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
task flash(times: u8) {
  repeat times { bg.pal = inverted; wait 4; bg.pal = normal; wait 4 }
}
scene Battle {
  center("A FOE APPEARS", 8)
  wait press a
  await flash(3)
  wait press start
  goto Battle
}
start Battle
```

Run: ldh run flash.ldh --logic-ticks 40 --keys "A@5" --shot flash.png
Words: palette, invert, blink, hit
See also: palettes
