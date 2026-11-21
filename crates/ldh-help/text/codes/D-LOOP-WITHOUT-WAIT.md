```ldh failing 3:3
var tries: u8 = 0
scene Play {
  while tries < 3 {
    tries += 1
  }
}
```

```ldh fixed
var tries: u8 = 0
scene Play {
  while tries < 3 {
    tries += 1
    yield
  }
}
```
