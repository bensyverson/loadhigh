# Maps, tiles, sprites and animation

Still art is tiles; moving art is sprites. A sprite declares its frames, and
anim plays a list of them. A part (part hat (bare, wide), after the frames or
on a line of its own; later parts name a sheet with from) swaps tiles in every
frame: assign it where settile may be called, and pending is true until it
shows. settile changes one cell of a ram map. The screen is 20 by 18 tiles.

```ldh
game Drawing { target: dmg, edition: 1 }

sprite hero 8x8 (stand, walk1, walk2) part hat (bare, cap) { walk: [walk1, walk2] every 8 }

actor Hero 8x8 sprite hero {
  every frame {
    if held.right { pos.x += 1; anim walk } else { anim none; frame = hero.stand }
    if pressed.a { hero.hat = .cap }
  }
}

scene Play {
  spawn Hero(pos: (8, 64))
  wait press start
  goto Play
}

start Play
```

See also: text
