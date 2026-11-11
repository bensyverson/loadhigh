```ldh failing 3:6
union Act { Idle, Move(by: i8) }
proc step(a: Act) {
  if a == .Idle {
  }
}
```

```ldh fixed
union Act { Idle, Move(by: i8) }
proc step(a: Act) {
  if a is .Idle {
  }
}
```
