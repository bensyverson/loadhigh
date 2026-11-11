```ldh failing 3:12
var n: u8 = 3
proc show() {
  text "{n:02x}" at (0, 0)
}
```

```ldh fixed
var n: u8 = 3
proc show() {
  text "{n:02}" at (0, 0)
}
```
