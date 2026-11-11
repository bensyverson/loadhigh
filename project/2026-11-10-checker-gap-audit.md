# Which checker gaps still exist (2026-11-10)

Leaves `Y4AjbJ` and `J2NjhM` were written on 2026-11-09 and listed checks `ldh check` did not make. About forty commits later an auditor (an Opus agent, building nothing) probed every item on main at `3dcf1e2`: the smallest program that should draw each diagnostic, run through `target/debug/ldh check`, with a control that checks clean. Of about 50 items, 13 are built, 7 partly, the rest missing. The two leaves are replaced by the six units below (leaves `Y4AjbJ`'s children). The probe programs were scratch files and are not kept; each row quotes its probe.

**None of the seven codes `Y4AjbJ` names is emitted** (D-OPTIONAL-UNCHECKED, D-SCENE-NOT-CURRENT, D-UNKNOWN-FRAME, D-TEMPLATE-HOLE-NOT-ADDRESSABLE, D-AMBIGUOUS-NAME, D-TARGETS-SHAPE, D-TILE-AT-TILESETS), though each has a row in 08 and a catalog entry. D-RASTER-TARGET is not emitted either.

## Built

- Qualified std members and calls (`let n: u8 = st.grounded`, `platformer.solid_at(level, true, 2)`).
- Table rows and cells (`foes.SLIME`, `foes[1].hp`).
- Argument-to-parameter types (`twice(true)`).
- A three-segment pattern (`lead.Hat.nosuch =>`), an enum's name as a value, `Mood.nosuch`, `Stats(nosuch: 12)`, a bare unknown frame or palette (D-UNKNOWN-NAME), `{nosuch:5}`, `expect nosuch == 15`, `sram: nosuch`.
- `press nosuch`, `wait press nosuch`, `cut fade nosuch`: refused by the parser.

## Missing or partial

| Item | Probe that checks clean today |
|---|---|
| D-OPTIONAL-UNCHECKED | `let b = spawn Ball(pos: (8, 8))` then `b.vx = 2`; `var t: Ball? = none` then `t.vx = 2` |
| D-SCENE-NOT-CURRENT | actor Coin writes `Level.won` and is also spawned in scene Bonus |
| D-UNKNOWN-FRAME | `frame = hero.jmup`; bare `frame = jmup` is D-UNKNOWN-NAME with no nearest name |
| D-TEMPLATE-HOLE-NOT-ADDRESSABLE | `let msg = "Hit for {atk * 2}!"` then `await say msg` |
| D-AMBIGUOUS-NAME | `use std.platformer { step }` and `use std.sequencer { step }`, then `step()` |
| D-TARGETS-SHAPE | `await menu targets party` over a record with no `hp` |
| D-TILE-AT-TILESETS | `proc probe(m: map)` calling `tile_at(m, …)`, called with maps of two tilesets |
| A local from a bare literal | `var x = 0; x = 1; let b: bool = x`; a range binder `for i in 0..4 { g = i }` with `g: bool` |
| Names from `use std.m { x }` (new) | `step()` is unchecked where `platformer.step()` is D-ARG-COUNT; `use std.platformer { nosuch }` is clean |
| Tuples (partial) | `let n: u8 = (1, 2)`; `let p = (1, 2)` then `let b: bool = p.x`. An annotated `v2` is typed |
| `.Index` | `let i: foes.Index = true` |
| A return's value | `fn f() -> u8 { return true }` |
| An unknown field on a typed base | `r.nosuch = 1`, `n.nosuch = 1`, `Level.nosuch`, `self.nosuch`, a pool binder's `k.nosuch` |
| `props_at`, `tile_at`, `settile`, `center` | `let q: bool = tile_at(level, 1, 2)`; `settile(level, true, false, 7)`; `center()` |
| A mismatch `as` cannot fix (partial) | `m = s` with two enums is D-TYPE-MISMATCH, with the remedy "convert it (as)" |
| Built-in values | `g = camera.x` with `g: bool`; `g = held.left` with `g: u8`; `held.nosuch` |
| A menu's result | `let c = await menu ["A", "B"]` then `let n: u8 = c`; `c == .Back` |
| A frame's type | inside an actor, `let n: u8 = stand`; `frame = foe.idle` in a hero actor |
| Asset and kind names | `anim nosuch`, `[walk1, nosuch] every 8`, `animtiles waves (water, nosuch)`, a palette color `nosuch`, `play nosuch`, `music nosuch`, `on hit NoSuch as c`, `test … in NoSuch` |
| Raster | `raster … scroll.z` (D-RASTER-TARGET); a band's value is unchecked (`lines 0..64: true`) |
| Facts for the effects pass (partial) | a place's base gets no type; `self` and `camera` as place bases get no resolution; a tuple binder `for (i, x)` is Unknown, which withholds the hoist's fix |

## The six units, in build order

1. **Members, returns and place facts** (small; `members.rs`, `write.rs`, `check.rs`'s return arm): unknown fields on known bases, a return's value, the remedy where `as` cannot convert, place-base types and resolutions.
2. **Imports** (small; `symbols.rs`, `std_modules.rs`): `use std.m { x }` binds the typed member, an unknown member is refused, D-AMBIGUOUS-NAME.
3. **Built-in signatures and values** (medium to large; `builtins.rs`, `expr.rs`, `args.rs`, `ty.rs`): `props_at`, `tile_at`, `settile`, `center`, `say` and `menu`; `camera`, `held`, `pressed`, `released`; a menu's result as Choice; `.Index`; D-TARGETS-SHAPE. Corpus risk high.
4. **Frames and asset names** (medium; needs 3): a frame and an animation type for each sprite, D-UNKNOWN-FRAME, the asset and kind names above, D-RASTER-TARGET, band values.
5. **Literals, tuples and binders** (medium to large; needs 3): tuples against `v2` and `vel2`, promotion of a bare-literal local, `rand`, range and tuple binders. Corpus risk high: every `var n = 0`.
6. **Flow and scene analysis** (large, three pieces): D-OPTIONAL-UNCHECKED, D-SCENE-NOT-CURRENT (a map legend's spawns count), D-TEMPLATE-HOLE-NOT-ADDRESSABLE, D-TILE-AT-TILESETS.

## Stale claims this corrects

- `Y4AjbJ`'s note that D-TASK-NEVER-WAITS goes quiet where facts are incomplete no longer reproduces; the hoist's withheld fix does.
- "`Stats(nosuch: 12)` is not closed" is stale: it is D-UNKNOWN-NAME.
- `J2NjhM`'s probe file has 21 rows, not 15, and eight no longer match their help example.
- 05 states `props_at`'s and `tile_at`'s signatures, not `settile`'s.

## Questions

Open questions 147 to 153 in [design/11-open-questions.md](design/11-open-questions.md).
