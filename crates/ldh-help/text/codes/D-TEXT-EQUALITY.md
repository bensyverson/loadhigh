```ldh failing 3:6
var answer: text = "YES"
proc decide() {
  if answer == "YES" {
  }
}
```

```ldh fixed
enum Pick { yes, no }
var answer: Pick = .yes
proc decide() {
  if answer == .yes {
  }
}
```
