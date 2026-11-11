```ldh failing 3:18
union Act { Idle, Move(by: i8) }
record Foe { act: Act }
table foes: Foe (act) { SLIME: .Idle }
```

```ldh fixed
enum Moves { idle, move }
record Foe { act: Moves, by: i8 }
table foes: Foe (act, by) { SLIME: .idle 0 }
```
