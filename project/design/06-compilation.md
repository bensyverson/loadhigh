# LoadHigh: compilation

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Pipeline: source → tokens → AST → typed AST → **LIR** → (interpreter | RGBDS assembly → gbcli build → ROM). The IR is the contract: the interpreter executes it and the backend lowers it, so the oracle compares two executions of *one* lowering of waits, memory and arithmetic, and only the final code generation differs.

## Stages

1. **Lex and parse** (`ldh-syntax`): hand-written lexer with the newline rule, recursive-descent parser with error recovery at `TERM` and `}` so one bad line yields one diagnostic and the rest still type-checks. Produces a lossless CST (for the formatter) and an AST.
2. **Resolve and type** (`ldh-check`): name resolution across modules; the type rules of [03-types.md](03-types.md); the `writes`/`waits` facts per callable; exhaustiveness; loop-must-wait on the CFG; the singleton-kind proof; the OAM, ROM and WRAM sizing that needs only declarations.
3. **Lower to LIR** (`ldh-lower`): Céu-style splitting at waits, static frame layout, pool and scene layout, template compilation, raster schedule, interrupt plan, bank assignment.
4. **Interpret** (`ldh-vm`): executes LIR tick by tick with debug checks; produces traces and budget reports.
5. **Emit** (`ldh-gb`): LIR → RGBDS `.asm` + `.inc` + the runtime's asm + a link script and `.sym`; then `gbcli build` by protocol.

## LIR: the intermediate representation

LIR is a typed, flat, resumable program over static memory. It is `serde`-serializable (`ldh ir --json`) and versioned with the edition.

```text
Program {
  edition, target,
  layout: Layout,                      // every byte of WRAM/HRAM/SRAM with a symbolic name
  consts: [Const], tables: [RomBlob],  // ROM data with bank assignment
  scenes: [Scene { id, fields, pools, scripts: [ScriptId], handlers: [Handler], schedule: RasterPlan }],
  kinds:  [Kind  { id, fields, sprite, hitbox, scripts, handlers, frame_size }],
  scripts:[Script { id, owner, frame: FrameLayout, blocks: [Block] }],
  events: [Event], rngs: [Rng], saved: SaveLayout, tests: [Test],
}
Block { id, ops: [Op], term: Term }
Op   := Load | Store | Bin(op, ty) | Un | Cast{from,to,checked} | Call(proc|fn) | Spawn | Kill | Emit
      | Text | QueueWrite | Play | Music | Link | Rand(stream) | Asm(id)
Term := Goto(b) | If(v, b1, b2) | Switch(v, [(k, b)]) | WaitTicks(n, resume=b) | WaitUntil(expr_block, resume=b)
      | WaitEdge(button, resume=b) | Yield(resume=b) | AwaitTask(task, args, resume=b) | Fork([b…], join=b, kind=par|race)
      | Return(v) | GotoScene(s) | Suspend(set, body=b, resume=b) | Cut(fade, body=b, resume=b) | End
```

- **Values** are typed slots in the script's frame (locals), the owner's fields, or `var`s; LIR has no registers or stack. All types are the surface types; the backend chooses register allocation per op.
- **Every wait is a block terminator** that names its resume block. A script's state at a tick boundary is `(current resume block, timer)` per trail plus its frame, which is exactly what the ROM stores and what the interpreter stores.
- **Expressions in `WaitUntil` and `when`** are separate pure blocks, evaluated at the owner's turn.
- Why the interpreter runs LIR and not the AST: an AST interpreter would have its own scheduler, its own notion of frames and its own arithmetic; any disagreement with the ROM could then be either a compiler bug or an interpreter bug. On LIR, the scheduler, the memory model and the arithmetic are shared code; the oracle isolates code generation. (The cost: no "quick AST interpreter" shortcut; LIR is on the critical path of the first spike, S1.)

## Lowering waits and concurrency (Céu's scheme, adapted)

Sources: the TECS 2017 paper's rules as summarized in the [survey](../2026-11-07-prior-art-survey.md) ▸ Céu [V survey; the paper itself R].

- **Trails.** Each script activation is a trail: `{ resume: u16, timer: u16 }` (4 bytes; Céu's is 3). A scene has a static trail table sized to the maximum number of simultaneously live branches, computed from the nesting of `par`/`race`/handlers (each handler is a trail; a `par` with k branches adds k−1). An actor kind has its own table per slot.
- **Frames.** A script's locals live in a frame laid out as: locals of sequential blocks in a *union*, locals live across a `par`/`race` in a *struct* of the branches' frames, and task-call frames nested in the caller's frame at the call site (a task called from two sequential sites shares one slot; from two parallel branches, two). The call graph is acyclic, so the layout is finite and computed by one post-order walk. **Flow-typed liveness** shrinks it: a local dead across a wait doesn't need frame space (it can live in registers or scratch).
- **Resume.** Each tick, the scheduler walks the trail table in owner/declaration order; a trail whose timer hits 0 (or whose wait condition holds) jumps to `resume`, with `HL` = frame base. Code after a wait is a labeled block in ROM; `resume` is the label's address. One `jp hl` per resumed trail; no switch over states (survey ▸ "What in the brief is wrong" 3).
- **Abort** of a `race` loser: clear its trails (set `resume` to the null label), run its `finally` procs in reverse nesting order. Because frames are static, nothing is freed.
- **Handlers** are trails whose `resume` starts at the handler's entry while idle, guarded by the trigger test the scheduler runs (button edge, event bit, `when` edge bit, `every` counter, collision pair bit).
- **Events.** `Emit` calls the matching handlers' entry blocks directly (synchronous), with a static nesting bound (04-semantics ▸ Rulings 2).

## Memory layout

DMG WRAM is 8 KB (`$C000–$DFFF`), HRAM 127 bytes [R Pan Docs ▸ Memory Map; V to confirm in S1]. Layout, highest fixed cost first:

| region | contents | size (sketch) |
|---|---|---|
| runtime | shadow OAM (160 B), write queue (B + 3·entries), raster table ×2 (288 B when any band varies per line), streamer state, input, timers, RNG streams, hUGEDriver (~100 B [V gbcli research]) | ~0.7–1 KB |
| `var`s | program globals, `saved` ones contiguous for the SRAM copy | as declared |
| **scene union** | one arm per scene: its fields, its pools (slot = kind fields + trail table + frame), its scripts' trails and frames, its map edit log | max over scenes |
| stack | the SM83 stack for calls and interrupts, fixed | 256 B |

The scene union is NESFab's modes and Céu's sequential union at once [V survey]: scenes never coexist, so they overlay. The compiler prints the layout as a table (`ldh budget --wram`) and a `.sym` for gbcli.

**Pools** are arrays of fixed-size slots with a generation byte each; a `Kind?` reference is `(slot index, generation)`; a dead or reused slot fails the generation check and reads as `none` (03-types).

## Banking

ROM0 (16 KB, fixed) holds the runtime, the scheduler, every script's code for the *start* scene's critical path if it fits, the interrupt handlers and the trampolines. Everything else is assigned to switchable banks by a first-fit over (scene code, that scene's tables and maps) so a scene's working set shares a bank where possible; a cross-bank call goes through a trampoline that saves and restores the bank byte. `map … bank N` pins. Over 2 MB or over 8 KB WRAM is D-ROM-OVERFLOW / D-WRAM-OVERFLOW naming the largest contributors. Bank switching cost is reported per call site in `ldh budget`.

## VBlank, HBlank and the interrupt schedule

- **VBlank handler** (fixed order): OAM DMA, drain the write queue up to B, hUGEDriver tick, sample input, set the tick-ready flag. The main loop runs the tick's logic, then `halt`s until the flag. A tick that is still running when VBlank arrives: the handler does DMA and audio only, skips input, and sets a lag counter the oracle trace and `gbcli` both expose.
- **STAT/LYC schedule**: built per scene from HUD, window and `raster` bands into a sorted list of (line, action); one handler, table-driven. A scene with none of these has STAT off.
- **HBlank windows** not consumed by the schedule can drain the write queue, which raises the effective B; edition 1 does not (simpler, measurable); noted as the lever if B measures too small.

## Budgets, and how they're reported

`ldh budget [file] [--json]` prints, per scene: WRAM used/8192 with the top five contributors; ROM by bank; OAM worst case (pool capacities × objects per metasprite, with the per-line estimate when positions are constants); VRAM tiles used/256 per map and /384 total with sprites; the write queue's worst static tick (sum of constant-size writes in any one tick's straight-line code) versus B; raster bands' HBlank cycles versus the minimum mode-0 window; and a **static cycle estimate** per `every frame` body and per script block (sum of per-op costs from a table the backend owns), labeled as an estimate. The measured numbers come from gbcli (`ldh measure` runs the ROM in gbcli and attributes cycles to LIR blocks through the `.sym`). The two are reconciled in one report, each labeled (evidence rule: two figures must be subtracted and explained).

## The asm escape hatch

```ldh
asm proc present_road(tbl: u16 in hl) reads [road_tbl] writes [reg.scx] cycles <= 20 {
  model { reg.scx = road_tbl[line] }
  ld a, [hl+]
  ldh [rSCX], a
}
```

- `reads`/`writes` list LoadHigh names (variables, fields, registers); the allocator keeps them stable and addressable, and the checker treats the proc as writing exactly those (NESFab's `employs` [V survey]).
- `cycles <= N` is a claim; `ldh measure --asm` checks it with gbcli's cycle profiler and the build fails on a violation.
- `model { }` is a LoadHigh body with the same signature, used by the interpreter; the oracle compares the ROM (running the asm) to the interpreter (running the model), so a wrong model shows up as a divergence at this proc.
- Register names, directives and macros are RGBDS's; `ldh` passes the block through with symbols renamed, and RGBDS's own errors come back mapped to the `.ldh` line.
- An `asm` block cannot wait, spawn, or touch memory it didn't declare (undeclared symbols are RGBDS link errors mapped to D-ASM-UNDECLARED-ACCESS).

## Trace format (the oracle's input)

One JSON Lines record per tick from `ldh trace` and from `ldh oracle`'s gbcli side alike: `{tick, scene, vars:{…}, actors:[{kind, slot, gen, fields}], pools:{name: count}, camera, rng:{stream: state}, lag, budget:{queue_bytes, oam_lines_over}}`. The gbcli side is produced by `read` ops on the symbols the compiler emitted, batched one request per tick boundary (a `run --until "u32[wTicks] == N"` then `read`s; see [07-toolchain-cli.md](07-toolchain-cli.md) ▸ oracle). A divergence report names the first tick, the field, both values, and the LIR block each side was in.

## Alternatives considered

- **Compile to C and use GBDK/SDCC:** rejected. A second compiler with its own calling convention and bank model between us and the hardware; cycle costs opaque; the asm escape hatch would be SDCC's inline asm. The ruling says RGBDS via gbcli.
- **Flat state machine per script (Esterel-style automaton):** rejected; product blowup with `par` [V survey].
- **Stackful coroutines (one SM83 stack per trail):** rejected; 8 KB WRAM can't afford a stack per actor slot, and the interpreter oracle would have to model stack depth.
- **AST interpreter for `ldh run`:** rejected above; the oracle needs the shared lowering.
- **A general register allocator:** edition 1 uses a per-op pattern table with `HL` as the frame base and `A/BC/DE` scratch; measured against hand asm in S7 before anyone builds more.
