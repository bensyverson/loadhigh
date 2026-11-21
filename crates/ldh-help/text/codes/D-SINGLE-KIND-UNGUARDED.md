```ldh failing 3:17
actor Ball 8x8 { }
actor Paddle 8x8 {
  every frame { Ball.pos.y = 0 }
}
```

```ldh fixed
actor Ball 8x8 { }
actor Paddle 8x8 {
  every frame { if Ball.alive { Ball.pos.y = 0 } }
}
```
