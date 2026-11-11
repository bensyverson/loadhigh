# Animate water tiles

animtiles swaps a tile kind's pixels in place, so every cell that shows it
moves at once and the map itself never changes.

```ldh
game Water { target: dmg, edition: 1 }
tiles shore (sand, water1, water2, water3)
animtiles waves (water1, water2, water3, water2) every 12
map beach cell 8 legend { '.': sand, '~': water1 } """
{.*20}
{~*20}
{~*20}
"""
scene Beach {
  map beach
  wait press start
  goto Beach
}
start Beach
```

Run: ldh run water.ldh --logic-ticks 60 --shot water.png
Words: animtiles, animate, tiles, waves
See also: drawing
