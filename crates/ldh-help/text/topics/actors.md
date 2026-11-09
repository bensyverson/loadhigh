# Actor kinds, pools, spawn and kill

An actor kind declares an on-screen object with fields, handlers and a script.
A pool holds a fixed number of one kind; spawn into it may fail, and kill
frees the slot next tick. Hold an actor across a wait only as K?.

```ldh
game Actors { target: dmg, edition: 1 }

sprite shot 8x8 (dot)

actor Shot 8x8 sprite shot {
  every frame {
    pos.y -= 2
    if pos.y < 8 { kill }
  }
}
pool shots: Shot[4]

scene Play {
  loop {
    wait press a
    spawn Shot(pos: (76, 120)) in shots
  }
}

start Play
```

Codes: D-REF-ACROSS-WAIT, D-SINGLE-KIND-UNGUARDED
See also: events
