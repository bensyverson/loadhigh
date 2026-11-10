# Count down and show it

A scene field counts down once a second; the loop redraws it and ends at zero.

```ldh
game Countdown { target: dmg, edition: 1 }

scene Play {
  left: u8 = 5
  while left > 0 {
    text "{left}" at (9, 8)
    wait 60
    left -= 1
  }
  center("GO!", 8)
  wait press start
  goto Play
}

start Play
```

Run: ldh run countdown.ldh --logic-ticks 330 --shot countdown.png
Words: timer, count
