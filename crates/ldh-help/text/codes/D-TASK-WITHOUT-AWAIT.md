```ldh failing 3:3
task step() { wait 1 }
scene Play {
  step()
}
```

```ldh fixed
task step() { wait 1 }
scene Play {
  await step()
}
```
