# Spawn from a pool and kill

A pool holds a fixed number of one kind; spawn into a full one does nothing.

```ldh
game Shots { target: dmg, edition: 1 }

sprite shot 8x8 (dot)
actor Shot 8x8 sprite shot {
  every frame {
    pos.y -= 2
    if pos.y < 8 { kill }
  }
}
pool shots: Shot[4]

scene Play {
  loop {
    wait press a
    spawn Shot(pos: (76, 120)) in shots
  }
}

start Play
```

Run: ldh run pool.ldh --logic-ticks 90 --keys "A@10 -A@11 A@20" --shot pool.png
Words: spawn, kill, bullet, shot
