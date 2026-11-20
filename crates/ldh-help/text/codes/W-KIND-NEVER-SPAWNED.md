```ldh failing 1:7
actor Shot 8x8 { }
actor Hero 8x8 { }
scene S { spawn Hero }
start S
```

```ldh fixed
actor Shot 8x8 { }
actor Hero 8x8 { spawn Shot }
scene S { spawn Hero }
start S
```
