# LoadHigh: the type system

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The checker's job is to make every program allocatable and every arithmetic result bit-defined. Every rule here is checked statically; the interpreter adds debug-time checks (overflow, bounds, checked narrowing) that the ROM doesn't carry.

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
- **Result types, rounding and overflow are defined once, in [04-semantics.md](04-semantics.md) ▸ 6. Numbers**, and not restated here. The three rules an author meets first: `-` on two unsigned operands yields the signed type one width up (`u8 - u8` is `i16`), `*` on two integers yields the next width up (`u8 * u8` is `u16`), and fixed-point products and `as` to an integer both *floor*. So `hp = max(0, hp - d)` needs `as u8` (D-NARROWING names it), and the shmup's `56 * age` with a `u8` age is a `u16` that cannot wrap (shmup/S:86).
  > **Revision 1:** the draft stated the fx product as "truncated toward zero" here and as an arithmetic shift in part 4, and claimed `atk * 2 - def` was `i16` under a rule that made it `u8` (review F3). Both are now one rule in part 4.
- **Narrowing is explicit:** `x as u8`. Assigning a wider value without `as` is D-NARROWING. `as` is checked in the interpreter (it stops when the value didn't fit) unless written `as! u8`, which says "I know it wraps" and is never checked. Compound assignment `x op= e` computes in the type of `x` (wrapping, per ruling 3), so `hp -= d` compiles and L-COUNTER-WRAP points at it when unguarded; `+|=` and `-|=` saturate.
- **Division and shifts:** `/` truncates toward zero on every type; `>>` on a signed value is arithmetic and is *not* a division (W-SHIFT-SIGNED-DIVIDE when a signed `>>` feeds arithmetic; raster/S:14: `>>8` on −40 fails Q2).
- **Overflow policy:** wrapping, with the interpreter warning in debug runs (ruled; 04 ▸ Rulings). `+=` on a `u8` field in a handler that fires repeatedly is a lint target (L-COUNTER-WRAP; shmup/T:138: `hp -= 1` past zero).

## Composite types

- **Tuples** `(a, b)` exist only as `v2`, `vel2` and destructuring patterns; there are no general tuples (nothing in the corpus needed one).
- **Records** `record Stats { hp: u8, atk: u8 }`: value types, copied on assignment, built as `Stats(hp: 1, atk: 2)` with defaults for omitted fields. **A ROM record (a table row) copies into RAM like any other record**: `foe.stats = foe_kinds[kind]` is a copy. Only *writing* ROM is an error (D-ROM-WRITE).
  > **Revision 1:** the draft forbade ROM→RAM record assignment (D-ROM-INTO-RAM). The strains it cited (shmup/S:69, topdown/S:81) were about aliasing, which value semantics already prevents (review F15). Withdrawn.
- **Enums** `enum Dir { up, down, left, right }`: `u8` tags, written qualified (`Dir.up`) except as `match` patterns. `Dir` is special-cased: it converts to a unit `v2` in arithmetic (`pos + d * 16`), as every top-down and grid game did (topdown/T:112, sokoban). User enums do not.
- **Unions** `union Action { Fight(target: foes.Index), Fire, Heal(target: party.Index), Run }`: a tag plus the largest payload. Payload fields are named. `match` must be exhaustive (D-MATCH-NOT-EXHAUSTIVE lists the missing variants; `ldh fix` adds the arms with empty bodies). `x is Fire` is a boolean test; `x as Fight` is a checked narrowing (interpreter-checked, ROM-unchecked). There is no type alias and no anonymous union: the RPG's "member or foe" is a union of two typed indexes, below.
- **Arrays** `T[N]`: fixed size, `len` is a constant, indexing is checked in the interpreter and unchecked on hardware unless the index is a non-constant `u16` into an array ≤ 256 long, where the compiler masks nothing and warns W-INDEX-UNCHECKED. A `for x in arr` loop is always in bounds. **Every named array of records has a typed index**, `arr.Index`: a `u8` the checker knows is `< len(arr)`. Literals in range, `for (i, x) in arr` and `arr.Index` casts (`k as party.Index`, interpreter-checked) produce one; arithmetic on one yields a plain `u8`. This is how a record *in* an array is referred to without a reference: the RPG's `Fight(target: foes.Index)` keeps identity across the round, so "a target that died earlier in the round is replaced" (specs R1) is a check on `foes[a.target].hp`, not on a snapshot (review F2). It mirrors `table` rows, whose names are the implicit enum `tbl.Row`.
- **Tables** `table foe_kinds: Stats (hp, atk, def) { SLIME: 12 5 2 … }`: a ROM array of records with named rows. `foe_kinds.SLIME.hp`, `foe_kinds[i].atk`, `for r in foe_kinds`, `foe_kinds.len`. Row names are an implicit enum `foe_kinds.Row`. Every bake-off agent invented this (rpg/T:12-24).
- **`ring<T, N>`**: a fixed-capacity stack with `push`, `pop -> T?`, `size`, `clear`, `top -> T?`. The Sokoban undo stack. (`T?` on a value type is legal *only* as a `ring` result and must be narrowed by `let … else`.)
- **Optional references** `Kind?`: a reference to a live actor or `none`. Only *references* are optional, never values; `u8?` is an error (D-OPTIONAL-VALUE: "use a union or a sentinel"). A `Kind?` must be narrowed by `let s = … else { }`, `if let s = … { }`, `match`, or `if s != none { … s … }` (flow typing, TS-style, within one block and not across a wait). Reading a field through an un-narrowed `Kind?` is D-OPTIONAL-UNCHECKED.
- **Actor references** `Kind` (non-optional) are stable within a tick. A `Kind` local may live across a wait **only if no `kill` of that kind exists anywhere in the program** (then nothing but the scene's end can invalidate it, and the scene's end aborts the script too); otherwise it is D-REF-ACROSS-WAIT, remedy: declare it `Kind?` and narrow after the wait. A `Kind?` stored across ticks is checked: the slot carries a generation counter ([06-compilation.md](06-compilation.md)), so a reference to a killed or reused slot reads as `none`. The counter is 8 bits and wraps after 256 reuses of one slot; a reference held across 256 spawns into the same slot would read as live again. That is documented, not prevented: no corpus game holds a reference that long, and the interpreter's debug check reports a wrapped generation.
  > **Revision 1:** the draft said a non-optional reference "reads as `none`" across ticks, which breaks the type (review F16). The rule above replaces it.
- **Single kinds.** A kind with no `pool` declaration has exactly one slot. `K.field` reads it; reading it while no instance is live is a debug error in the interpreter and reads the slot's last values on the ROM, so the checker requires either a dominating `spawn K` in the same owner or a guard on `K.alive`. (The draft's "spawned outside a loop" proof is withdrawn: Pong spawns its ball once, but the rule was unsound for any spawn in a loop; review F16.)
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

- The checker computes `writes`, `reads` and `waits` for every callable from its body and the callables it calls (the call graph is acyclic: recursion is D-RECURSION). A `fn` that writes or calls a proc: D-FN-IMPURE (fixable to `proc` when the callable is used only in statement position). A `proc` that reaches a wait: D-PROC-WAITS. A `task` with no reachable wait: D-TASK-NEVER-WAITS, fix: `proc`. A task called without `await`: D-TASK-WITHOUT-AWAIT (sokoban/T:61 called tasks bare). A proc or fn called with `await`: D-AWAIT-NOT-TASK.
- **Loops in `fn` and `proc` bodies are bounded.** A `while` there must carry `max N`; the interpreter counts, the ROM doesn't, and `ldh budget` reports the bound as the loop's worst case. `repeat n` and `for` over an array or pool are bounded by construction. The loop-must-wait rule applies to scripts and tasks only ([04-semantics.md](04-semantics.md) ▸ Waiting; review F5).
- Procs are what the RPG's 17-frame bug (rpg/S:42), the shmup's three `await fire` (shmup/T:198) and the scroller's `control()` (round3/respawn.tick:9) needed.
- `rand` is a proc-level effect (it advances a stream), so a `fn` can't call it; `when` conditions therefore can't consume randomness, which keeps `when` evaluation order irrelevant to the RNG.
- **Parameters.** Values, records, arrays and rings are passed **read-only, without copying**: a write to a parameter's field is D-PARAM-READONLY. A parameter declared `inout` is written through the caller's storage, and the call site marks it: `step(&self.pos, &vel, &body, HERO_BODY, level)`. An `inout` argument must be a place (a variable, field, element or `self.field`); the compiler passes its address, so a dynamic index (`&foes[i]`) is fine. Actors and pools are identities and are always passed by reference, writable, without `&` (`self` included). **Exclusivity (Swift's rule, ruled):** an `inout` argument may not overlap another argument of the same call, nor any global, scene field or actor field the callee reads or writes (the callee's `reads`/`writes` facts make this a static check). Overlap that depends on a dynamic index (`&foes[i]` and `&foes[j]`) is rejected conservatively (D-EXCLUSIVITY: pass one, or split the call); the interpreter also checks it dynamically. What this buys: the SM83 code never needs to reason about aliasing, the oracle's memory model is exact, and a reader sees every write at the call site.
  > **Revision 1:** the draft passed records by value and arrays by reference (review F2, blocker); every kernel `State` write was lost. The rule above is Ben's ruling 7 plus the main thread's exclusivity direction.

## Scopes and names

- One namespace per module for items; `use m` brings `m.X`; `use m { X }` brings `X`. A name imported twice is D-AMBIGUOUS-NAME listing both paths (cli-design ▸ "ambiguity is an error listing every candidate").
- Inside an actor: fields, then the enclosing module. A local shadowing a field is D-SHADOWS-FIELD (calibration ▸ Tick name clash). Loop variables are block-scoped (shmup/S:87, a global `i` clobbered).
- Scene fields are per scene and reset when the scene starts (the reset-sprawl fix: platformer/S:66, blocks/T:479-489 reset 12 globals by hand). `var` is program-wide and persists across scenes; `saved` vars additionally join the SRAM record. The lint L-VAR-RESET-IN-SCENE flags a `var` that is only read inside one scene and assigned at its start: "make it a scene field".
- Actor fields reset to their defaults on every spawn; spawn arguments override.

## Inference

- `let` infers from the initializer; literal-only initializers default to `u8` / `fx`, with the first use that needs a wider type promoting the inference *at the declaration* (bidirectional within one function, no global inference). `let x = 0; x = 300` makes `x: u16`. Compound assignment never changes the inferred type: `let x = 0; x -= 1` is a wrapping `u8`, and an author who wants a signed counter writes `let x: i8 = 0`.
  > **Revision 1:** the draft inferred `i8` here with a warning (review N4); under the wrapping policy that was an exception for no gain.
- Field and parameter types are always written. Return types are written; `-> T` is required when any `return e` exists.
- Generic built-ins (`T[N]`, `ring<T,N>`, `Kind?`) infer `T` from use; no user generics (01-language ▸ absent).

## What the types enforce about the machine

| hardware fact | type rule |
|---|---|
| WRAM is 8 KB (DMG) and must be statically laid out [V Pan Docs ▸ Memory Map] | no heap types; pool capacities are constants; array sizes are constants; a logic-readable map declares `ram` and its bytes are counted ([05-runtime-kernels.md](05-runtime-kernels.md) ▸ Maps) |
| The CPU has no multiply or divide | `*` and `/` by non-constants are allowed but their cost is reported per statement by `ldh budget`; `/` by a constant power of two compiles to shifts, by other constants to a routine, and L-DIVIDE-IN-LOOP flags non-constant division in an `every frame` |
| ROM is banked, 16 KB at a time | `table`, `map`, `picture`, `text` are ROM-only types; ROM is never written (D-ROM-WRITE) |
| OAM holds 40 objects | the sum of `pool` capacities × sprite object counts is checked against 40 at compile time (W-OAM-OVERSUBSCRIBED, with the flicker kernel as the remedy) |
| Serial is one byte per exchange | `link` takes and returns `u8` (link play is outside edition 1; backlog) |
| The screen is 20×18 tiles | `text … at (col, row)` with constant arguments is range-checked |
