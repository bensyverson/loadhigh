```ldh failing 3:15
sprite lead 16x16 (rest) part hat (bare, wide)

var kept_hat: lead.Hat = .bare
```

```ldh fixed
sprite lead 16x16 (rest) part hat (bare, wide)

var kept_hat: u8 = 0

proc wear() {
  if kept_hat == 0 { lead.hat = .bare } else { lead.hat = .wide }
}
```
