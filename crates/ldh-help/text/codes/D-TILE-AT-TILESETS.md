```ldh failing 5:34
tiles forest (grass)
tiles cave (rock)
map a cell 8 tiles forest legend { '.': grass } """."""
map b cell 8 tiles cave legend { '.': rock } """."""
proc p(m: map) { let t = tile_at(m, 0, 0) }
```

```ldh fixed
tiles forest (grass)
tiles cave (rock)
map a cell 8 tiles forest legend { '.': grass } """."""
map b cell 8 tiles cave legend { '.': rock } """."""
proc p(m: forest.Map) { let t = tile_at(m, 0, 0) }
```
