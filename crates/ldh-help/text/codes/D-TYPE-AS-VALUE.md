```ldh failing 3:17
enum Mood { calm, cross }
proc start_day() {
  var m: Mood = Mood
}
```

```ldh fixed
enum Mood { calm, cross }
proc start_day() {
  var m: Mood = Mood.calm
}
```
