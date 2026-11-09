# Sound effects and music

sfx declares sound effects and song declares music. play name plays an effect;
music name starts a song, and music stop and music pause end or hold it.

```ldh
game Sound { target: dmg, edition: 1 }

sfx blip
song theme

scene Play {
  music theme
  loop {
    wait press a
    play blip
  }
}

start Play
```
