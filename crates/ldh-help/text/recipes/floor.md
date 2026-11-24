# Generate a level again from a saved seed

Reseed a stream, then draw from it: one seed, one floor (1 to 65535).

```ldh
game Floor { target: dmg, edition: 1, sram: 8192 }
tiles dungeon (open, rock)
map level cell 8 ram legend { '.': open } """
{.*20}
"""
rng gen seeded 1
var seed: u16 = 1 saved
scene Play {
  if has_save(0) { let ok = restore(0) } else { seed = (ticks as! u16) | 1; save(0) }
  map level
  gen.reseed(seed)
  for i in 0..30 {
    let x = gen.rand(0, 19)
    settile(level, x, 0, dungeon.rock)
  }
  loop { yield }
}
start Play
```

Run: ldh check floor.ldh
Words: dungeon, procedural, random, seed, reseed, floor, generate
See also: numbers, saving
