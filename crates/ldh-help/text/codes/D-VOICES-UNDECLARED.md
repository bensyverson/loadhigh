```ldh failing 4:3
use std.sound

scene Title {
  sound.pulse(.one, sound.Tone(), sound.pitch(36))
  loop { yield }
}
```

```ldh fixed
use std.sound

scene Title {
  voices pulse1
  sound.pulse(.one, sound.Tone(), sound.pitch(36))
  loop { yield }
}
```
