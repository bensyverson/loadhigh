```ldh failing 4:12
actor Ball 8x8 {
  target: Ball? = none
  every frame {
    if let target { kill }
  }
}
```

```ldh fixed
actor Ball 8x8 {
  target: Ball? = none
  every frame {
    if let t = target { kill }
  }
}
```
