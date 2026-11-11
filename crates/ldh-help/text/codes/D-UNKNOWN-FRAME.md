```ldh failing 3:24
sprite hero 8x8 (stand, jump)
actor Hero 8x8 sprite hero {
  on press a { frame = jmup }
}
```

```ldh fixed
sprite hero 8x8 (stand, jump)
actor Hero 8x8 sprite hero {
  on press a { frame = jump }
}
```
