# Scroll a map wider than the screen

Set camera each tick; it is clamped to the map, and new columns stream in.

```ldh
game Scroll { target: dmg, edition: 1 }
sprite hero 8x8 (s)
tiles land (sky, hill)
map wide cell 8 legend { '.': sky, '^': hill, '@': sky spawn Hero } """
{.*64}
.@{.*30}^^^{.*29}
{^*64}
"""
actor Hero 8x8 sprite hero {
  every frame {
    pos.x += (held.right as i8 - held.left as i8) as px
    camera = (pos.x - 76, 0)
  }
}
scene Level { map wide; wait press start; goto Level }
start Level
```

Run: ldh run scroll.ldh --logic-ticks 200 --keys "RIGHT@5" --shot scroll.png
Words: camera, scrolling, follow, stream
See also: drawing
