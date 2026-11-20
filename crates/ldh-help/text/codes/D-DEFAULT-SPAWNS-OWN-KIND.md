```ldh failing 5:29
proc fire() -> u8 {
  spawn Shot() in shots
  return 1
}
actor Shot 8x8 { ammo: u8 = fire() }
pool shots: Shot[4]
scene S { spawn Shot() in shots }
```

```ldh fixed
actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
scene S { spawn Shot() in shots }
```
