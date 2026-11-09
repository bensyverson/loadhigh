```ldh failing 5:3
actor Bomb 8x8 { every frame { if pos.y > 150 { kill } } }
scene Play {
  let b = spawn Bomb(pos: (76, 40)) else { goto Play }
  wait 30
  b.pos.y = 0
}
```

```ldh fixed
actor Bomb 8x8 { every frame { if pos.y > 150 { kill } } }
scene Play {
  let b = spawn Bomb(pos: (76, 40))
  wait 30
  if let s = b { s.pos.y = 0 }
}
```
