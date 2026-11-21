```ldh failing 2:6
var total: u8 = 0
proc sum(n: u8) {
  total += n
  if n > 0 { sum(n - 1) }
}
```

```ldh fixed
var total: u8 = 0
proc sum(n: u8) {
  var i: u8 = n
  while i > 0 max 255 {
    total += i
    i -= 1
  }
}
```
