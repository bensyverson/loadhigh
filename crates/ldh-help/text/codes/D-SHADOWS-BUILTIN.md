```ldh failing 1:7
union Choice { Yes, No }
var ticks: u8 = 0
proc start_day(line: u8) {
  let pos = 0
}
```

```ldh fixed
union Answer { Yes, No }
var elapsed: u8 = 0
proc start_day(row: u8) {
  let spot = 0
}
```
