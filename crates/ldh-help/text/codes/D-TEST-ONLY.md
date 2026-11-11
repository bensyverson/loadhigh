```ldh failing 2:15
scene Title {
  let x: u8 = scroll_x_at(3)
  wait 1
}
```

```ldh fixed
scene Title {
  wait 1
}
test T "the third line is not scrolled" in Title {
  expect scroll_x_at(3) == 0
}
```
