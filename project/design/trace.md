# S2 trace format and tick-boundary protocol (for S0)

What `interp.py` writes and `oracle.py` compares. It follows 06 ▸ Trace, and was checked end to end on the order-case ROMs (spike S2 finding, 2026-11-07).

> **Moved from `spikes/s2/trace.md` on 2026-11-20**, when S2's Python (`interp.py`, `oracle.py`, `plat_oracle.py`, `s1layout.py`) and its hand-written ROMs were retired (rulings ▸ Hundred-twenty-second round 7; git history keeps them). The format and protocol below are what `ldh-interp` writes, what `ldh-oracle` compares, and what `fixtures/traces/` holds.

## Tick numbering

- Tick *k* (k = 0, 1, …) is phases 1–6 run once, with the input sample for tick *k*.
- Record *k* + 1 is the state **after** tick *k* ends, so its `tick` field equals `ticks` after the increment. There is no record 0. The power-on state is not compared.
- On the ROM, the tick's **last compared write** increments `wTicks`, after phase 6. So "`wTicks` == k + 1" is the boundary after tick *k*, and every compared field is final there. (Corrected 2026-11-07: this said the increment came after `hFrameReady` is set. The S3 hardware layer's `Publish`, which S1's Pong uses, increments `wTicks` and then sets `hFrameReady`; the flag is not compared, so the boundary is unchanged.)
- **S1 states the same boundary the other way round:** "the state at `--until u16[wTicks] == N` is the end of tick N−1" is record N here. They are one convention, the design's (06 ▸ Trace: `run --until "u32[wTicks] == N"` then `read`s; 04 §1: `ticks` reads 0 during the first tick). The Pong comparison confirms it: `ticks` and every other field agree at every one of 3 × 3,600 boundaries (S2 finding, Pong section), where an off-by-one would show on every tick the ball moves.
- `ticks` is the layout's `ticks` type wide: u32 (two u16 tests, below) or u16 (S1's `wTicks`; the oracle refuses a trace of 65,536 ticks or more).

## Record (one JSON line per tick)

`{tick, scene, vars:{name: raw}, scene_fields:{name: raw}, actors:[{kind, slot, gen, fields:{name: raw}}], pools:{name: live count}, camera:{x, y}, rng:{stream: state}, at:{owner: {trail: statement}}, measured, budget}`

- Values are raw two's-complement integers of their 04 §6 type: px as 24-bit signed raw (1/256 px), fx as 16-bit raw, bool as 0/1, enums as their index. `pos` is flattened to `pos.x` and `pos.y`.
- `music` (2026-11-22, leaves 3AYbrv and u2Q8ay; 06 ▸ Trace format ▸ Music in the trace): `{song, state}`, the current song by name or null and `stopped`, `playing` or `paused`, present only in a program that declares a `song`, so no other trace changes; compared as the paths `music.song` (`none` for null) and `music.state`, which the layout places at the driver's own words (`wMusSong`, `wMusState`, enums).
- `measured` (`lag`, `tear_unallowed`, `lcd_off`; corrected 2026-11-09: `tear` was listed here, and 06 Revision 3 moved it to `display`) is null on the interpreter side and is ROM-only. `budget` is reported, not compared.
- The `actors` list is in spawn order and its order is not compared; records are matched by kind and slot. The order the interpreter *runs* owners in is 04 §3's phase-3 order (`interp.py --order decl`, the default): the scene, then kinds in declaration order, single and pooled alike, slots in index order. `--order singles-first` (04 §3's superseded first wording) and `--rng s1-lfsr` (S1's superseded `rand`) exist only to calibrate the oracle; a trace for S0 uses the defaults. (Added 2026-11-07, when `--order slot|spawn` were replaced.)
- **Compared:** every path that `flatten()` produces and the layout names. `at`, `measured` and `budget` are never compared. Every trace field the layout does not name is printed as "not compared", so a sparse layout cannot pass silently.

## Layout file (the ROM side's map)

`{"<path>": {"address": "<symbol>[+N]" | number, "type": "u8|i8|u16|i16|u32|i32|fx|px|bool|enum:A,B,…"}, "$ready": "<gbcli expr>"}`

Paths are `ticks`, `scene`, `vars.<n>`, `scene_fields.<n>`, `actors.<Kind>[<slot>].<field>` (with `.gen`; the kind's name, not the pool's, and the slot within its pool), `pools.<n>`, `camera.x|y` and `rng.<stream>` (the default stream is `rng.default`). Addresses resolve through the ROM's `.sym`; a number may be written `$C5A0`. `$ready` is a gbcli expression that holds once the ROM is initialized and before tick 0's phase 1. The default is `wTicks` reading 0; `pc == MainLoop` is the robust form.

Optional keys, for ROMs with actors (added for S1's Pong):

- `"$live": {"actors.K[i]": address}`: the slot's kind byte. The actor is live while it is nonzero with bit 7 clear (S1: bit 7 is "reserved this tick"). Liveness is compared every tick as `actors.K[i].live`, and the slot's fields are compared only while both sides have it live.
- `"$pools": {pool: ["actors.K[i]", …]}`: the pool count, derived from `$live`.
- `"$at": {owner: [trail address, …] | {scene: address, "*": address}}`: each trail's 4-byte record (resume hi, resume lo, timer; hi 0 is null). The resume address is printed as the nearest `.sym` code label beside a divergence, which is the ROM's `at`. It is never compared.
- `"$excluded": {path: reason}`: ROM paths that are deliberately not compared, printed on every run.

S2's retired `s1layout.py` turned S1's `layout.json` into this form; its docstring lists each change.

Added for the platformer (`layout/plat.json`, `plat_oracle.py`, 2026-11-07):

- `maps.<map>.r<row>c<col>`: one cell of a `ram` map's shadow, as its tile kind's index. It is not in 06's compared state; the interpreter traces the cells a program lists in `traced_cells` (the platformer's coins and door), under a record key `maps`, and a script may poke one.
- `"$scoped": {path or prefix ending in ".": scene}`: compared only while both sides are in that scene, for a scene's fields and its map's cells, which do not exist in another scene. `plat_oracle.py` reads it; `compare.py` and `oracle.py` do not.
- S0's `$at`, `$display` and `$measured` keys (S0's retired `layout.json`) are used as S0 used them.

## Boundary protocol (one `gbcli batch`, one request per tick)

1. `run {until: $ready}` on a fresh session.
2. For each k = 0…N−1: `run {keys: [changes for tick k at "@0"], until: "u16[wTicks] == lo && u16[wTicks+2] == hi" for k + 1, frames: 120, read: [every layout byte]}`.
   - Keys are sent as changes, `BTN@0` to press and `-BTN@0` to release, relative to tick *k*−1's held set. They are applied at the stop, before the main loop's next phase-1 read of rP1, so tick *k* sees them.
   - A script's pokes for tick *k* (`programs.POKES`) go in the same request as `writes: [{kind: "poke", …}]`, little-endian at the layout's width; the interpreter applies them before tick *k*'s phase 1. Both sides therefore see them at the same boundary.
   - `frames: 120` bounds a hung run (it was 10 until 2026-11-24, leaf `ld7Mtd`: a healthy boundary, a cut's wait with the new scene's first tick behind it, needed 13 to 15 on the rogue game; the first wording called it a bound on a "lag run"). A tick that needs more frames is a failure the batch reports as `HarnessError::TickTooLong`: `tick N took more than 120 frames on the ROM`.
3. Decode the bytes little-endian per type, then compare record *k* + 1 field by field. Report the first divergence as tick, path, both values and the interpreter's `at`, and give the total count.

gbcli's expression grammar has `[ ]` and `u16[ ]` but **no `u32[ ]`** (`gbcli help expressions`, 0.1.0), so the 32-bit counter is tested as two u16 halves.
