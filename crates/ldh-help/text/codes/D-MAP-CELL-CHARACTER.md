```ldh failing 4:2
tiles ts (empty, wall)
map level cell 8 ram legend { '.': empty, '#': wall } """
.#
.@
"""
```

```ldh fixed
tiles ts (empty, wall)
map level cell 8 ram legend { '.': empty, '#': wall, '@': empty } """
.#
.@
"""
```
