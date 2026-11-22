# Notes, envelopes and the four voices

A pitch is a `u16` in 256ths of a semitone; `pitch` makes one from a note.
A scene must declare the `voices` it plays, or `ldh check` refuses the
program (D-VOICES-UNDECLARED).

```ldh
game Sound { target: dmg, edition: 1 }
use std.sound
scene Bell {
  voices pulse1
  let tone = sound.Tone(duty: .quarter, env: sound.Env(level: 12, pace: 3))
  sound.pulse(.one, tone, sound.pitch(48))
  wait 30
  sound.tune(.pulse1, sound.pitch(55))
  wait 30
  sound.stop(.pulse1)
  wait press start
  goto Bell
}
start Bell
```
