```ldh failing 3:9
sprite lead 16x16 from "lead.png" (rest, sing)
  part who (frog, bear)
  shift who.frog (sing: (0, -2))
  part hat from "hat.png" (bare, cap)
```

```ldh fixed
sprite lead 16x16 from "lead.png" (rest, sing)
  part who (frog, bear)
  part hat from "hat.png" (bare, cap)
  shift who.frog (sing: (0, -2), rest: (0, 0)) except (bare)
```
