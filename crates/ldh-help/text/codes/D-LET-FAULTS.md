```ldh failing 4:5
fn per(n: u8) -> u8 {
  return 60 / n
}
let STEP: u8 = per(0)
scene Play { loop { yield } }
start Play
```

```ldh fixed
fn per(n: u8) -> u8 {
  return 60 / n
}
let STEP: u8 = per(4)
scene Play { loop { yield } }
start Play
```
