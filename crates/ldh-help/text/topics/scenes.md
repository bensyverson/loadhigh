# Scenes, goto and cut

A scene is one screen of the game: its fields reset each time it starts, and
goto ends it and its actors. cut { } runs a change behind a blank screen, and
cut fade n fades first. goto X seamless keeps ticks running: the new scene's
tiles stream in while loading is true, and goto X seamless fade n hides that
behind a fade. start names the first scene.

```ldh
game Scenes { target: dmg, edition: 1 }

var best: u8 = 0

scene Title {
  center("PRESS START", 8)
  wait press start
  cut fade 16 { goto Play }
}

scene Play {
  got: u8 = 0
  every frame { if pressed.a { got += 1 } }
  wait until got == 3
  best = max(best, got)
  goto Score seamless fade 4
}

scene Score {
  wait until !loading
  center("WELL DONE", 8)
  wait press start
  goto Title
}

start Title
```

See also: waiting
