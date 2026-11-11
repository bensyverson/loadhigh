```ldh failing 5:6
actor Ball 8x8 {
  vx: i8 = 0
}
proc push(b: Ball) {
  if b != none { b.vx = 1 }
}
```

```ldh fixed
actor Ball 8x8 {
  vx: i8 = 0
}
proc push(b: Ball) {
  b.vx = 1
}
```
