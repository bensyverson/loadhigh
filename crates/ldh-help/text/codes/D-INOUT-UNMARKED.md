```ldh failing 5:7
record Car { speed: u8 = 0 }
proc rev(inout car: Car) { car.speed += 1 }
proc go() {
  var me: Car = Car()
  rev(me)
}
```

```ldh fixed
record Car { speed: u8 = 0 }
proc rev(inout car: Car) { car.speed += 1 }
proc go() {
  var me: Car = Car()
  rev(&me)
}
```
