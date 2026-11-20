```ldh failing 2:8
record Room { cells: u8[32][32] }
record World { rooms: Room[9] }
var world: World
```

```ldh fixed
record Room { cells: u8[32][32] }
record World { rooms: Room[4] }
var world: World
```
