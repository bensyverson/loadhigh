```ldh failing 6:26
var hp: u8 = 0
proc leave() -> u8 {
  if hp == 0 { goto Won }
  return hp
}
actor Coin 8x8 { k: u8 = leave() }
scene Won { spawn Coin() }
```

```ldh fixed
var hp: u8 = 0
actor Coin 8x8 {
  k: u8 = hp
  if hp == 0 { goto Won }
}
scene Won { spawn Coin() }
```
