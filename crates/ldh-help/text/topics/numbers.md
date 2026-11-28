# Arithmetic, rounding, wrapping and as

Two numbers that meet in + - * / % are one type, and the result has that
type. A bare literal takes the other side's type. Two types are refused,
and the remedy writes the cast; nothing widens on its own.

  u8 - u8                  u8:  3 - 9 stops ldh run; hp -| d stops at 0
  u8 * u8                  u8:  20 * 20 stops ldh run; cast first
  u8 + u16                 refused: a + (b as u16)
  u8 + i8                  refused: (a as i16) + (b as i16)
  w + 256, w a u8          refused: 256 does not fit u8
  u8 < i8, i8 == u8        compared by value: -1 < 200 is true
  an integer with fx, px   refused: (n as fx) * speed, pos.x += vx as px
  fx with px               px:  pos.x + vel.x
  v2 + vel2                v2:  pos += vel, each part on its own
  -v2, -vel2               the same type, each part negated: vel = -vel
  v2 * s, v2 / s, Dir * s  v2:  s a literal, fx or px; d * (n as px)
  a & b, a | b, a ^ b, ~a  bitwise on one integer type; &=, |= and ^= assign

An integer + - or * whose result does not fit its type stops the game in
ldh run with a debug check; the ROM keeps the low bits (it wraps). +% -%
*% (and +%=, -%=, *%=) say a wrap is meant and are never checked: seed =
seed *% 5 +% 1. +| and -| (and +|=, -|=) stop at the type's ends: lives
-|= 1 stops at 0. x op= e is x = x op e, so in hp -= d, d is a u8 too.

Write narrowing out: hp = min(total, 255) as u8. as is checked when the
game runs in ldh run (it stops when the value does not fit); as! wraps on
purpose and is never checked. -a on an unsigned a is refused; write
-(a as i16).

Rounding: / truncates toward zero, and % takes the dividend's sign. fx and
px products, and fx or px to an integer, round down (floor); floor, ceil
and round are explicit. >> on a signed value floors, which is not division
for negatives. A fixed-point literal that is not a whole number of 256ths
is rounded to the nearest and warned about. Dividing by a constant 0 is
refused, and so is a constant shift count at or past the width (hp << 8 on
a u8): a shift never masks its count. fx stops at 127.996, so 256 / cos(a)
overflows: divide in px, 256 / (c as px).

  min max clamp, abs, sign  one type, as for +; sign is an i8: -1, 0 or 1
  rand(1, 6)               1 to 6, whole numbers, a proc-like call; for a
                           px: let r: u8 = rand(40, 104), then r as px
  rng bag seeded 7         a named stream: bag.rand(0, 3); never seed 0
  bag.reseed(n)            restart a stream from n, 1 to 65535 (a constant
                           0 is D-RNG-SEED-ZERO): the same n replays the
                           same numbers; save n to bring a floor back
                           (ldh help recipes floor)
  sin(angle), cos(angle), aim(from, to, speed, dirs)   read tables
  angle_of(v), rotated(v, by)   an angle is a u8, 256 to a turn

Traps: hp -= 2 can step over zero, which stops ldh run; test first or use
-|=. max(0, hp - d) clamps nothing: hp - d is a u8. 0.1 is not exact in
256ths and warns: ldh fix writes the exact value. var k = 0 is a u8 for
good: k -= 1 stops, and k = 300 is refused; ldh fix writes var k: u16 = 0.

```ldh
game Numbers { target: dmg, edition: 1 }

var hp: u8 = 20
var speed: fx = 1.5
var x: px = 80

proc hurt(d: u8) { hp = hp -| d }

scene Play {
  loop {
    wait press a
    let roll = rand(1, 6)
    hurt(roll)
    let dx = (roll as fx) * speed
    x += dx
    let neg = -(hp as i16)
    text "{hp:3} {neg:+}" at (1, 1)
    if hp == 0 { goto Play }
  }
}

start Play
```

Codes: D-NARROWING, D-MIXED-TYPES, D-NEGATE-UNSIGNED, D-LITERAL-RANGE, D-DIVIDE-BY-ZERO, D-TYPE-MISMATCH, D-RNG-SEED-ZERO, W-INEXACT-LITERAL, W-SHIFT-SIGNED-DIVIDE, L-COUNTER-WRAP
See also: types, traps
