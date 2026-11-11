# Change scenes with a fade

cut fade N { goto X } fades out over N ticks, starts X, and X fades in.

```ldh
game Fade { target: dmg, edition: 1 }
scene Title {
  clear(bg)
  center("PRESS START", 8)
  wait press start
  cut fade 16 { clear(bg); goto Play }
}
scene Play {
  center("PLAYING", 8)
  wait press start
  cut fade 16 { clear(bg); goto Title }
}
start Title
```

Run: ldh run fade.ldh --logic-ticks 60 --keys "START@10 -START@11" --shot fade.png
Words: scene, goto, cut, transition
See also: scenes, palettes
