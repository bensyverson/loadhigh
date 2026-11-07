# Rules (`.rules`) — a flat list of event→condition→action rules

> **Revision 2 (2026-11-07):** `const`, ternaries, `start`, `saved`, event timing. Round-1 files used revision 1.

A Rules program is state plus **one flat list of rules**. Every frame, every rule is tried top to bottom; each one whose trigger and conditions hold fires its effects, once per matching binding. There is no sequencing and no waiting: anything that unfolds over time is state (counters, timers, mode variables) that rules read and write. Grid rules borrow PuzzleScript's rewrite patterns. Uses the shared runtime in [common.md](common.md).

## Declarations

```
game Name target dmg|gbc|both
sprite hero 16x16 (idle, run1)   tiles wall floor   sfx blip   palette red
var score: u8 = 0                # global state
timer serve                      # u16 that counts down by 1 each frame while > 0; `serve done` is true on the frame it reaches 0
kind Ball 8x8 hitbox 6x6 sprite ball { vel: v2 = (1, 1) }    # object kind: fields in braces
pool Shot[4]                     # cap on live objects of a kind
map room1 legend { '#': wall, '@': Hero } """ ... """
scenes Title Play Result         # `scene` is a built-in var; changing it clears objects and fires `enter` next frame
start Title
const SPEED = 1.5                # constants; `saved` after a var's initializer includes it in save()
```

Every object has `pos`, `frame`, `flip`, `pal`, `visible`, and is drawn from them each frame.

## Rules

```
rules
<Scene|*>: <trigger> [, <condition>]* => <effect> [, <effect>]*
```

- **Triggers**: `frame` (every frame), `enter` (scene just entered), `pressed.A`, `released.A`, `hit K1 a, K2 b` (each overlapping pair), `timer done`, an event name `Scored(who)`.
- **Bindings** in conditions: `Ball b` binds `b` to each live Ball in turn; rules fire once per binding.
- **Conditions**: boolean expressions; `held.up`, `dpad`, fields, vars.
- **Effects**: `x = e`, `x += e`, `spawn Shot(pos=…)`, `kill b`, `scene = Play`, `serve = 60` (start a timer), `emit Scored(1)`, any common.md call. Expressions may use `c ? a : b`. An emitted event fires its rules after the current pass finishes, in a second pass that sees every write so far. A `timer done` is true for exactly the pass in which the timer reached 0.

Grid rules (cell maps only) rewrite a line of cells along a direction:

```
Play: pressed.dir, [Hero | Crate | _] -> [_ | Hero | Crate], moves += 1
```

`dir` binds to each pressed direction and orients the pattern; `_` matches an empty walkable cell; `|` separates adjacent cells; `Crate on target` matches a stacked cell. A rule's other effects fire only if its rewrite matched. `[a] -> [b]` with one cell is a plain replacement.

## Example

```
kind Blinker 8x8 sprite dot { t: u8 = 0 }
rules
*: frame, Blinker b => b.t += 1
*: frame, Blinker b, b.t == 30 => b.visible = not b.visible, b.t = 0
```
