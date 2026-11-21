```ldh failing 3:6
var side: u8 = 0
scene Play {
  if rand(0, 1) == 0 { side = 1 }
}
```

```ldh fixed
var side: u8 = 0
scene Play {
  let r: u8 = rand(0, 1)
  if r == 0 { side = 1 }
}
```
