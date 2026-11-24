# Music made as the game runs

Parts hold a bar of notes in a scale; one `Clock` steps and a `Track` per
voice performs them over `std.sound`. `tone` turns a place in the key into
a semitone.

```ldh
game Tune { target: dmg, edition: 1 }
use std.sequencer { Key }
use std.sound
scene Play {
  voices pulse1
  let key = Key(root: 0, scale: .minor)
  sound.pulse(.one, sound.Tone(), sound.pitch(sequencer.tone(key, 12, 2)))
  wait 30
  sound.stop(.pulse1)
  wait press start
  goto Play
}
start Play
```
