```ldh failing 2:5
game Toy { target: dmg, edition: 1, rom: 32k }
var best: u8 = 0 saved
```

```ldh fixed
game Toy { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 0 saved
```
