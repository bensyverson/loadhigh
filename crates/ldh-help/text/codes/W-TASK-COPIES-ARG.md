```ldh failing 2:13
record Path { a: v2, b: v2, c: v2 }
task spiral(path: Path) {
  wait 1
}
```

```ldh fixed
record Path { a: v2, b: v2, c: v2 }
actor Boss 8x8 {
  path: Path = Path(a: (0, 0), b: (0, 0), c: (0, 0))
}
task spiral(boss: Boss) {
  wait 1
}
```
