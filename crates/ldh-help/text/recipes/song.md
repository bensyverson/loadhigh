# Play a song and a sound effect

music starts a song; play starts an effect over it, which borrows the
voices it needs and gives them back when it ends.

```ldh
game Song { target: dmg, edition: 1 }
sfx coin
song theme
scene Play {
  on press a { play coin }
  on press b { music pause }
  music theme
  center("A: COIN  B: PAUSE", 8)
  wait press start
  music stop
  goto Play
}
start Play
```

Run: ldh run song.ldh --logic-ticks 120 --keys "A@30 -A@31" --trace song.jsonl
Words: music, sound, sfx, audio
See also: sound
