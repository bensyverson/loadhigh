```ldh failing 5:14
var speed: u8 = 0
proc move_to(x: u8, pace: u8 = 1) { speed = x + pace }

proc go() {
  move_to(4, x: 2)
}
```

```ldh fixed
var speed: u8 = 0
proc move_to(x: u8, pace: u8 = 1) { speed = x + pace }

proc go() {
  move_to(4, pace: 2)
}
```
