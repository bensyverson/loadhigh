# Hits and handlers

Handlers run when something happens: on hit K as k when this actor first
overlaps a K, on press a for a button, when c when a condition turns true. A
handler that is busy ignores new triggers.

```ldh
game Events { target: dmg, edition: 1 }

sprite hero 8x8 (stand)
sprite coin 8x8 (spin)
var coins: u8 = 0

actor Coin 8x8 sprite coin {}
pool coin_pool: Coin[4]

actor Hero 8x8 sprite hero {
  on hit Coin as c { kill c; coins += 1 }
  every frame { if held.right { pos.x += 1 } }
}

scene Play {
  spawn Hero(pos: (8, 64))
  spawn Coin(pos: (64, 64)) in coin_pool
  wait until coins == 1
  goto Play
}

start Play
```

See also: actors, input
