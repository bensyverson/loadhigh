# Arithmetic, rounding, wrapping and as

Both sides of + - * / % meet in a common type, and the result has it.

  u8 + u16                 u16: the wider of the same signedness
  u8 + i8                  i16: the smallest signed type that holds both
  u8 - u8                  i16: subtracting unsigned values goes signed
  u8 * u8                  u16: multiplying goes one width up
  i8 with fx               fx;  u8 or wider with fx is refused
  u8, i8, i16 with px      px;  u16, u32, i32 with px are refused
  fx with px               px:  pos.x + vel.x
  v2 + vel2                v2:  pos += vel, each part on its own
  v2 * s, v2 / s, Dir * s  v2:  each part by the row above (vel2 stays vel2)

Write narrowing out: hp = max(0, hp - d) as u8. as is checked when the
game runs in ldh run (it stops when the value does not fit); as! wraps on
purpose and is never checked. -a on an unsigned a is refused; write
-(a as i16). Convert an integer for fx yourself: (n as fx).

x op= e works in x's type, so hp -= d stays u8. Plain arithmetic wraps;
+% -% *% (and +%=, -%=, *%=) say a wrap is meant: seed = seed *% 5 +% 1.
+| and -| (and +|=, -|=) stop at the type's ends: lives -|= 1 stops at 0.

Rounding: / truncates toward zero, and % takes the dividend's sign. fx and
px products, and as from fx or px to an integer, round down (floor).
floor, ceil and round are explicit. >> on a signed value floors, which is
not division for negatives. A fixed-point literal that is not a whole
number of 256ths is rounded to the nearest and warned about. Dividing by a
constant 0 is refused, and so is a constant shift count at or past the
width (hp << 8 on a u8): a shift never masks its count.

  min max clamp            in the common type;  abs keeps its type
  sign(x)                  an i8: -1, 0 or 1
  rand(1, 6)               1 to 6, both ends included; a proc-like call
  rng bag seeded 7         a named stream: bag.rand(0, 3); never seed 0
  sin(t, period), aim(from, to, speed, dirs)   read tables
  angle_of(v), rotated(v, by)   an angle is a u8, 256 to a turn

Traps: hp -= 2 can step over zero and wrap; test first or use -|=. 0.1 is not
exact in 256ths and warns: ldh fix writes the exact value. u32 with a
signed type wraps as i32 and warns. var k = 0 then k = k - 1 makes k an
i8, and warns: ldh fix writes var k: i8 = 0.

```ldh
game Numbers { target: dmg, edition: 1 }

var hp: u8 = 20
var speed: fx = 1.5
var x: px = 80

proc hurt(d: u8) { hp = max(0, hp - d) as u8 }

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

Codes: D-NARROWING, D-MIXED-WIDTH, D-NEGATE-UNSIGNED, D-LITERAL-RANGE, D-DIVIDE-BY-ZERO, D-TYPE-MISMATCH, D-RNG-SEED-ZERO, W-INEXACT-LITERAL, W-WIDENED-LOCAL, W-SHIFT-SIGNED-DIVIDE, W-MIXED-U32, L-COUNTER-WRAP
See also: types, traps
