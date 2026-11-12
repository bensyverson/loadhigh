# Buttons: held, pressed and released

The buttons are a b start select up down left right. The pad is read once,
at the start of each tick, and every script and handler sees that one
reading: a press is never used up.

  held.a                   true while A is down
  pressed.a                true in the tick A goes down
  released.a               true in the tick A comes up
  on press a { ... }       a handler for the press (on release a too)
  wait press a             wait for a press in a later tick
  wait release a           wait for A to come up

Up with down, or left with right, held together read as neither, so a worn
pad cannot move you both ways. A bool turns into 0 or 1 with as, which
makes a direction from two buttons:
  let dx = held.right as i8 - held.left as i8

A new scene's handlers first see the pad in a later tick than the goto's,
so the press that started a scene does not also pause it.

To drive a run or a test from a key script, count logic ticks:
  ldh run game.ldh --keys "A@10 -A@12 START@40" --logic-ticks 60
  A@10 presses A at tick 10, -A@12 lets go at tick 12.
In a test block: press a, hold right for 40, release right (ldh help tests).

Traps: wait press a right after on press a waits for the next press, not
the one that ran the handler. A key script that holds up and down at once
is refused.

```ldh
game Input { target: dmg, edition: 1 }

sprite dot 8x8 (lit, dim)

actor Dot 8x8 sprite dot {
  on press a { frame = if frame == lit { dim } else { lit } }
  every frame {
    let dx = held.right as i8 - held.left as i8
    let dy = held.down as i8 - held.up as i8
    pos.x += dx as px
    pos.y += dy as px
    if released.b { pos = (76, 68) }
  }
}

scene Play {
  spawn Dot(pos: (76, 68))
  wait press start
  goto Play
}

start Play
```

Codes: D-KEYS-OPPOSING
See also: events, waiting, tests
