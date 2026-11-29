```ldh failing 4:46
game T { target: dmg, edition: 1 }
scene S {
  messages rows 4 at row 14
  await dialog "Why?" choice ["TO LIGHT IT", "TO LOOK"]
}
start S
```

```ldh fixed
game T { target: dmg, edition: 1 }
scene S {
  messages rows 4 at row 14
  await dialog "Why?" choice ["LIGHT IT", "LOOK"]
}
start S
```
