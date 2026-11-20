```ldh failing 4:3
sfx coin: tone E6 to A6 for 4
scene Stage {
  voices pulse2
  play coin
  loop { yield }
}
```

```ldh fixed
sfx coin: tone E6 to A6 for 4
scene Stage {
  voices pulse1
  play coin
  loop { yield }
}
```
