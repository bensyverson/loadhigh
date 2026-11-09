```ldh failing 4:3
var slots: u8[8] = [0, 0, 3, 0, 5, 0, 0, 1]
fn first_empty() -> u8 {
  var i: u8 = 0
  while i < 8 && slots[i] != 0 { i += 1 }
  return i
}
```

```ldh fixed
var slots: u8[8] = [0, 0, 3, 0, 5, 0, 0, 1]
fn first_empty() -> u8 {
  var i: u8 = 0
  while i < 8 && slots[i] != 0 max 8 { i += 1 }
  return i
}
```
