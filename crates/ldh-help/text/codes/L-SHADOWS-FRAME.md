```ldh failing 4:16
sprite hero 8x8 (stand, dead)
actor Hero 8x8 sprite hero {
  dead: bool = false
  on press a { dead = true }
}
scene S { spawn Hero }
```

```ldh fixed
sprite hero 8x8 (stand, slain)
actor Hero 8x8 sprite hero {
  dead: bool = false
  on press a { dead = true; frame = slain }
}
scene S { spawn Hero }
```
