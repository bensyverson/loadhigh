```ldh failing 3:3
enum Action { Attack, Heal }
proc act(a: Action) {
  match a {
    .Attack => { }
  }
}
```

```ldh fixed
enum Action { Attack, Heal }
proc act(a: Action) {
  match a {
    .Attack => { }
    .Heal => { }
  }
}
```
