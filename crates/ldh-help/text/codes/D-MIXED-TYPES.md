```ldh failing 4:11
var total: u16 = 0

proc score(points: u8) {
  total = total + points
}
```

```ldh fixed
var total: u16 = 0

proc score(points: u8) {
  total = total + (points as u16)
}
```
