```ldh failing 1:18
proc walk(n: u8, n: u8) {}
proc walk() {}
use std.platformer { control }
proc control() {}
use std.sound
proc sound() {}
```

```ldh fixed
proc walk(n: u8, m: u8) {}
proc stroll() {}
use std.platformer
proc control() {}
use std.sound
proc chime() {}
```
