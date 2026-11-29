```ldh failing 4:13
game T { target: dmg, edition: 1 }
scene S {
  messages rows 4 at row 14
  await say "The woods are loud."
}
start S
```

```ldh fixed
game T { target: dmg, edition: 1 }
scene S {
  messages rows 4 at row 14
  await say "The woods are lou"
}
start S
```
