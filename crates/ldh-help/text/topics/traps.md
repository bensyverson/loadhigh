# Code that checks and runs, then goes wrong

Some mistakes pass ldh check and still misbehave. Each trap here will give its
symptom, the command that shows it, the fix, where to read more, and a demo
program. A common one: a top-level var keeps its value across scenes, while a
scene field resets each time the scene starts.

```ldh
game Traps { target: dmg, edition: 1 }

var lives: u8 = 3

scene Play {
  tries: u8 = 0
  wait press a
  tries += 1
  lives -= 1
  goto Play
}

start Play
```

See also: scenes
