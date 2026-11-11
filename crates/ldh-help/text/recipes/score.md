# Keep a score on the HUD

hud top 1 reserves a row that never scrolls and sprites never cover; text
goes there by default. Redraw the score only when it changes.

```ldh
game Score { target: dmg, edition: 1 }
var score: u16 = 0
scene Play {
  hud top 1
  on press a { score +|= 10; text "SCORE {score:05}" at (0, 0) }
  text "SCORE {score:05}" at (0, 0)
  wait press start
  goto Play
}
start Play
```

Run: ldh run score.ldh --logic-ticks 30 --keys "A@5 -A@6 A@9" --shot score.png
Words: hud, points, display
See also: text, scenes
