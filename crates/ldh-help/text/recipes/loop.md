# Start a game and work on it in a loop

Make a folder with a game.ldh that runs, such as the one below. Then loop: edit,
ldh check . && ldh test . (on the interpreter, fast), ldh fix . and ldh fmt .
Before shipping: ldh build . && ldh test . --on rom, then ldh measure . for
the cycle figures. A game is a folder of .ldh files; one file is enough to start:

```ldh
game Mygame { target: dmg, edition: 1 }

scene Title {
  center("MYGAME", 8)
  wait press start
  goto Title
}

start Title

test T1 "start restarts the title" in Title {
  press start
  tick 2
}
```

Run: ldh check .
Words: agent, workflow, start, begin, check
See also: tests
