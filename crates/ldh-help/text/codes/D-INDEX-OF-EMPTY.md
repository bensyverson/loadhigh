```ldh failing 4:13
record Foe { hp: u8 }
table foes: Foe (hp) {
}
var target: foes.Index
```

```ldh fixed
record Foe { hp: u8 }
table foes: Foe (hp) {
  SLIME: 12
}
var target: foes.Index
```
