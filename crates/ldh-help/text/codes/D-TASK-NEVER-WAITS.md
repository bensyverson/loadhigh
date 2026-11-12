```ldh failing 3:1
var total: u16 = 0

task add_coin(n: u8) {
  total += n as u16
}
```

```ldh fixed
var total: u16 = 0

proc add_coin(n: u8) {
  total += n as u16
}
```
