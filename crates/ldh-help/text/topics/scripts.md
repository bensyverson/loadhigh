# fn, proc and task: what may write and what may wait

A fn is pure and returns a value. A proc may write fields but never waits. A
task may wait, and is called with await. All three are declared at the top
level.

```ldh
game Scripts { target: dmg, edition: 1 }

var score: u16 = 0

fn bonus(n: u16) -> u16 { return n + 5 }

proc add(n: u16) { score += n }

task flash() {
  text "HIT" at (8, 8)
  wait 20
  text "   " at (8, 8)
}

scene Play {
  loop {
    wait press a
    add(bonus(5))
    await flash()
  }
}

start Play
```

Codes: D-TASK-NEVER-WAITS, D-PROC-WAITS, D-FN-IMPURE
See also: waiting
