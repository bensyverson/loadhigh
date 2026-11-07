# Elm-TS (`.ts`) — model, update, view in TypeScript

> **Revision 2 (2026-11-07):** pools gain `kill`, `count`, `clear`; maps, spawns, hitboxes, handles and saved fields are defined. Round-1 files used revision 1.

An Elm-TS program is a TypeScript module in the Elm architecture: a **model** type, an **`init`**, a pure-ish **`update(m, io)`** that runs once per frame and mutates the model, and a **`view(m)`** that describes the screen from the model. There is no waiting: anything that unfolds over time lives in the model (counters, mode tags, phase enums). Uses the shared runtime in [common.md](common.md), imported from `gbhl`.

It is a **subset** of TypeScript, so it can compile to a Game Boy: no closures that escape, no dynamic allocation after `init` (arrays have fixed capacity), no strings except literals, and numbers are typed by alias.

```ts
import { game, u8, i8, fx, v2, Pool, Map, assets, rand, overlaps, play, Io, View } from "gbhl";

const A = assets({ sprites: { ball: "8x8", hero: "16x16 idle run1" }, tiles: ["wall"], sfx: ["blip"] });

type Ball = { pos: v2; vel: v2 };
type Model = {
  scene: "title" | "play";       // string-literal unions are enums
  score: u8;
  balls: Pool<Ball, 4>;          // fixed capacity; .spawn(v) returns false when full; .live iterates
  t: u8;
};

export default game<Model>({
  target: "dmg",                 // or "gbc" | "both"
  maps: { room1: Map({ "#": "wall", "@": "spawn hero" }, `
#####
#@..#
#####`) },
  init: () => ({ scene: "title", score: 0, balls: Pool(4), t: 0 }),
  update(m, io) {                // io.held.left, io.pressed.a, io.released.a, io.dpad
    if (m.scene === "title" && io.pressed.start) m.scene = "play";
  },
  view(m, v) {                   // v.sprite(...), v.text(...), v.center(...), v.window(...), v.scroll(...)
    for (const b of m.balls.live) v.sprite("ball", 0, b.pos.x, b.pos.y);
  },
});
```

- Literal numbers with a decimal point are `fx`; others take the declared alias. `v2` is `{ x: pos; y: pos }` and `vel2` is `{ x: fx; y: fx }` (see common.md).
- `update` may call any common.md function. Multi-frame ones (`fade`, `dialog`) return a handle; keep it in the model and call `step(h)` each frame.
- Helper functions and types may be declared freely; they're inlined or compiled as subroutines.
- `view` runs after `update` and must not change the model. `v.map(m, camera?)` shows a map; `v.hud(...)`, `v.window(...)` as in common.md.
- `Pool<T, N>` has `.spawn(v)` (false when full), `.kill(item)`, `.count`, `.clear()`, `.live`.
- A map's spawn characters are listed in `map.spawns` (`{ kind, cell, pos }`); `init` or a level-load function copies them into the model. Tile reads and writes (`tile`, `settile`) act on the map value itself.
- Objects passed to `overlaps` and `move` are `{ pos: v2; size: [w, h]; hitbox?: [w, h, dx?, dy?]; vel?: vel2 }`.
- `Handle<T>` is the type of a multi-frame call in progress; `step(h)` returns `"running"` or the `T` result.
- Fields of the model listed in `game({ saved: ["gold", ...] })` are what `save()` writes.
