# Buttons: held, pressed and released

held.a is true while A is down, pressed.a on the tick it goes down and
released.a on the tick it comes up; the buttons are a b start select up down
left right. on press a and wait press a react to a press.

```ldh
game Input { target: dmg, edition: 1 }

sprite dot 8x8 (lit)

actor Dot 8x8 sprite dot {
  every frame {
    if held.left { pos.x -= 1 }
    if held.right { pos.x += 1 }
  }
}

scene Play {
  spawn Dot(pos: (76, 68))
  wait press start
  goto Play
}

start Play
```

See also: events, waiting
