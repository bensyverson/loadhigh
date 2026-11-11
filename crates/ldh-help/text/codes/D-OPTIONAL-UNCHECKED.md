```ldh failing 4:3
actor Ball 8x8 { vx: i8 = 0 }
scene Main {
  let b = spawn Ball(pos: (8, 8))
  b.vx = 2
}
```

```ldh fixed
actor Ball 8x8 { vx: i8 = 0 }
scene Main {
  let b = spawn Ball(pos: (8, 8)) else { return }
  b.vx = 2
}
```
