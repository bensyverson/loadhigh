```ldh failing 4:3
var hp: u8 = 30

proc heal(total: u16) {
  hp = total
}
```

```ldh fixed
var hp: u8 = 30

proc heal(total: u16) {
  hp = min(total, 255) as u8
}
```
