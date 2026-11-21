```ldh failing 5:3
actor Paddle 8x8 { }
pool paddles: Paddle[2]
scene Play {
  spawn Paddle(pos: (8, 8))
  Paddle.pos.y = 0
}
```

```ldh fixed
actor Paddle 8x8 { }
pool paddles: Paddle[2]
scene Play {
  spawn Paddle(pos: (8, 8))
  if let p = paddles.first { p.pos.y = 0 }
}
```
