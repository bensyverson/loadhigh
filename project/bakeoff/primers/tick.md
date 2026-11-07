# Tick (`.tick`) — synchronous reactive scripts

> **Revision 2 (2026-11-07):** block syntax, frame order, `suspend`, `fn`, `let x = await`, `saved`. Round-1 files used revision 1.

A Tick program is typed state plus **scripts that each advance one step per frame**. Every frame, each live script runs until it reaches an `await`, then the screen is drawn. Time passes only at `await`. Uses the shared runtime in [common.md](common.md).

## Declarations

```
game Name target dmg|gbc|both
sprite hero 16x16 (idle, run1)    tiles wall floor    sfx blip    palette red
const SPEED = 1.5
var score: u8 = 0                 # global state; also `flag has_key` (bool, false)
map room1 legend { '#': wall, '.': floor, '@': spawn Hero } """
#####
#@..#
#####"""
actor Ball 8x8 hitbox 6x6         # fields, then a script body
  vel: v2 = (1, 1)
  <script>
pool shots: Shot[4]               # fixed capacity; spawn fails silently when full
scene Title                       # a scene is a script; entering one ends the previous scene's actors and scripts
  <script>
start Title
```

Every actor has `pos: v2`, `frame`, `flip`, `pal`, `visible`. If it declares `sprite NAME`, it is drawn automatically each frame from those fields.

## Scripts

Indented blocks. **Every block header ends with `:`**, and a one-statement body may follow on the same line (`if hp == 0: kill`). Statements: `x = e`, `x += e`, `if c: / elif c: / else:`, `while c:`, `loop:`, `for i in 0..n:`, `for s in shots:`, `return [e]`, `let x = e` (local). `fn name(args) -> T:` declares a pure function, which may not wait. Mark a variable `saved` (`var gold: u16 = 20 saved`) to include it in `save()`.

| waiting | meaning |
|---|---|
| `await 60` | wait 60 frames |
| `await Start` / `await released A` | wait for a press / release |
| `await until cond` | continue at once if `cond` is true, otherwise wait until it is true at the start of a frame |
| `await f(...)` / `let x = await f(...)` | call a multi-frame library call (`fade`, `dialog`) or a user `task`, wait for it, and take its result |
| `yield` | wait exactly one frame |

| concurrency | meaning |
|---|---|
| `every frame:` / `every 8:` | from now on, run the block each frame (starting this frame) / every 8 frames (first after 8) |
| `par:` + indented branches separated by `---` | run branches together; finishes when all finish |
| `race:` (same shape) | finishes when the first branch finishes; the others are killed |
| `when cond:` | while the enclosing script lives, run the block on each frame `cond` becomes true (edge) |
| `on A:` / `on hit Other as o:` | sugar for `when pressed.A` / `when overlaps(self, o)` for each `o` of that actor kind or pool |

| `suspend others:` | run the block while every other script and handler in the scene is frozen (dialogue, pause); frozen time doesn't count toward their waits |

`every`, `when` and `on` do not block: each starts a handler that lives as long as its actor or scene, and the script continues. An actor lives until killed (its script ending does not kill it); a scene lives until `goto`. Refer to the only live actor of a kind by its kind name (`Ball.pos`); to several, by a pool or a `spawn` result.

**Order within a frame.** Input is sampled. Then the scene's handlers and script run, then each actor's in spawn order; within one owner, its handlers (in declaration order) run before its script resumes. Writes are visible immediately to everything that runs later in the frame. A handler that is still waiting doesn't fire again until it finishes. A `spawn`ed actor first runs on the next frame. Every `await` other than an already-true `await until` waits at least one frame.

Actions: `spawn Shot(pos=p) [in shots]` returns the new actor, or `none` when the pool is full, `kill` / `kill o`, `goto Scene`, `emit Event(args)` with `on Event(args):`, plus everything in common.md. `task name(args)` declares a reusable script; `await name(...)` runs it.

Input: `held.left`, `pressed.a`, `released.a`, `dpad` (a v2 of −1/0/1).

## Example

```
actor Blinker 8x8 sprite dot
  loop:
    visible = not visible
    await 30
```
