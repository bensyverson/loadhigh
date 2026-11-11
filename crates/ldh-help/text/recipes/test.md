# Write a test that presses buttons and checks state

A test block plays inputs, lets ticks pass and checks values. ldh test runs
it on the interpreter; ldh test --on rom runs it on the built ROM too.

```ldh
game Door { target: dmg, edition: 1 }
var open: bool = false
scene Hall {
  center("A OPENS", 8)
  wait press a
  open = true
  wait press start
  goto Hall
}
start Hall

test D1 "A opens the door" in Hall {
  expect open == false
  press a
  expect within 3: open
}
```

Run: ldh test door.ldh
Words: expect, press, check, acceptance
See also: tests, input
