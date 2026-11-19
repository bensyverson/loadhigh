```ldh failing 1:6
game Hi { target: dmg, edition: 1 }
var best: u16 = 0 saved
```

```ldh fixed
game Hi { target: dmg, edition: 1, sram: 8192 }
var best: u16 = 0 saved
```
