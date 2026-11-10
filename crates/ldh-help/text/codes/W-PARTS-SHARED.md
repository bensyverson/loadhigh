```ldh failing 4:7
sprite lead 16x16 (rest) part hat (bare, wide)
actor Singer 16x16 sprite lead { }
pool band: Singer[2]
scene Stage { spawn Singer in band; spawn Singer in band }
```

```ldh fixed
sprite lead 16x16 (rest) part hat (bare, wide)
sprite choir 16x16 (rest) part hat (bare, wide)
actor Singer 16x16 sprite lead { }
actor Backer 16x16 sprite choir { }
scene Stage { spawn Singer; spawn Backer }
```
