# Integers, fx and px, records, unions, enums and optionals

Every value has a type. Integers are u8 i8 u16 i16 u32 i32 and bool; fx is
fixed point 8.8 for speeds, px is 16.8 for positions, v2 a px pair and vel2 an
fx pair. enum, record and union declare your own types; K? is a reference to
an actor that may be gone; values are never optional (u8? is an error).

```ldh
game Types { target: dmg, edition: 1 }

enum Mood { calm, angry }
record Stats { hp: u8 = 10, atk: u8 = 2 }

var stats: Stats = Stats(hp: 12)
var mood: Mood = Mood.calm
var speed: fx = 1.5
var x: px = 80

scene Play {
  text "HP {stats.hp}" at (1, 1)
  wait press a
  mood = Mood.angry
  x += speed
}

start Play
```

Codes: D-LITERAL-RANGE
See also: numbers
