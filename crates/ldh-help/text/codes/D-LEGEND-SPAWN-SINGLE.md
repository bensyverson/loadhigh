```ldh failing 2:39
tiles ts (empty)
map field cell 8 legend { '.': empty, '@': empty spawn Dot } """@.@.@"""
actor Dot 8x8 {
  wait 99
}
```

```ldh fixed
tiles ts (empty)
map field cell 8 legend { '.': empty, '@': empty spawn Dot in dots } """@.@.@"""
actor Dot 8x8 {
  wait 99
}
pool dots: Dot[3]
```
