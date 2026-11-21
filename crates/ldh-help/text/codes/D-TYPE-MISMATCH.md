```ldh failing 3:11
var lives: u8 = 3
proc hit(alive: bool) {
  lives = alive
}
```

```ldh fixed
var lives: u8 = 3
proc hit(alive: bool) {
  lives = alive as u8
}
```
