```ldh failing 1:32
actor Coin 8x8 { every frame { Level.won = true } }
scene Level {
  won: bool = false
  spawn Coin(pos: (8, 8))
}
scene Bonus { spawn Coin(pos: (8, 8)) }
```

```ldh fixed
var won: bool = false
actor Coin 8x8 { every frame { won = true } }
scene Level { spawn Coin(pos: (8, 8)) }
scene Bonus { spawn Coin(pos: (8, 8)) }
```
