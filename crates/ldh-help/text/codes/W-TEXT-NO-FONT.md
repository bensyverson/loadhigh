```ldh failing 3:3
game Shop { target: dmg, edition: 1 }
scene Menu {
  center("PAUSED", 8)
  loop { yield }
}
start Menu
```

```ldh fixed
game Shop { target: dmg, edition: 1, font: arcade }
font arcade fixed from "assets/fonts/arcade.yaff"
scene Menu {
  center("PAUSED", 8)
  loop { yield }
}
start Menu
```
