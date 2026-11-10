```ldh failing 1:48
sprite lead 16x16 (rest) part hat (bare, wide, bare)
union Act { Idle, Move(by: i8, by: i8), Idle }
record Point { x: u8, y: u8, x: u8 }
proc step(n: u8, n: u8) {
}
```

```ldh fixed
sprite lead 16x16 (rest) part hat (bare, wide, tall)
union Act { Idle, Move(by: i8, far: i8), Jump }
record Point { x: u8, y: u8, z: u8 }
proc step(n: u8, m: u8) {
}
```
