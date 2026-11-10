```ldh failing 1:1
struct Stats { hp: u8, atk: u8 }

var hero: Stats = Stats(hp: 12, atk: 3)
```

```ldh fixed
record Stats { hp: u8, atk: u8 }

var hero: Stats = Stats(hp: 12, atk: 3)
```
