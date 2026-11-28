# Save and load progress

Mark vars saved, restore them once at the start, save when they change.

```ldh
game Save { target: dmg, edition: 1, sram: 8192 }
var best: u16 = 0 saved
scene Title {
  if has_save(0) {
    let ok = restore(0)
  }
  center("BEST {best:5}", 8)
  wait press a
  best +|= 1
  save(0)
  goto Title
}
start Title
```

Run: ldh trace save.ldh --logic-ticks 30 --keys "A@5"
(ldh run --sav is not built yet; ldh run runs without it)
Words: load, restore, sram, battery, progress
See also: saving
