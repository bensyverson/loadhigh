```ldh failing 3:27
union Action { Idle, Heal(target: u8) }
proc act(a: Action) {
  match a { .Idle => { }, .Heal => { } }
}
```

```ldh fixed
union Action { Idle, Heal(target: u8) }
proc act(a: Action) {
  match a { .Idle => { }, .Heal(_) => { } }
}
```
