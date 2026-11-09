# Saving to the cartridge

A var marked saved belongs to the save record, but nothing is saved or loaded
by itself: at power-on saved vars take their initializers, and the game calls
restore(slot) to load and save(slot) to write the record to the cartridge's
battery-backed memory. has_save(slot) says whether a slot holds one. The
header's sram picks the cartridge.

```ldh
game Saving { target: dmg, edition: 1, sram: 8192 }

var best: u16 = 0 saved

scene Play {
  if has_save(0) {
    let loaded = restore(0)
  }
  text "BEST {best}" at (1, 1)
  wait press a
  best += 1
  save(0)
  goto Play
}

start Play
```

See also: tests
