```ldh failing 2:13
var sky_x: u8 = 0
raster road scroll.z {
  lines 0..48: sky_x
}
```

```ldh fixed
var sky_x: u8 = 0
raster road scroll.x {
  lines 0..48: sky_x
}
```
