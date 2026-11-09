# Palettes and shades

The DMG shows four shades. A palette declaration names four of them in order,
and an actor's pal field picks one, or none for its sprite's own.

```ldh
game Palettes { target: dmg, edition: 1 }

sprite ship 8x8 (body)
palette flash_pal (black, darkgray, lightgray, white)

actor Ship 8x8 sprite ship {
  hurt: u8 = 0
  every frame {
    if hurt > 0 { hurt -= 1 }
    pal = if hurt > 0 { flash_pal } else { none }
  }
}

scene Play {
  spawn Ship(pos: (76, 68))
  wait press start
  goto Play
}

start Play
```

See also: drawing
