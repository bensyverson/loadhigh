```ldh failing 2:5
actor Ball 8x8 { loop { yield } }
var target: Ball? = none saved
game Hi { target: dmg, edition: 1, sram: 8192 }
```

```ldh fixed
actor Ball 8x8 { loop { yield } }
var target_index: u8 = 0 saved
game Hi { target: dmg, edition: 1, sram: 8192 }
```
