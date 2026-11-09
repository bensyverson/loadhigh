# Integers, fx and px, records, unions, enums and optionals

Every value has a type. Integers are u8 i8 u16 i16 u32 i32 and bool; fx is
fixed point 8.8 for speeds, px is 16.8 for positions, v2 a px pair and vel2 an
fx pair. enum, record and union declare your own types; K? is a reference to
an actor that may be gone; values are never optional (u8? is an error).
A member or variant is Mood.calm, or .calm where a Mood is expected (an
assignment, an argument, a comparison, a match arm); with no expected type,
write the type: let m: Mood = .calm. A bare name in a pattern binds a name.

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
  mood = .angry
  match mood {
    .calm => { text "CALM" at (1, 2) }
    .angry => { text "GRR" at (1, 2) }
  }
  x += speed
}

start Play
```

Codes: D-LITERAL-RANGE, D-ANNOTATION-NEEDED, D-BARE-MEMBER
See also: numbers
