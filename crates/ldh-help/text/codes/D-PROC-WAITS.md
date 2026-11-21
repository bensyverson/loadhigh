```ldh failing 1:15
proc hurt() { wait 3 }
scene Play { hurt() }
```

```ldh fixed
task hurt() { wait 3 }
scene Play { await hurt() }
```
