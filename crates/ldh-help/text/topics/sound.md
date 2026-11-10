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

To play the four voices yourself (pulse1, pulse2, wave, noise), use std.sound.
It has three verbs: sound.pulse, sound.wave and sound.noise strike a note,
sound.tune moves the pitch of a sounding note, and sound.stop silences a voice.
A pitch is a u16 in 256ths of a semitone, and sound.pitch(36) is middle C. A
call is heard with the frame the tick publishes, so a cut stalls your sound.

A scene that plays voices itself declares them with voices pulse1, wave or
voices all: there the music leaves them alone and an effect cannot take them.
For music made as the game runs, std.sequencer steps a song of patterns.

```ldh
use std.sound

scene Bell {
  voices pulse1
  let tone = sound.Tone(duty: .quarter, env: sound.Env(level: 12, pace: 3))
  sound.pulse(.one, tone, sound.pitch(48))
  wait 30
  sound.stop(.pulse1)
  loop { yield }
}
```

Codes: D-VOICE-UNKNOWN, D-VOICES-UNDECLARED
