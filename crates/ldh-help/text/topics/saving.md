# Saving to the cartridge

A var marked saved lives in the cartridge's battery-backed memory and survives
a power cycle. The game declares how much it needs with sram in its header.

```ldh
game Saving { target: dmg, edition: 1, sram: 8192 }

var best: u16 = 0 saved

scene Play {
  text "BEST {best}" at (1, 1)
  wait press a
  best += 1
  goto Play
}

start Play
```

See also: tests
