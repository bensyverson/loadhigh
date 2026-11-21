```ldh failing 3:3
proc f() {
  let x: u8 = 1
  x = 2
}
```

```ldh fixed
proc f() {
  var x: u8 = 1
  x = 2
}
```
