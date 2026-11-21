```ldh failing 2:25
record Body { grounded: bool = false }
proc land(body: Body) { body.grounded = true }
```

```ldh fixed
record Body { grounded: bool = false }
proc land(inout body: Body) { body.grounded = true }
```
