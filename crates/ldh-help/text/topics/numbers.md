# Arithmetic, widening, narrowing, as and as!

u8 - u8 is i16 and u8 * u8 is u16, so a difference cannot underflow and a
product cannot overflow unseen; other arithmetic wraps (u8 + u8 stays u8), and
x op= e keeps x's type. Narrow a wider value with as T (checked by the
interpreter) or as! T (wraps), and clamp first when it may be negative.

```ldh
game Numbers { target: dmg, edition: 1 }

var hp: u8 = 20

proc hurt(d: u8) {
  hp = max(0, hp - d) as u8
}

scene Play {
  wait press a
  hurt(3)
  text "HP {hp:3}" at (1, 1)
}

start Play
```

Codes: D-NARROWING, D-MIXED-WIDTH
See also: types
