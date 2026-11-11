```ldh failing 5:23
var n: u8 = 0
proc reset() {
  n = 0
}
proc tick() { let r = reset() }
```

```ldh fixed
var n: u8 = 0
proc reset() {
  n = 0
}
proc tick() { reset() }
```
