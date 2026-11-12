```ldh failing 5:9
actor Ball 8x8 { hp: u8 = 3 }
pool balls: Ball[2]
var top: u8 = 0
proc look() {
  top = balls[0]?.hp
}
```

```ldh fixed
actor Ball 8x8 { hp: u8 = 3 }
pool balls: Ball[2]
var top: u8 = 0
proc look() {
  top = balls[0]?.hp ?? 0
}
```
