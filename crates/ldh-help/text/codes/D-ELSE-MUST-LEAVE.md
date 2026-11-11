```ldh failing 3:20
var misses: u8 = 0
proc count(n: u8) {
  guard n > 0 else { misses += 1 }
  misses = 0
}
```

```ldh fixed
var misses: u8 = 0
proc count(n: u8) {
  guard n > 0 else {
    misses += 1
    return
  }
  misses = 0
}
```
