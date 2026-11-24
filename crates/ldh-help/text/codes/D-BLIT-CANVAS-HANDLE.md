```ldh failing 3:8
canvas pad 16x16
proc show(c: canvas) {
  blit(c, 1, 1)
}
```

```ldh fixed
canvas pad 16x16
proc show() {
  blit(pad, 1, 1)
}
```
