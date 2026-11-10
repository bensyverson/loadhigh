```ldh failing 3:22
enum Look { bare, wide }
proc show(l: Look) {
  match l { .bare => return, .wide => { } }
}
```

```ldh fixed
enum Look { bare, wide }
proc show(l: Look) {
  match l { .bare => { return }, .wide => { } }
}
```
