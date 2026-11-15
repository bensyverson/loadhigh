```ldh failing 1:23
record Node { hp: u8, next: Node }
var nodes: Node[4]
```

```ldh fixed
record Node { hp: u8, next: nodes.Index }
var nodes: Node[4]
```
