```ldh failing 5:15
game T { target: dmg, edition: 1 }
var t: text = "X"
scene S {
  messages rows 4 at row 14
  await menu ["BUY {t}"]
}
start S
```

```ldh fixed
game T { target: dmg, edition: 1 }
scene S {
  messages rows 4 at row 14
  await menu ["BUY A SWORD"]
}
start S
```
