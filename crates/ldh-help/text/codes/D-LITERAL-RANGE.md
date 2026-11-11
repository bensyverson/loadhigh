```ldh failing 4:16
var xs: u8[4] = [0, 0, 0, 0]
var slots: u8[0] = []
proc start_day() {
  let hp: u8 = 300
  xs[89] = slots[0]
}
```

```ldh fixed
var xs: u8[4] = [0, 0, 0, 0]
var slots: u8[1] = [0]
proc start_day() {
  let hp: u8 = 255
  xs[3] = slots[0]
}
```
