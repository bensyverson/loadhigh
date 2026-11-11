```ldh failing 4:15
scene Play {
  var won: bool = true
  emit Scored(10)
  emit Scored(won)
}
```

```ldh fixed
scene Play {
  var won: bool = true
  emit Scored(10)
  emit Won(won)
}
```
