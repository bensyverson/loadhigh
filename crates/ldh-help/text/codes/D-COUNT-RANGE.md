```ldh failing 2:27
scene Title {
  goto Song seamless fade 0
}
scene Song { }
```

```ldh fixed
scene Title {
  goto Song seamless fade 1
}
scene Song { }
```
