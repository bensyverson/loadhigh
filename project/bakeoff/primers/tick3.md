# Tick, revision 3 (`.tick`)

A surface syntax for the [frame semantics](../../2026-11-07-frame-semantics.md). All meaning — order within a tick, waiting, numbers, drawing — is defined there; this page only spells it. Uses the runtime in [common.md](common.md), with the semantics doc's additions (`cut`, `menu`, `say`, `raster`, tables, templates, `has_save`, `rng`).

## Shape

Indentation blocks; **every block header ends in `:`**, and a one-statement body may share its line. Comments start with `#`.

```
game Name target dmg|gbc|both
sprite hero 16x16 (idle, run1)   tiles wall floor   sfx blip   palette red
const SPEED: fx = 1.5
var gold: u16 = 20 saved                 # `saved` joins the save record
table foes (hp, atk):                    # constant table; rows by name or index
  SLIME: 12 5
  BAT:    9 6
map room1 cell 16 legend { '#': wall, '@': spawn Hero } """
#{#*18}#
"""
actor Ball 8x8 hitbox 6x6 sprite ball:   # fields, handlers, then the main script
  vel: vel2 = (1, 1)
  <script>
pool shots: Shot[4]
scene Title:
  <script>
start Title
```

## Statements

`x = e`, `x += e`, `let x = e`, `a; b` (several statements on one line), `repeat n:`, `if c: / elif c: / else:`, `while c:`, `loop:`, `for i in 0..n:`, `for s in shots:`, `break`, `continue`, `return [e]`.

- `fn name(a: T) -> T:` — a pure function (no waits, no writes outside its locals).
- `task name(a: T) [-> T]:` — a procedure that may wait. Call it with `await name(...)`; the `await` marks a *possible* wait and costs nothing if the task doesn't reach a primitive wait.

## Waiting and concurrency

| syntax | semantics § |
|---|---|
| `wait 60`, `wait until c`, `wait press a`, `wait release a`, `yield` | §4 primitive waits |
| `let x = await dialog(...)`, `let i = await menu [...] ...`, `await fade out 16`, `await cut: ...` | §4, §7, §9 multi-frame calls |
| `race:` / `par:` with branches separated by `---` | §4 |
| `every 8:` / `every frame:` / `when c:` / `on press a:` / `on release a:` / `on hit Kind as o:` / `on Event(args):` | §2–3 handlers |
| `suspend others:` / `suspend group enemies:` | §5 |
| `finally:` after a block | §4 abort cleanup |

Actions: `spawn Shot(pos = p) in shots` (returns the actor or `none`), `kill [o]`, `goto Scene`, `emit Event(args)`, `say "{name} takes {n} damage."`, plus the runtime.

Refer to the only live actor of a kind by its kind name (`Ball.pos`); to several, by a pool or a stored reference. `self` is implicit inside an actor.

Ranges exclude the end (`0..n`); `0..=n` includes it. Templates: `"{n:06}"`.
