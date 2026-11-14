# Tell another actor something happened

emit runs every matching on handler at once, inside the emit statement.

```ldh
game Tell { target: dmg, edition: 1 }
sprite dot 8x8 (d)
event Rang(times: u8)
actor Bell 8x8 sprite dot {
  on Rang(times) { repeat times { visible = !visible; yield } }
}
actor Ringer 8x8 sprite dot {
  on press a { emit Rang(6) }
}
scene Play {
  spawn Bell(pos: (40, 40))
  spawn Ringer(pos: (80, 40))
  wait press start
  goto Play
}
start Play
```

Run: ldh run tell.ldh --logic-ticks 30 --keys "A@5 -A@6" --state
Words: emit, event, message, signal, on
See also: events
