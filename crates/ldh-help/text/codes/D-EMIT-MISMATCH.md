```ldh failing 5:15
event Scored(points: u8)
scene Play {
  var won: bool = true
  emit Scored(10)
  emit Scored(won)
}
```

```ldh fixed
event Scored(points: u8)
event Won(yes: bool)
scene Play {
  var won: bool = true
  emit Scored(10)
  emit Won(won)
}
```
