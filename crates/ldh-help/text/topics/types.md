# Integers, fx and px, records, unions, enums and optionals

  u8 i8 u16 i16 u32 i32    integers; two types never mix (ldh help numbers)
  bool                     true, false
  fx                       fixed point 8.8, -128 to 127.996: speeds
  px                       fixed point 16.8: positions in pixels
  v2, vel2                 a pair of px (pos), a pair of fx (velocity)
  text                     a literal or template; shown, never built
  sprite tiles map palette sfx song picture font canvas   asset handles

An integer literal takes the type its place needs, else u8; 1.5 is an fx.

  enum Mood { calm, angry }              Mood.calm, or .calm where expected
  record Stats { hp: u8 = 10, atk: u8 }  Stats(atk: 2); == compares fields
  union Act { Hit(d: u8), Miss }         .Hit(d: 3); test with is or match
  table foes: Stats (hp, atk) { SLIME: 12 5 }   rows in ROM: foes.SLIME.hp
  var a: u8[3] = [1, 2, 3]               a[i]; a.len; for (i, x) in a
  var undo: ring<Move, 32>               push, pop, top, size, clear; undo[0]
                                         is the oldest, which a full push drops

Dir { up, down, left, right } is built in and acts as a unit v2: pos +
d * 8. With no expected type, write the type: let m: Mood = .calm. An
integer is an enum or a sprite's frame only by as: k as Dir, k as hero.

A tuple is a v2 or vel2 by its context: pos + (4, -8). let (a, b, c) =
(1, 2, 3) is sugar: abc is not a tuple, it's three variables.

Matching: match must cover every variant. A variant with a payload takes
one pattern per field, .Hit(d) or .Hit(_). A bare name in a pattern binds.
x is .Miss tests the tag alone. A table's rows match as an enum's members:
foes.SLIME, or .SLIME where a foes.Row is expected; r == 1 is refused.

Optionals: only references and Dir? are optional types: Hero? is an actor
or none. Unwrap before use, passing it included: if let h { hurt(h) } or
guard let h else { return } keep the name h, as a let; if let t = x,
t.hp < 3 { } chains like &&; let t = x else { ... } binds t. h != none is
a test and unwraps nothing. A guard's else must leave; kill self leaves. A
wait ends an unwrap of a kind some kill can kill. Testing what cannot be
none, or a none => arm on it, is refused. A field is unwrapped only into a
new name. u8? is refused: use a union or sentinel.
Chains: b?.hp is none when b is, else its hp: if let h = bs[0]?.hp { }.
b?.hp = 0 writes only if b is there. b?.hp ?? 0 is 0 when b?.hp is none,
the 0 evaluated only then. Use a chain up with if let, ??, == or !=.

Traps: == takes no union (use is or match) and no text. Mood alone is
not a value; write Mood.calm. A record copies on assignment, a table row
too where a record is declared (var s: Stats = foes.SLIME); var r =
foes.SLIME holds the row, and writing a table, through r too, is refused.

```ldh
game Types { target: dmg, edition: 1 }

enum Mood { calm, angry }
record Stats { hp: u8 = 10, atk: u8 = 2 }
union Act { Hit(d: u8), Miss }

var stats: Stats = Stats(hp: 12)
var mood: Mood = Mood.calm

fn act_for(m: Mood) -> Act {
  if m == .angry { return .Hit(d: 3) }
  return .Miss
}

scene Play {
  text "HP {stats.hp:3}" at (1, 1)
  wait press a
  mood = .angry
  let act = act_for(mood)
  match act {
    .Hit(d) => { stats.hp = stats.hp -| d }
    .Miss => { text "MISS" at (1, 2) }
  }
  if act is .Miss { mood = .calm }
  goto Play
}

start Play
```

Codes: D-LITERAL-RANGE, D-ANNOTATION-NEEDED, D-BARE-MEMBER, D-TYPE-MISMATCH, D-MATCH-NOT-EXHAUSTIVE, D-PATTERN-MISSING-PAYLOAD, D-LET-REFUTABLE, D-OPTIONAL-VALUE, D-OPTIONAL-RESULT, D-OPTIONAL-UNCHECKED, D-NEVER-NONE, D-ELSE-MUST-LEAVE, D-UNWRAP-NOT-LOCAL, D-ROM-WRITE, D-UNION-EQUALITY, D-TEXT-EQUALITY, D-TYPE-AS-VALUE
See also: numbers, actors, scripts
