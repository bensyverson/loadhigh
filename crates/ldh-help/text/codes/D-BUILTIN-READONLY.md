```ldh failing 5:3
sprite lead 16x16 (rest) part hat (bare, wide)

scene Flair {
  lead.hat = .wide
  lead.pending = false
}
```

```ldh fixed
sprite lead 16x16 (rest) part hat (bare, wide)

scene Flair {
  lead.hat = .wide
  wait until !lead.pending
}
```
