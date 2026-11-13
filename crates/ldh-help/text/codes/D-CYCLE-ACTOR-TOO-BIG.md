```ldh failing 5:15
sprite ship 16x16 (a)
sprite boss 80x64 (a)
actor Ship 16x16 sprite ship {}
actor Boss 80x64 sprite boss {}
scene Stage { sprites cycle keep Ship
  spawn Boss() }
```

```ldh fixed
sprite ship 16x16 (a)
sprite boss 64x64 (a)
actor Ship 16x16 sprite ship {}
actor Boss 64x64 sprite boss {}
scene Stage { sprites cycle keep Ship
  spawn Boss() }
```
