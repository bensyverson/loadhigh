```ldh failing 4:3
picture title 160x144 from "title.png"
scene Play {
  wait press a
  blit(title, 0, 0)
}
```

```ldh fixed
picture title 160x144 from "title.png"
scene Play {
  wait press a
  cut { blit(title, 0, 0) }
}
```
