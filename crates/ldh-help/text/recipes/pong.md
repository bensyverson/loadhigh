# Serve a ball and bounce it off a paddle

```ldh
game Pong { target: dmg, edition: 1 }
sprite bar 8x24 (b); sprite ball 8x8 (d)
actor Paddle 8x24 sprite bar {
  every frame { pos.y = clamp(pos.y + ((held.down as i8 - held.up as i8) as px) * 2, 8, 120) }
}
actor Ball 8x8 sprite ball {
  vx: i8 = -1; vy: i8 = 1
  on hit Paddle when vx < 0 { vx = -vx }
  every frame {
    pos.x += vx as px; pos.y += vy as px
    if pos.y <= 8 && vy < 0 || pos.y >= 136 && vy > 0 { vy = -vy }
  }
}
scene Play {
  spawn Paddle(pos: (8, 64))
  wait 60
  let b = spawn Ball(pos: (76, 72)) else { goto Play }
  wait until b.pos.x <= -8 || b.pos.x >= 160
  goto Play
}
start Play
```

Run: ldh run pong.ldh --logic-ticks 240 --keys "DOWN@70 -DOWN@100" --shot pong.png
Words: genre, paddle, bounce, serve
