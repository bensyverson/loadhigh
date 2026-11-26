```ldh failing 4:14
canvas pad 16x16
sprite brush 8x8 (a, b)
proc put(s: sprite) {
  stamp(pad, s, 0, 8, 8)
}
```

```ldh fixed
canvas pad 16x16
sprite brush 8x8 (a, b)
proc put() {
  stamp(pad, brush, 0, 8, 8)
}
```
