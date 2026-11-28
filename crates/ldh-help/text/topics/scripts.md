# fn, proc and task: what may write and what may wait

Code runs in scripts: a scene's or an actor's body after its fields and
handlers, each handler's body, and the three kinds of callable below. All
three are declared at the top level. A call costs no tick; only a wait does.

  fn bonus(n: u16) -> u16 { ... }   pure: reads and returns, writes nothing
  proc add(n: u16) { ... }          writes top-level vars, never waits; sees no scene fields
  task flash() { ... }              may wait; call it as await flash()

Calling them:
  f(x)                     a fn, anywhere an expression goes
  p(x)                     a proc, as its own statement
  let v = p(x)             or as the whole right side of a let or =
  await t(x)               a task; let v = await t(x) keeps its result
  rand(a, b)               is called like a proc: let r = rand(1, 6)

Arguments come positional first, then labeled: move(4, pace: 2). A value
argument is read-only in the callee. To let a proc write your place, mark
the parameter inout and the argument &: proc step(inout v: vel2), called
step(&vel). An actor or a pool is passed as itself and may be written.

Loops: in a fn or proc, write while c max N { } (the interpreter stops at
N + 1 rounds) and no loop. A loop with no natural condition is while true
max N { }: while max N, with no condition, is a syntax error. In a script or task, every loop must wait on
every path, or carry max N. repeat n and for over an array, range or pool
are bounded already. break leaves the nearest loop and continue starts
its next round. There is no recursion.

Traps: a task that never waits is refused; make it a proc. A proc call
inside a bigger expression (score = add(1) + 2) is refused: ldh fix hoists
it into a let. A task copies its value arguments when called, so they do
not change across its waits; actors and pools are never copied. A comment
starts with // and runs to the line's end; # is a comment only in .pixels.

A proc that spawns is built into every place that calls it: a three-spawn
loop costs about 215 bytes a call, a call of any other proc about 18. Five
calls in one scene are five copies, so with a bank over (D-ROM-OVERFLOW)
queue what to spawn in a ring and spawn from one place.

Names: a var, local, field, parameter or proc cannot be a reserved word
(D-RESERVED-NAME): actor as asm await back break const continue cut else
emit enum event every false fn for game goto guard hud if in inout is kill
let loop map match menu messages music none on palette par play pool proc
protocol race raster record repeat return rng saved say scene sfx song
spawn sprite start suspend table task test text tiles true union until use
var wait when while with yield. Nor a built-in name (D-SHADOWS-BUILTIN):
camera held pressed released it line ticks loading, and in an actor self
pos frame flip pal visible; the ones that bite: none, start, pool, cut,
song, on, back, line, ticks. A local or parameter called one is refused.
const is not a declaration (D-CONST-SPELLING): a constant is a top-level
let NAME: T = value, written outside any scene, in a table's case
let SIN: i16[64] = [for i in 0..64: …] (ldh help types).

```ldh
game Scripts { target: dmg, edition: 1 }

var score: u16 = 0
fn bonus(n: u16) -> u16 { return n + 5 }
proc add(n: u16) { score += n }

task flash(t: text) {
  text t at (8, 8)
  wait 20
  text "   " at (8, 8)
}

scene Play {
  loop {
    wait press a
    add(bonus(5))                            // a comment runs to the end of its line
    let roll = rand(1, 6)
    if roll == 6 { await flash("WOW") } else { await flash("HIT") }
    text "{score:5}" at (1, 0)
  }
}

start Play
```

Codes: D-RESERVED-NAME, D-SHADOWS-BUILTIN, D-ROM-OVERFLOW, D-TASK-NEVER-WAITS, D-TASK-WITHOUT-AWAIT, D-AWAIT-NOT-TASK, D-PROC-WAITS, D-FN-IMPURE, D-PROC-IN-EXPRESSION, D-LOOP-UNBOUNDED, D-LOOP-WITHOUT-WAIT, D-RECURSION, D-INOUT-IN-TASK, D-PARAM-READONLY, D-EXCLUSIVITY, D-CALLABLE-NOT-TOP-LEVEL
See also: waiting, types, traps
