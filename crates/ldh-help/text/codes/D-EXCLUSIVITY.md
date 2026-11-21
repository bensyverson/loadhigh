```ldh failing 5:3
record Hero { hp: u8 = 3 }
var party: Hero[4] = [Hero(), Hero(), Hero(), Hero()]
proc copy_hp(inout a: Hero, inout b: Hero) { a.hp = b.hp }
proc go(i: u8, j: u8) {
  copy_hp(&party[i], &party[j])
}
```

```ldh fixed
record Hero { hp: u8 = 3 }
var party: Hero[4] = [Hero(), Hero(), Hero(), Hero()]
proc copy_hp(inout a: Hero, b: Hero) { a.hp = b.hp }
proc go(i: u8, j: u8) {
  let from: Hero = party[j]
  copy_hp(&party[i], from)
}
```
