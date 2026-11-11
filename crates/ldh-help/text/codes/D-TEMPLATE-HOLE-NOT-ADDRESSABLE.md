```ldh failing 3:23
var atk: u8 = 3
scene Main {
  let msg = "Hit for {atk * 2}!"
  await say msg
}
```

```ldh fixed
var atk: u8 = 3
scene Main {
  let d = atk * 2
  let msg = "Hit for {d}!"
  await say msg
}
```
