# Gen-TS (`.ts`) — TypeScript with waiting

A surface syntax for the [frame semantics](../../2026-11-07-frame-semantics.md), using TypeScript **generators** for scripts that wait. All meaning (order within a tick, waiting, numbers, drawing) is defined in the semantics doc; this page only spells it. It uses the runtime in [common.md](common.md), plus the semantics doc's additions, imported from `gbhl`.

**The rule that carries the design:** a `function*` may wait, and a plain `function` may not. Every place where time can pass is visibly a `yield*`. TypeScript's own type checker enforces the line between procedures and tasks, so no new syntax is needed.

## Shape

```ts
import { game, scene, actor, pool, table, map, assets, saved,
         wait, waitUntil, waitPress, waitRelease, tick, race, par,
         every, when, onPress, onHit, on, emit, suspendOthers, suspendGroup,
         spawn, kill, goto, say, menu, dialog, fade, cut, held, pressed,
         u8, u16, i16, fx, pos, v2, vel2, rand } from "gbhl";

const A = assets({ sprites: { hero: "16x16 idle run1" }, tiles: ["wall", "floor"], sfx: ["blip"] });
const SPEED: fx = 1.5;
const gold = saved<u16>(20);                       // part of the save record
const foes = table(["hp", "atk"], {                // constant table in ROM
  SLIME: [12, 5],
  BAT:   [ 9, 6],
});
const room1 = map({ cell: 16, legend: { "#": "wall", "@": "spawn Hero" } }, `
#{#*18}#`);

const Ball = actor({ size: [8, 8], hitbox: [6, 6], sprite: "ball" }, { vel: vel2(1, 1) },
  function* (self) {                               // the main script
    yield* wait(60);
    every(1, () => { self.pos.x += self.vel.x; });  // a handler; plain function = no waits
  });

const shots = pool(Shot, 4);

const Title = scene(function* () {
  yield* waitPress("start");
  goto(Play);
});

export default game({ target: "dmg", start: Title });
```

## Waiting and concurrency

| syntax | semantics section |
|---|---|
| `yield* wait(60)`, `yield* waitUntil(() => c)`, `yield* waitPress("a")`, `yield* waitRelease("a")`, `yield* tick()` | §4: primitive waits |
| `const i = yield* menu([...], {...})`, `yield* dialog(...)`, `yield* fade("out", 16)`, `yield* cut(function* () {...})` | §4, §7, §9: multi-frame calls |
| `yield* race(function* () {...}, function* () {...})`, `yield* par(...)` | §4 |
| `every(n, fn)`, `when(() => c, fn)`, `onPress("a", fn)`, `onHit(Kind, (o) => ...)`, `on(Event, fn)` | §2–3: handlers. `fn` may be a plain function or a `function*`. |
| `yield* suspendOthers(function* () {...})`, `yield* suspendGroup(group, function* () {...})` | §5 |
| `try { ... } finally { ... }` | §4: cleanup on abort |

A task is a `function*`. Call it with `yield* task(args)`; it costs nothing unless it reaches a primitive wait. A procedure is a plain `function`.

## Numbers and strings

The number types are type aliases (`u8`, `i16`, `u32`, `fx`, `pos`). **The compiler gives arithmetic the semantics doc's meaning by type, not JavaScript's:**
- `/` on integer types truncates toward zero;
- fixed-point products truncate toward zero;
- overflow wraps;
- inexact literals warn.

So the interpreter runs a transformed program, not raw JavaScript. `number` without an alias is an error.

Strings are literals, table fields, or template literals used directly as a `say` / `text` / `dialog` argument (`` say(`${name} takes ${n} damage.`) ``). Zero-padding: `` `${pad(n, 6)}` ``. Storing a template in a variable keeps its holes unevaluated until it is shown. Ranges come from `for (let i = 0; i < n; i++)` or `for (const s of shots)`.
