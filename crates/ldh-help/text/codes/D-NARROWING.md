```ldh failing 4:3
var hp: u8 = 30

proc strike(dmg: u8) {
  hp = hp - dmg
}
```

```ldh fixed
var hp: u8 = 30

proc strike(dmg: u8) {
  hp = hp -| dmg
}
```
