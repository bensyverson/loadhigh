# LoadHigh: the type system

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The checker's job is to make every program allocatable and every arithmetic result bit-defined. Every rule here is checked statically; the interpreter adds debug-time checks (overflow, bounds) that the ROM doesn't carry.

## Numbers

| type | bits | meaning | typical use |
|---|---|---|---|
| `u8 i8 u16 i16 u32 i32` | 8/16/32 | integers, two's complement, wrapping | counters, hp, scores (`u32`), table rows |
| `bool` | 8 (1 used) | | flags |
| `fx` | 16 | signed 8.8 fixed point, ±127.996 by 1/256 | velocities, accelerations, `sin` |
| `px` | 24 | signed 16.8 fixed point | positions in pixels, world or screen |
| `v2` | 48 | `(x: px, y: px)` | positions |
| `vel2` | 32 | `(x: fx, y: fx)` | velocities |

- `px` replaces the semantics doc's `pos` as a **type name** because `pos` is also the field every actor has; `pos: pos` cost the scroller agent a namespace complaint (scroller/S:26). Nothing else changes.
- **Literals:** an integer literal takes the type the context needs (`u8` by default); a literal with a point is `fx` unless the context asks for `px`. A literal that is out of range for its context is an error (D-LITERAL-RANGE: `200` into `i8`). An inexact fixed-point literal **warns** (W-INEXACT-LITERAL) and uses round-to-nearest, ties away from zero; the warning prints the exact value used and the two neighbors, and `ldh fix` rewrites the literal to its exact decimal (raster/S:21: 0.05 → 13/256 = 0.05078125 changed Q5 by 14 frames between rounding and truncation).
- **Mixed arithmetic:** the semantics doc's rules (§6) hold. Result type is the *wider* operand's class: int∘fx → fx, fx∘px → px, u8∘u16 → u16, signed∘unsigned of the same width → signed of the next width up to 32 (so `atk * 2 - def` with `u8`s is `i16`, which fixes rpg/S:251 at the type level; the agent had to notice by hand). Intermediate products are computed wide (16×16→32 for fx, 24×16→40 for px·fx) then truncated toward zero to the result type.
- **Narrowing is explicit:** `x as u8`. Assigning a wider value without `as` is D-NARROWING. `as` truncates (bit-exact definition in [04-semantics.md](04-semantics.md) §6) and the interpreter warns at run time when the value didn't fit, unless the cast is written `as! u8`, which says "I know it wraps". This is the shmup's `Q(56)*age/120` overflow (shmup/S:86) and the top-down `FX(144)` overflow (topdown/S:98), caught statically.
- **Division and shifts:** `/` truncates toward zero on every type; `>>` on a signed value is arithmetic and is *not* a division (W-SHIFT-SIGNED-DIVIDE when a signed `>>` feeds arithmetic; raster/S:14: `>>8` on −40 fails Q2).
- **Overflow policy:** wrapping, with the interpreter warning in debug runs; see 04-semantics ▸ Rulings for the alternative. `+=` on a `u8` field in a handler that fires repeatedly is a lint target (L-COUNTER-WRAP; shmup/T:138: `hp -= 1` past zero).

## Composite types

- **Tuples** `(a, b)` exist only as `v2`, `vel2` and destructuring patterns; there are no general tuples (nothing in the corpus needed one).
- **Records** `record Stats { hp: u8, atk: u8 }`: value types, copied on assignment. Fields may have defaults. Record literals name every field without a default.
- **Enums** `enum Dir { up, down, left, right }`: `u8` tags. `Dir` is special-cased: it converts to a unit `v2` in arithmetic (`pos + d * 16`), as every top-down and grid game did (topdown/T:112, sokoban). User enums do not.
- **Unions** `union Action { Fight(target: Foe), Fire, Heal(target: Member), Run }`: a tag plus the largest payload. Payload fields are named. `match` must be exhaustive (D-MATCH-NOT-EXHAUSTIVE lists the missing variants; `ldh fix` adds the arms). `x is Fire` is a boolean test; `x as Fight` is a checked narrowing (interpreter-checked, ROM-unchecked).
- **Arrays** `T[N]`: fixed size, `len` is a constant, indexing is checked in the interpreter and unchecked on hardware unless the index is a non-constant `u16` into an array ≤ 256 long, where the compiler masks nothing and warns W-INDEX-UNCHECKED. A `for x in arr` loop is always in bounds.
- **Tables** `table foes: Stats (hp, atk, def) { SLIME: 12 5 2 … }`: a ROM array of records with named rows. `foes.SLIME.hp`, `foes[i].atk`, `for r in foes`, `foes.len`. Row names are an implicit enum `foes.Row`. Every bake-off agent invented this (rpg/T:12-24).
- **`ring<T, N>`**: a fixed-capacity stack with `push`, `pop -> T?`, `size`, `clear`, `top -> T?`. The Sokoban undo stack.
- **Optional references** `Kind?`: a reference to a live actor or `none`. Only *references* are optional, never values; `u8?` is an error (D-OPTIONAL-VALUE: "use a union or a sentinel"). A `Kind?` must be narrowed by `let s = … else { }`, `if let s = … { }`, `match`, or `if s != none { … s … }` (flow typing, TS-style, within one block and not across a wait). Reading a field through an un-narrowed `Kind?` is D-OPTIONAL-UNCHECKED.
- **Actor references** `Kind` (non-optional) are *stable within a tick* and *checked across ticks*: a stored reference to a killed actor reads as `none` on the next tick (the slot carries a generation counter, 06-compilation). So `riding: Lift? = none` (scroller/T:186) is sound and `Walker` references in a pool loop can't dangle.
- **Text** (`text`): the type of a literal or template; immutable, ROM-resident, passable and storable (as a ROM pointer plus the hole values' *sources*, not their values; see templates). There is no `str` (rpg/T:125 wanted one; the design refuses it).
- **Asset handles** `sprite`, `tiles`, `palette`, `sfx`, `song`, `map`, `picture`, `font`: compile-time names; see [09-assets.md](09-assets.md). A frame name is scoped to its sprite (`hero.run1`) and checked; inside an actor whose sprite is `hero`, bare `run1` resolves to it. Field names and frame names live in different namespaces (scroller/S:26, platformer/T:144 vs 164 collisions).

## Templates

`"{name} takes {d} damage."` is a `text` whose holes are typed expressions evaluated **when shown** (`say`, `text … at`, `menu` items). A template stored in a variable or passed to a task keeps *references* to its holes' sources (a field path or a table cell), never a copied value; the compiler therefore allows holes that are variables, fields, table cells and constants, and rejects holes with calls or arithmetic in a template that is stored (D-TEMPLATE-HOLE-NOT-ADDRESSABLE; the remedy is to compute into a local first). A template shown immediately may hold any expression.

Formats: `{n}` minimal digits, `{n:3}` right-aligned width 3, `{n:03}` zero-padded, `{n:+}` signed, `{x:fx}` one decimal of a fixed-point value, `{e}` the name of an enum value or table row, `{s.name}` a `text` field. The compiler computes each template's maximum expansion from the hole types (a `u8` is 3 digits; a `text` field's maximum is the longest literal that can reach it, which is finite because text is ROM) and warns W-TEXT-OVERFLOWS when it exceeds the box (04-semantics §8).

## Callables

| kind | may write non-locals | may wait | callable from | how called |
|---|---|---|---|---|
| `fn` | no (and no `rand`, no `spawn`, no `play`) | no | anywhere, including `when`, `wait until`, raster bands, table defaults, tests | `f(x)` in an expression |
| `proc` | yes | no | scripts, handlers, other procs and tasks, `finally` | `p(x)` as a statement |
| `task` | yes | yes | scripts, handlers, tasks | `await t(x)`, `let v = await t(x)` |

- The checker computes `writes` and `waits` for every callable from its body and the callables it calls (the call graph is acyclic: recursion is D-RECURSION). A `fn` that writes or calls a proc: D-FN-IMPURE (remedy: make it a proc). A `proc` that reaches a wait: D-PROC-WAITS. A `task` with no reachable wait: D-TASK-NEVER-WAITS, fix: `proc`. A task called without `await`: D-TASK-WITHOUT-AWAIT (sokoban/T:61 called tasks bare). A proc or fn called with `await`: D-AWAIT-NOT-TASK.
- Procs are what the RPG's 17-frame bug (rpg/S:42), the shmup's three `await fire` (shmup/T:198) and the scroller's `control()` (round3/respawn.tick:9) needed.
- `rand` is a proc-level effect (it advances a stream), so a `fn` can't call it; `when` conditions therefore can't consume randomness, which keeps `when` evaluation order irrelevant to the RNG.
- Parameters are passed by value for values and by reference for actors, pools, arrays and rings (which are never copied). A `proc` may take `self`.

## Scopes and names

- One namespace per module for items; `use m` brings `m.X`; `use m { X }` brings `X`. A name imported twice is D-AMBIGUOUS-NAME listing both paths (cli-design ▸ "ambiguity is an error listing every candidate").
- Inside an actor: fields, then the enclosing module. A local shadowing a field is D-SHADOWS-FIELD (calibration ▸ Tick name clash). Loop variables are block-scoped (shmup/S:87, a global `i` clobbered).
- Scene fields are per scene and reset when the scene starts (the reset-sprawl fix: platformer/S:66, blocks/T:479-489 reset 12 globals by hand). `var` is program-wide and persists across scenes; `saved` vars additionally join the SRAM record. The lint L-VAR-RESET-IN-SCENE flags a `var` that is only read inside one scene and assigned at its start: "make it a scene field".
- Actor fields reset to their defaults on every spawn; spawn arguments override.

## Inference

- `let` infers from the initializer; literal-only initializers default to `u8` / `fx`, with the first use that needs a wider type promoting the inference *at the declaration* (bidirectional within one function, no global inference). `let x = 0; x = 300` makes `x: u16`; `let x = 0; x -= 1` makes `x: i8` with W-INFERRED-SIGNED so the author sees it.
- Field and parameter types are always written. Return types are written; `-> T` is required when any `return e` exists.
- Generic built-ins (`T[N]`, `ring<T,N>`, `Kind?`) infer `T` from use; no user generics (01-language ▸ absent).

## What the types enforce about the machine

| hardware fact | type rule |
|---|---|
| WRAM is 8 KB (DMG) and must be statically laid out | no heap types; pool capacities are constants; array sizes are constants |
| The CPU has no multiply or divide | `*` and `/` by non-constants are allowed but their cost is reported per statement by `ldh budget`; `/` by a constant power of two compiles to shifts, by other constants to a routine, and L-DIVIDE-IN-LOOP flags non-constant division in an `every frame` |
| ROM is banked, 16 KB at a time | `table`, `map`, `picture`, `text` are ROM-only types; a ROM value can't be assigned into RAM (D-ROM-INTO-RAM, remedy: copy the field you need) |
| OAM holds 40 objects | the sum of `pool` capacities × sprite object counts is checked against 40 at compile time (W-OAM-OVERSUBSCRIBED, with the flicker kernel as the remedy) |
| Serial is one byte per exchange | `link` takes and returns `u8` |
| The screen is 20×18 tiles | `text … at (col, row)` with constant arguments is range-checked |
