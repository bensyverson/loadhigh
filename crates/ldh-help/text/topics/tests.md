# Tests that press buttons and check state

A test block starts the game, or a named scene, presses buttons and checks
fields with expect. ldh test runs every test on the interpreter, and with --on
rom on the built ROM too.

```ldh
game Tests { target: dmg, edition: 1 }

var count: u8 = 0

scene Play {
  loop {
    wait press a
    count += 1
  }
}

start Play

test T1 "pressing A counts" in Play {
  press a
  tick 1
  expect count == 1
}
```

See also: input
