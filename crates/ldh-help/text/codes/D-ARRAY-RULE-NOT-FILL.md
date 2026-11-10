```ldh failing 2:41
fn ramp(i: u16) -> u8 { return (i * 2) as u8 }
var steps: u8[8] = [for i in 0..8: ramp(i)]
```

```ldh fixed
fn ramp(i: u16) -> u8 { return (i * 2) as u8 }
let RAMP: u8[8] = [for i in 0..8: ramp(i)]
var steps: u8[8] = [for i in 0..8: 0]
```
