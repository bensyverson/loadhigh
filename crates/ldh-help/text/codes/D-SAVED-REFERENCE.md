```ldh failing 2:5
actor Ball 8x8 { loop { yield } }
var target: Ball? = none saved
```

```ldh fixed
actor Ball 8x8 { loop { yield } }
var target_index: u8 = 0 saved
```
