# Palettes and shades

The DMG shows four shades. A palette declaration names four of them in order,
and an actor's pal field picks one, or none for its sprite's own. bg.pal sets
the background's palette, so a flash is bg.pal = flash_pal, a wait, and back.

```ldh
game Palettes { target: dmg, edition: 1 }

sprite ship 8x8 (body)
palette plain (white, lightgray, darkgray, black)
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
  bg.pal = flash_pal
  wait 4
  bg.pal = plain
  wait press start
  goto Play
}

start Play
```

See also: drawing
