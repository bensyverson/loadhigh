```ldh failing 4:7
union Action { Heal(amount: u8), Run }

fn healing(a: Action) -> u8 {
  let .Heal(amount) = a
  return amount
}
```

```ldh fixed
union Action { Heal(amount: u8), Run }

fn healing(a: Action) -> u8 {
  let .Heal(amount) = a else { return 0 }
  return amount
}
```
