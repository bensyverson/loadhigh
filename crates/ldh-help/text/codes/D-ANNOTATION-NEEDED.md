```ldh failing 2:11
proc f() {
  let d = .down
}
```

```ldh fixed
proc f() {
  let d: Dir = .down
}
```
