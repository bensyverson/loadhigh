```ldh failing 3:37
var bend: i8 = 0
fn sway_at(i: u16) -> i8 { return bend }
let SWAY: i8[72] = [for i in 0..72: sway_at(i)]
```

```ldh fixed
fn sway_at(i: u16) -> i8 { return (i / 9) as i8 - 4 }
let SWAY: i8[72] = [for i in 0..72: sway_at(i)]
```
