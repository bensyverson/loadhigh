```ldh failing 4:6
actor Ball 8x8 { hp: u8 = 3; loop { yield } }

proc hurt(b: Ball?) {
  if var b { b.hp -= 1 }
}
```

```ldh fixed
actor Ball 8x8 { hp: u8 = 3; loop { yield } }

proc hurt(b: Ball?) {
  if let b { b.hp -= 1 }
}
```
