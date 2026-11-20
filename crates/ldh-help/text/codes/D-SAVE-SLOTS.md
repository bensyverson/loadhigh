```ldh failing 1:60
game Hi { target: dmg, edition: 1, sram: 8192, save_slots: 255 }
var map_seen: u8[40] saved
```

```ldh fixed
game Hi { target: dmg, edition: 1, sram: 8192, save_slots: 100 }
var map_seen: u8[40] saved
```
