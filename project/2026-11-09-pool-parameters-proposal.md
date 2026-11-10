# Proposal: pool parameters, so a kernel can spawn

2026-11-09, thirteenth session. For Ben's ruling. Part of the kernel design work (leaf `Jj4eY1`). It would un-park the backlog entry "Pool-typed parameters and the shmup's pattern tasks" (2026-11-07).

> **Accepted 2026-11-09** (rulings ▸ Twenty-eighth round 6), all three questions as recommended, and stated in design 03 ▸ Pool parameters. Two things changed after it: a callee may `kill` a member it reaches through a pool parameter (Thirty-first round 3, against rule 5 below), and pools are declared at the top level, not in a scene as the example below shows. The two unverified lowering points are answered in design 05-kernel-shmup ▸ The language and runtime under it.

**Status: proposed, not ruled.** Nothing here is in the design parts yet. Two claims below are marked *unverified*; they need a read of the lowering before this is applied.

## The problem

A kernel is a module of records, procs and tasks. It owns no state and no loop: the author passes state in and calls its steps. That composes well, with one hole: **a kernel cannot create actors.** `spawn` names a kind, and a library cannot name the author's kinds.

For one bullet the workaround is fine: the kernel computes a velocity and the author writes `spawn Shot(…)`. It fails for anything that spawns over time. A task that fires a 24-bullet spiral over 48 ticks has nowhere to hand its results:

- it cannot return them, since a task returns once, at its end;
- it cannot write them into an `inout` ring for the author to drain, since `inout` cannot cross a wait (03 ▸ Parameters).

Spike S4 met this as gap G40, and the shmup's `spread` and `aimed` were withdrawn (rulings ▸ Sixth round 4). The backlog's condition to un-park was "a second kernel needs to spawn into the author's pool". The kernels now being considered for the example games meet it three times: particles, projectile patterns and wave spawners.

## The proposal

**A parameter may be a pool, typed by a protocol: `into: pool P`.** The caller passes one of its pools whose kind conforms to `P`. Inside, the callee may spawn into it, naming the protocol where a kind would go.

```ldh
// in a kernel
protocol Projectile { vel: vel2 }

task spiral(into: pool Projectile, from: v2, n: u8) {
  for i in 0..n {
    spawn Projectile(pos: from, vel: rotated(SPEED, by: i * 16)) in into
    wait 2
  }
}

// the author's game
actor Shot: Projectile 8x8 sprite shot { vel: vel2 = (0, 0)  on hit Foe as f { kill } }

scene Stage {
  pool shots: Shot[24]
  on press a { spiral(shots, Ship.pos, 24) }
}
```

The rules:

1. **Only as a parameter.** A pool cannot be stored in a field, a local, a record or a return value. So a pool value never outlives the call it was passed to, and a task holding one dies with its scene, as every trail does (04 §2).
2. **The argument is a pool of the running scene** whose kind conforms to `P`. A pool of a non-conforming kind is a type error at the call, naming the missing field as D-PROTOCOL-FIELD-MISSING does.
3. **`spawn P(…) in into`** is the existing statement, `spawn K(…) [in pool] [else { … }]` (01 ▸ Statements), with a protocol in the kind's place. It may set `P`'s fields and the root `Actor`'s (`pos frame flip pal visible anim`), which is what a protocol-typed reference can already reach (03 ▸ Protocols 1). Every other field takes its kind's default. Its result is a `P?`, narrowed as any spawn's is.
4. **The other pool operations work too:** `for b in into`, `any(into, …)`, `all(into, …)`.
5. **Nothing else changes.** The kind's own handlers and script run as written by the author. The kernel cannot add behavior to what it spawns; it sets fields.

A kind parameter is not needed and not proposed: a pool holds one kind, so the pool says which.

## Why this shape

- **It adds no new idea.** Protocols already stand in for kinds as parameter types, reference types and sets (03 ▸ Protocols). This adds the fourth place a kind can appear: where new ones go. The grammar gains one type form, `pool P`, and no statement.
- **Every effect stays visible at the call.** `spiral(shots, …)` names the pool that gets written, as `&body` names the record that does. That is the rule the kernel model rests on (05 ▸ Kernels).
- **No closures, callbacks or generics.** A callback (`on_each: fn(v2, vel2)`) would also solve it, and would bring function values into a language that has none, with indirect calls on a CPU where they are costly and with effects the checker can no longer see.

## What it costs

**In the checker.** The effect facts gain "spawns into parameter n", attributed at each call to the pool passed, so the write budget, the OAM bound and D-PROC-WAITS reasoning see through the call as they do for `inout`. The OAM report's spawn-derived worst (rulings ▸ Twelfth round 15) falls back to the pool's capacity for a pool reached through a parameter, which is already its upper bound. Checking stays linear: a pool parameter resolves against a type already in hand (03 ▸ Inference).

**On the ROM.** `__spawn` already takes a pool descriptor's address in `HL` (spikes/patterns.md, row K3), so a pool argument is that two-byte address, and the call is unchanged. Protocol fields sit at shared offsets in every conforming kind (03 ▸ Protocols, cost), so the stores after it are the stores a concrete spawn makes.

- *Unverified:* where a kind's field **defaults** are written at a spawn. If the spawn site inlines them, a protocol spawn needs them reached through the descriptor (a default image or an init routine per kind). That is a small addition to the pattern table, but it is one.
- *Unverified:* that a `P?` result needs nothing beyond the `(slot index, generation)` pair a `Kind?` has, when the conforming kinds live in different pools.

**In the interpreter.** A pool value is a reference to the scene's pool; nothing new.

## What it does not do

- A kernel still cannot install handlers on the author's actors (rulings ▸ Twenty-sixth round 6). That stays: every trigger is written at its owner.
- A kernel still cannot spawn a kind of its own that the author never declared. Kinds carry sprites, and assets are the author's. A kernel that wants "a default explosion" ships a recipe, not an actor.
- It does not let a kernel hold what it spawned across a wait. A `P` reference may cross a wait only if no conforming kind is ever killed (03 ▸ Protocols 2), and bullets and particles are killed. A pattern task doesn't need to: it spawns and moves on.

## Alternatives considered

| alternative | why not |
|---|---|
| Keep the workaround (the kernel computes, the author spawns) | Works for a proc, not for a task that spawns across waits, which is what a pattern or a wave is |
| Compile a copy of the kernel body per pool passed (monomorphization) | Same surface as this proposal, different lowering. It costs ROM per use and nothing at run time. Worth keeping open as a backend choice; the descriptor is already there, so it is not the first choice |
| Function values or callbacks | New concept, indirect calls, effects hidden from the checker |
| A spawn-request ring the author drains | `inout` cannot cross a wait, so it fails for the same tasks |
| Kind parameters (`K: Projectile`) | Says less than the pool does, and still needs the pool |

## Two related questions, not answered here

Raised in the same conversation, and to be read during the kernel design, not guessed:

1. **Kernel-to-author signals.** Can a library module declare an event the author handles with `on`? `emit Event(args)` exists as a statement (01 ▸ Statements), but where an event is declared, and whether a module can own one, was not checked.
2. **Combining raster effects.** `raster NAME` is one setting per scene (rulings ▸ Twenty-sixth round 2). Whether two effects on different line ranges can share a scene is a question for `std.bands`' design.

## For Ben

1. Accept pool parameters as proposed, subject to the two unverified lowering points checking out?
2. Parameter-only (rule 1), or should a pool also be storable in a record, so a kernel's config can carry it? Recommended: parameter-only. A stored pool can outlive its scene, and nothing yet needs it.
3. The spelling `pool P` for the type and `spawn P(…) in into` for the statement.
