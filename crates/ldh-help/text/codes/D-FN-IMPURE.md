```ldh failing 3:3
var msg: u8 = 0
fn bump() -> u8 {
  msg = 1
  return msg
}
```

```ldh fixed
var msg: u8 = 0
proc bump() -> u8 {
  msg = 1
  return msg
}
```
