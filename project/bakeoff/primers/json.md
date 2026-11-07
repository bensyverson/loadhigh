# JSON (`.json`) — scenes, actors and event lists

A JSON program is one document in the shape of a GB Studio project: **scenes** contain **actors**, and behavior is **event lists** attached to triggers. Event lists run top to bottom; a `wait` pauses that list and resumes it on a later frame. Uses the shared runtime in [common.md](common.md). Expressions are strings in a C-like syntax (`"ball.x + 1"`), so only structure is JSON.

## Document

```json
{
  "game": "Name", "target": "dmg|gbc|both", "start": "Title",
  "assets": { "sprites": { "hero": "16x16 idle run1" }, "tiles": ["wall"], "sfx": ["blip"], "palettes": ["red"] },
  "vars": { "score": "u8 = 0", "has_key": "bool = false" },
  "maps": { "room1": { "legend": { "#": "wall", "@": "spawn hero" }, "rows": ["#####", "#@..#", "#####"] } },
  "actors": {
    "ball": { "size": "8x8", "hitbox": "6x6", "sprite": "ball", "fields": { "vel": "v2 = (1,1)" },
              "pool": 1, "on": { "update": [ ... ], "hit:paddle": [ ... ] } }
  },
  "scenes": {
    "Title": { "map": "room1", "spawn": [ { "actor": "ball", "pos": "(80,72)" } ],
               "on": { "init": [ ... ], "update": [ ... ], "press:start": [ ... ] } }
  }
}
```

Actor templates live at top level; scenes spawn them. Every actor has `pos`, `frame`, `flip`, `pal`, `visible`, and is drawn from them each frame. Inside an actor's lists, `self` is that actor; `other` is the partner in `hit:<actor>`.

**Triggers** (keys of `on`): `init`, `update` (every frame), `press:<button>`, `release:<button>`, `hit:<actor>`, `event:<name>`. An `init` list may run forever (with `wait`s) as the scene's script; `update` runs to completion each frame.

## Events

Each event is an object with one key naming the command:

| event | meaning |
|---|---|
| `{"set": "x", "to": "expr"}` / `{"add": "x", "by": "expr"}` | assign / increment |
| `{"if": "cond", "then": [...], "else": [...]}` | branch |
| `{"while": "cond", "do": [...]}` / `{"loop": [...]}` / `{"forEach": "s", "in": "shots", "do": [...]}` | loops |
| `{"wait": 60}` / `{"waitUntil": "cond"}` / `{"waitPress": "start"}` | pause this list |
| `{"spawn": "shot", "pos": "expr", "as": "s"}` / `{"kill": "self"}` | objects |
| `{"goto": "Play"}` | change scene |
| `{"emit": "scored", "args": ["1"]}` | fire `event:scored` lists |
| `{"call": "fade", "args": ["out", "16"], "as": "r"}` | any common.md function; multi-frame ones wait |
| `{"script": "name", "args": [...]}` | run a named list from top-level `"scripts": { "name": { "params": [...], "do": [...] } }` |

Input in expressions: `held.left`, `pressed.a`, `dpad`.

## Example

```json
"blinker": { "size": "8x8", "sprite": "dot",
  "on": { "init": [ { "loop": [ { "set": "self.visible", "to": "!self.visible" }, { "wait": 30 } ] } ] } }
```
