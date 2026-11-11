```ldh failing 6:33
tiles forest (grass)
tiles cave (rock)
map a cell 8 tiles forest legend { '.': grass } """."""
map b cell 8 tiles cave legend { '.': rock } """."""
let LEVELS = [a, b]
proc p(i: u8) { let t = tile_at(LEVELS[i], 0, 0) }
```

```ldh fixed
tiles forest (grass)
tiles cave (rock)
map a cell 8 tiles forest legend { '.': grass } """."""
map b cell 8 tiles cave legend { '.': rock } """."""
let LEVELS = [a, b]
proc p(i: u8) { let q = props_at(LEVELS[i], 0, 0) }
```
