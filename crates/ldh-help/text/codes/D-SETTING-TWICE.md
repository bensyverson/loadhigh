```ldh failing 3:3
scene Stage {
  voices pulse1
  voices wave
  wait 1
}
```

```ldh fixed
scene Stage {
  voices pulse1, wave
  wait 1
}
```
