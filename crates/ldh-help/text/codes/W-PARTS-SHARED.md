```ldh failing 4:7
sprite lead 16x16 (rest) part hat (bare, wide)
actor Singer 16x16 sprite lead { }
pool band: Singer[4]
scene Stage { spawn Singer in band }
```

```ldh fixed
sprite lead 16x16 (rest) part hat (bare, wide)
actor Singer 16x16 sprite lead { }
scene Stage { spawn Singer }
```
