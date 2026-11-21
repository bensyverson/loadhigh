```ldh failing 3:3
proc add(a: u8, b: u8) { }
proc go() {
  add(1)
}
```

```ldh fixed
proc add(a: u8, b: u8) { }
proc go() {
  add(1, 2)
}
```
