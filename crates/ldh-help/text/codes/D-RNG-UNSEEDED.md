```ldh failing 1:5
rng bag
proc roll() -> u8 {
  let n = bag.rand(1, 6)
  return n
}
```

```ldh fixed
rng bag seeded 1
proc roll() -> u8 {
  let n = bag.rand(1, 6)
  return n
}
```
