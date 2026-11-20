```ldh failing 6:31
record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  4
}
proc show(r: cs.Row) { text "{r}" at (0, 0) }
```

```ldh fixed
record R { hp: u8 }
table cs: R (hp) {
  BAT: 3
  4
}
proc show(r: cs.Row) { text "{r as u8}" at (0, 0) }
```
