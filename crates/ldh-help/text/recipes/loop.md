# Start a game and work on it in a loop

ldh new mygame --kernel platformer makes a game that runs. Then loop: edit,
ldh check . && ldh test . (on the interpreter, fast), ldh fix . and ldh fmt .
Before shipping: ldh build . && ldh test . --on rom, then ldh oracle .
--logic-ticks 3600 (the ROM and the interpreter must agree), ldh measure .
A game is a folder with game.ldh; one file is enough to start:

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

Run: ldh check mygame.ldh
Words: agent, workflow, new, start, begin, check
See also: tests
