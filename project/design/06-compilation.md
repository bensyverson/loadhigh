# LoadHigh: compilation

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Pipeline: source → tokens → CST/AST → **typed AST** → (**interpreter** | **LIR** → RGBDS assembly → gbcli build → ROM). The typed AST is the contract both executors start from: the interpreter runs it directly with its own scheduler and memory model; the compiler lowers it Céu-style to LIR and emits asm. The oracle compares the two at tick boundaries, so it is a real differential test of the lowering, the frame layout, the scheduler order and the raster schedule.

> **Revision 1 (2026-11-07).** The draft had the interpreter execute LIR "so the oracle compares two executions of one lowering", which made it blind to every lowering bug (review F9) and departed from decision ruling 3 without saying so. Ruled: the interpreter runs the typed source. What the two executors *share* is deliberately small and declared: the arithmetic primitives and math tables (`ldh-tables`), the trace types, and the semantics in [04-semantics.md](04-semantics.md). When they disagree, finding out which is wrong is the oracle's purpose (R20 in [10-risks-spikes.md](10-risks-spikes.md)); an LIR-level debugging aid is in the backlog.

## Stages

1. **Lex and parse** (`ldh-syntax`): hand-written lexer with the newline rule ([02-grammar.md](02-grammar.md)), recursive-descent parser over the grammar in `scripts/ldh.lark` with error recovery at `TERM` and `}` so one bad line yields one diagnostic and the rest still type-checks. Produces a lossless CST (for the formatter) and an AST.
2. **Resolve and type** (`ldh-check`): name resolution across modules; the type rules of [03-types.md](03-types.md); the `writes`/`reads`/`waits` facts per callable; exclusivity of `inout` arguments; exhaustiveness; loop-must-wait and loop bounds on the CFG; the single-kind rule; the OAM, ROM and WRAM sizing that needs only declarations. Output: the typed AST.
3. **Interpret** (`ldh-interp`): executes the typed AST tick by tick with debug checks; produces traces, budget reports and the logical framebuffer.
4. **Lower to LIR** (`ldh-lower`): Céu-style splitting at waits, static frame layout, pool and scene layout, template compilation, raster schedule, interrupt plan, bank assignment.
5. **Emit** (`ldh-gb`): LIR → RGBDS `.asm` + `.inc` + the hardware layer's asm + the `std` modules compiled like user code + a link script and `.sym`; then `gbcli build` by protocol. **Every emitted `SECTION` is named for its source** (`file:line:owner`, ruled, rulings ▸ Eleventh round 3): rgblink reports a fixed-address error by section name only, with no file or line (S1, R16), so `ldh` maps linker messages back through that name. Emit also places nothing in `$0000–$00FF` (guard sections, as S1's `rt.inc` does) and asserts every resume label is at `$0100` or above: a label there has high byte 0, the null-trail encoding, and the linker raised no error when S1 hit it.

## The target seam

Edition 1 has one target, `dmg`; an NES target is kept possible (rulings ▸ Eighth round; [portability audit](../2026-11-07-portability-audit.md)). Everything above LIR is target-neutral: parsing, checking, the typed AST, the interpreter's scheduler and memory model, `ldh-tables`, the trace types, and LIR itself, which already carries `target`. A target supplies four things:

| seam | edition 1 (`dmg`) | a second target adds |
|---|---|---|
| **profile** (`ldh-target`) | the Game Boy's constants: screen 20×18 tiles, OAM 40 and 10 per line, WRAM 8 KB and HRAM, 16 KB ROM banks, palette counts, B = 170 and E = 5, 59.73 Hz | its own profile, keyed by target and region (NES NTSC and PAL differ in frame rate and in B) |
| **backend** (`ldh-gb`) | LIR → RGBDS asm, the SM83 pattern table, MBC5 bank fitting, the interrupt plan below, the `std.hw` asm, the ROM header | a sibling crate, e.g. LIR → ca65 asm with a 6502 pattern table, a mapper's banking, an NMI/IRQ plan |
| **hardware model** | the Rust model of the Game Boy's `std.hw` ([05-runtime-kernels.md](05-runtime-kernels.md)) | its own model |
| **display model** | the interpreter's 160×144 framebuffer with background, window and objects | its own layers and limits, read from its profile |

Three rules keep the line in place. **`ldh-lower` reads machine facts only from the profile** (page size, RAM regions, bank size, split and band limits), never from a literal. **It emits a target-neutral display plan** (a split at line L, per-line bands, map flips, cuts) that the backend realizes: LYC and HBlank interrupts here, sprite-0 or a mapper IRQ on another machine. **It emits a layout map** (`layout.json`: field path → address and type, as S1's `spikes/s1/layout.json`) beside the `.sym`, and the oracle reads state through the map, so nothing above the backend parses an assembler's symbol format. The per-op pattern table and bank fitting are therefore the backend's, not `ldh-lower`'s. No trait is written for these seams until a second target exists; edition 1 builds the `Target` enum, the `dmg` profile and the module boundaries.

## LIR: the compiler's intermediate representation

LIR is a typed, flat, resumable program over static memory, internal to the compiler (`ldh ir --json` prints it for inspection; it is not an interchange format).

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
      | Text | QueueWrite | Play | Music | Rand(stream) | Asm(id)
Term := Goto(b) | If(v, b1, b2) | Switch(v, [(k, b)]) | WaitTicks(n, resume=b) | WaitUntil(expr_block, resume=b)
      | WaitEdge(button, resume=b) | Yield(resume=b) | AwaitTask(task, args, resume=b) | Fork([b…], join=b, kind=par|race)
      | Return(v) | GotoScene(s) | Suspend(set, body=b, resume=b) | Cut(fade, body=b, resume=b) | End
```

- **Values** are typed slots in the script's frame (locals), the owner's fields, or `var`s; LIR has no registers or stack. An `inout` parameter is a slot holding an address. The backend chooses register use per op from the pattern table.
- **Every wait is a block terminator** that names its resume block. A script's state at a tick boundary is `(current resume block, timer)` per trail plus its frame, which is exactly what the ROM stores.
- **Expressions in `WaitUntil` and `when`** are separate pure blocks, evaluated at the trail's turn (04 §3).

## Lowering waits and concurrency (Céu's scheme, adapted)

Sources: the TECS 2017 paper's rules as summarized in the [survey](../2026-11-07-prior-art-survey.md) ▸ Céu [V survey; the paper itself R].

- **Trails.** Each script activation is a trail: `{ resume: u16, timer: u16 }` (4 bytes; Céu's is 3). A scene has a static trail table sized to the maximum number of simultaneously live branches, computed from the nesting of `par`/`race`/handlers (each handler is a trail; a `par` with k branches adds k−1). An actor kind has its own table per slot. **Trail counts for the edition-1 scenes** [I, from the specs]: Pong's Play scene 1 + 2 paddles × 1 + ball × 2 = 5; Sokoban's Level 1 script + 3 handlers + hero 2 = 6; the platformer's level: scene 3, hero 1 + 3 handlers, 2 walkers × 2 = 11. The shmup (paper) with 8 + 12 + 4 pool slots at 2 trails each plus the ship's 4 is 52 [I: (8 + 12 + 4) × 2 + 4]; S1 measures at 11 and 64 (**Revision 2:** was "about 54" and "12 and 64"; check n1).
- **Frames.** A script's locals live in a frame laid out as: locals of sequential blocks in a *union*, locals live across a `par`/`race` in a *struct* of the branches' frames, and task-call frames nested in the caller's frame at the call site (a task called from two sequential sites shares one slot; from two parallel branches, two). The call graph is acyclic, so the layout is finite and computed by one post-order walk. **Flow-typed liveness** shrinks it: a local dead across a wait doesn't need frame space.
- **Resume.** Each tick, the scheduler walks the trail table in the order of 04 §3; a trail whose timer hits 0 (or whose wait condition holds) is resumed with **`DE` = frame base and `HL` = resume address, then `jp hl`**; the resumed block's first instruction is `ld h, d; ld l, e` when it wants the base in HL. Code after a wait is a labeled block in ROM; `resume` is the label's address. One `jp hl` per resumed trail; no switch over states (survey ▸ "What in the brief is wrong" 3). (**Revision 1:** the draft said `jp hl` "with HL = frame base", which is impossible; review F10.)
- **Abort** of a `race` loser: clear its trails (set `resume` to the null label), run its `finally` procs in reverse nesting order. Because frames are static, nothing is freed.
- **Handlers** are trails whose `resume` starts at the handler's entry while idle, guarded by the trigger test the scheduler runs (button edge, event bit, `when` edge bit, `every` counter, collision pair bit).
- **Events.** `Emit` calls the matching handlers' entry blocks directly (synchronous), with a static nesting bound (04 ▸ Rulings 2).
- **Data layout decision: array-of-structs.** A pool slot is one contiguous record (a two-byte header of generation and kind id, then kind fields, trail table, frame) that never crosses a 256-byte page, so with `H` = the slot's page every field is `ld l, a` away; a record passed `inout` is likewise one address in `DE`. **Protocol fields** ([03-types.md](03-types.md) ▸ Protocols) are laid out so that each protocol's fields sit at one offset in every conforming kind: the layout pass orders each kind's fields by the protocols it conforms to, most-shared first, and a protocol-typed reference is then the slot address alone; when a kind's protocols cannot all share offsets, the compiler emits a per-kind offset table for that protocol, indexed by the header's kind id (one extra `ld` and `add` per access [I]), and `ldh budget` names the kinds that fell back. S7 measures both paths on `grid.push`. Struct-of-arrays (NESFab's choice on the 6502) was weighed and rejected because `inout` and record copies need contiguous records; the access cost is the same order (about 6 M-cycles per field either way [I: `ld a,l; add k; ld l,a; ld a,[hl]`]). The padding this costs is reported per pool by `ldh budget --wram`. **The per-op pattern table** (one asm pattern per LIR op and per operand class, with its cycle count) is written and committed as `spikes/patterns.md` *before* S1 and S7 run, and both spikes hand-lower only from it, so what they measure is the compiler's code and not a human's best effort (review F10, F11). Positions stay 24-bit `px` everywhere in edition 1; the shmup's 50-odd collision pairs per tick are S7's forward-looking case and a per-kind 16-bit position type is a backlog item that S7's figure would un-park.

## Memory layout

DMG WRAM is 8 KB (`$C000–$DFFF`) and HRAM 127 bytes (`$FF80–$FFFE`) [V review, Pan Docs ▸ Memory Map; the draft's "to confirm in S1" was unnecessary, review N6]. Layout, highest fixed cost first:

| region | contents | size (sketch) |
|---|---|---|
| hardware layer | shadow OAM 160 B; write queue 256 B default plus `wCommitEnd`; the register shadows (LCDC, SCX, SCY, BGP, OBP0, OBP1, WX, WY, first LYC: 9 B); raster table ×2 (288 B when any band varies per line); streamer state; input; timers; RNG streams; hUGEDriver (~100 B [V gbcli research]); `wCurBank`, flags; in HRAM `hFrameReady`, `hDrainEnd`, `hMapSelect` (the BG map bit, owned by the drain; second check K3) and the DMA routine | ~0.6–1 KB |
| `var`s | program globals, `saved` ones contiguous for the SRAM copy | as declared |
| **scene union** | one arm per scene: its fields, its pools (slot = kind fields + trail table + frame, page-aligned), its scripts' trails and frames, its `ram` map shadows, its map edit logs and spawn tables | max over scenes |
| stack | the SM83 stack for calls and interrupts, fixed | 256 B |

The scene union is NESFab's modes and Céu's sequential union at once [V survey]: scenes never coexist, so they overlay. **Map edits that must outlive a scene** (the top-down's opened door, spec A4) are not scene state: an `edits N` log on a map declared at module level lives with the `var`s, and a `ram` map's shadow does too when the map is shared by several scenes (review F14). The compiler prints the layout as a table (`ldh budget --wram`) and a `.sym` for gbcli.

**Pools** are arrays of fixed-size slots with a generation byte each; a `Kind?` reference is `(slot index, generation)`; a dead or reused slot fails the generation check and reads as `none` (03-types).

## Banking

ROM0 (16 KB, fixed) holds the hardware layer, the scheduler, the interrupt handlers, the trampolines, and every script's code for the *start* scene's critical path if it fits. Everything else is assigned to switchable banks by a first-fit over (scene code, that scene's tables and maps) so a scene's working set shares a bank where possible; a cross-bank call goes through a trampoline that saves and restores the bank byte. `map … bank N` pins. The mapper is MBC5 (ruled), which addresses up to 8 MiB of ROM [V Pan Docs ▸ MBC5] (**Revision 1:** the draft said 2 MB; review N1); exceeding the declared cartridge size or 8 KB of WRAM is D-ROM-OVERFLOW / D-WRAM-OVERFLOW naming the largest contributors. Bank switching cost is reported per call site in `ldh budget`.

## Interrupts

The plan the review asked for (F8), with its figures. [V] figures were verified against Pan Docs by the review on 2026-11-07; [I] figures are arithmetic on them, shown.

**Enabled sources.** VBlank always; STAT only in scenes whose schedule has an entry; Timer from the VBlank that turns the LCD off in a cut until the **first VBlank after LCD-on**, which stops it and ticks the audio driver only if at least half a timer period (34 counts) has passed since the timer's last tick or an overflow is pending, so the song stays within half a tick of real time (S3(e); stopping at LCD-on instead loses a tick whenever the LCD was off over a frame, and ticking unconditionally there doubles one); the timer start writes DIV so its first period is exact; Serial and Joypad never in edition 1.

**VBlank handler, fixed order** (check C1, m7). (1) If `wCutPending`: turn the LCD off (we are ~10 M-cycles into VBlank [I: dispatch 5 plus the test]), clear it, set the LCD-off flag for the main loop, and go to step 5 (the audio tick still runs). **With the LCD off, the main loop stands in for steps 2 and 3** (second check K1): before the cut body, and again after a tick that runs with the LCD off (a scene's first tick), it consumes a set `hFrameReady` exactly as step 2 does (copying the shadow OAM directly) and drains the whole queue up to the boundary straight to VRAM, unbudgeted, then clears the flag; only then does it run the body, or turn the LCD on. So tick T's queued writes land before the body, as the interpreter applies them (04 §7), and a first tick run with the LCD off can publish, since the flag is clear when it starts. (2) If `hFrameReady`: copy `wCommitEnd` to `hDrainEnd`, run OAM DMA (160 M-cycles [V]), write the register shadows (on a frame with nothing published, the last applied split registers are restored instead, so the HUD survives a lag frame; ruled, rulings ▸ Tenth round 3; S3(c)(d)) to LCDC, SCX, SCY, BGP, OBP0, OBP1, WX, WY and LYC, **with LCDC's BG-map bit 3 taken from `hMapSelect`, not the shadow** (second check K3: the drain owns that bit, so a restore never undoes a flip), reset the STAT schedule pointer to its first entry, and clear `hFrameReady`. (3) Drain the write queue from its head up to `hDrainEnd`, charging `length + E` per entry against B and stopping before an entry that does not fit; a `double` entry's physical map is resolved here, against `hMapSelect`, from its logical tag (*hidden* or *twin*), never at append time, when flips still queued ahead of it would make "hidden" wrong (second check n2); execute a flip entry when a group ends in one, by toggling `hMapSelect` and LCDC bit 3 together; count `wTear` and `wTearUnallowed` in constant time, from a running count of pending visible-map entries kept at append (ruled, rulings ▸ Tenth round 3; S3(c)(d) found a scan of the queue held interrupts off for up to 2,224 M), for a stop that leaves a visible-map entry of a closed group pending ([05-runtime-kernels.md](05-runtime-kernels.md) ▸ Background). (4) Set the tick-ready flag. (5) **`ei`**. (6) `hUGE_dosound`. (7) `reti`. Input is not sampled here: the tick reads the joypad in phase 1 (04 §3). **IME discipline:** steps 1–4 run with interrupts disabled (IME is cleared on dispatch [V ▸ Interrupts]) and are bounded: DMA 160 + register restore ~40 + drain ≤ B × ~5.5 + bookkeeping ~80 ≈ 1,105 M-cycles for B = 150 (**measured**: B = 176 without the STAT work and **B = 170** with it, the figure edition 1 uses; E = 5; S3(a), S3(c)(d)) [I], which ends inside VBlank's 1,140 M-cycles [V: 10 lines × 456 dots ÷ 4]; S3(a) sets B so the drain's last byte lands before line 0's mode 3. The audio tick (variable, up to the low thousands of M-cycles for a dense pattern [R: hUGEDriver's own figures; S3(d) measures]) runs with interrupts enabled, so the earliest LYC split, **line 7 for a one-row top HUD** (LYC = 8N − 1, needed about 1,140 + 7 × 114 ≈ 1,938 M-cycles after VBlank starts [I]), preempts it and lands on time (**Revision 2:** revision 1 named line 8 against this arithmetic, which is line 7's start; check C4). The STAT handler is reentrant with respect to the audio tick because it touches only its own HRAM pointer and the PPU registers, saving every register it uses.

**STAT handler.** One handler, table-driven by a per-scene schedule of `(LY, action)` entries sorted by line, built by the compiler from `hud`, `messages`, the second window segment and `raster` bands. Mode: LYC=LY interrupt for sparse entries (a HUD split, a window segment), HBlank (mode 0) interrupt for per-line bands. **The split path** (a HUD or window-segment entry; ruled, check C4): the entry fires at LY = 8N − 1, the handler loads the entry's WX value and `rLCDC | OBJ` (read from the register, not a table constant; second check K3) into registers, busy-waits until STAT's mode bits read 0, stores both, advances the schedule pointer, writes the next entry's LY to LYC and returns; the wait is at most one line, ≈ 114 M-cycles [V: 456 dots ÷ 4], charged to the tick by `ldh budget` per split entry ([05-runtime-kernels.md](05-runtime-kernels.md) ▸ HUD has the HBlank arithmetic). **Per-line cost of the band path** [I, from instruction timings]: dispatch 5, `push af` 4, `ldh a,[hNext]` 3, `ldh [rSCX],a` 3, `jp` 4, `push hl` 4, load the table pointer 6, `ld a,[hl+]` 2, store next 3, store pointer 6, `pop hl` 3, `pop af` 3, `reti` 4 = **50 M-cycles per line**; the write itself lands about 20 M-cycles after dispatch, inside the shortest mode 0 of about 22 M-cycles only if those three instructions sit in the vector itself (raster/S:31's finding). Over the road's 96 lines that is 4,800 M-cycles, **27% of the frame's 17,556** [V: 70,224 dots ÷ 4]. The draft budgeted none of this against the tick; now `ldh budget --cycles` charges `lines × 50` to every scene with a per-line band, and S3(c) replaces the 50 with a measurement.

**Band fill.** A per-line table is refilled in phase 6 only when its inputs changed, by a `std` proc that copies from ROM tables or walks `sin`; the restriction D-BAND-NOT-TABLE (04 §7) keeps the fill to a lookup and an add per line, about 12 M-cycles × 96 ≈ 1,150 M-cycles [I], and the road's `curve × (line − 48)² / 256` becomes three 96-byte ROM tables, one per curve value, as the raster agent proposed (raster/S:33). The fill is charged to the tick budget beside the handler.

**Bank-switch protocol.** Interrupt handlers never switch banks for their own code: everything they run is in ROM0 or HRAM. The one exception is the audio tick, whose song data may be banked: the VBlank handler reads `wCurBank`, switches to the song's bank, calls the driver, and restores from `wCurBank`. Main code switches banks by writing `wCurBank` **first** and the MBC register second, so an interrupt between the two restores the value main code is about to set; a trampoline does the same on return. [I: the standard discipline; S3(d) runs with bank switches in the main loop to exercise it.]

**Window and sprites at a split.** A top HUD's entry at line 8N − 1 writes, in that line's HBlank, WX = 167 (the window hidden, LCDC's window bit untouched) and LCDC with OBJ on, computed as `rLCDC | OBJ` read before the wait rather than a table constant, so the split never resets the map bit a flip set (second check K3; 2–3 M-cycles before the wait, not after it) (objects are disabled above the split so they cannot draw over the HUD); a second window segment's entry at line 8r − 1 writes WX = 7 again. The VBlank handler restores WX = 7, the LCDC shadow and the first LYC every frame (above). The window's line counter does not advance while it is hidden [V ▸ Window], which the compiler's window-map layout accounts for ([05-runtime-kernels.md](05-runtime-kernels.md) ▸ HUD). (**Revision 2:** was "writes LCDC once: window off" at line 8N; check C4.)

**Spare HBlank windows** not consumed by the schedule could drain the write queue and raise the effective B; edition 1 does not (simpler, measurable); noted as the lever if B measures too small.

## Budgets, and how they're reported

`ldh budget [file] [--json]` prints, per scene: WRAM used/8192 with the top five contributors (`ram` shadows, spawn tables and the queue included); ROM by bank; OAM worst case (pool capacities × objects per metasprite, with the per-line estimate when positions are constants); VRAM tiles used/256 per map and /384 total with sprites, and whether the second map is taken by `double`; the write queue's worst static tick (the sum over that tick's constant-size writes of `length + E`, with the entry count shown) versus B; raster bands' per-line handler cost and fill cost, and each split entry's busy-wait; and a **static cycle estimate** per `every frame` body and per script block (sum of per-op costs from the pattern table), labeled as an estimate, **plus the fixed per-tick costs**: scheduler walk per trail, shadow OAM build per visible object, the STAT handler's `lines × cost`, and the VBlank handler. The measured numbers come from gbcli (`ldh measure` runs the ROM in gbcli and attributes cycles to LIR blocks through the `.sym`); reconciling the two in one report is backlog until S5 says the static model is worth keeping (ruled).

## The asm escape hatch

```ldh
asm proc present_road(tbl: u16 in hl) reads [road_tbl] writes [reg.scx] {
  model { reg.scx = road_tbl[line] }
  """
  ld a, [hl+]
  ldh [rSCX], a
  """
}
```

- `reads`/`writes` list LoadHigh names (variables, fields, registers); the allocator keeps them stable and addressable, and the checker treats the proc as writing exactly those (NESFab's `employs` [V survey]). An `inout` parameter arrives as an address in the named register pair.
- The body is a raw string so the whole file lexes under one grammar. Register names, directives and macros are RGBDS's; `ldh` passes the block through with symbols renamed, and RGBDS's own errors come back mapped to the `.ldh` line.
- `model { }` is a LoadHigh body with the same signature, used by the interpreter; the oracle compares the ROM (running the asm) to the interpreter (running the model), so a wrong model shows up as a divergence at this proc.
- A `cycles <= N` effect parses and is recorded, but its verification by `ldh measure --asm` is backlog (ruled).
- An `asm` block cannot wait, spawn, or touch memory it didn't declare (undeclared symbols are RGBDS link errors mapped to D-ASM-UNDECLARED-ACCESS). It is an item, not a statement; an ISR has no caller, so the raster handler is the hardware layer's and a user `asm proc` is called from LoadHigh.

## Trace format (the oracle's input)

One JSON Lines record per tick from `ldh trace` and from `ldh oracle`'s gbcli side alike: `{tick, scene, vars:{…}, actors:[{kind, slot, gen, fields}], pools:{name: count}, camera, rng:{stream: state}, at:{owner, statement}, measured:{lag, tear, tear_unallowed, lcd_off}, budget:{queue_bytes, entries, oam_lines_over}}`. The gbcli side is produced by `read` ops on the symbols the compiler emitted, batched one request per tick boundary (a `run --until "u32[wTicks] == N"` then `read`s; see [07-toolchain-cli.md](07-toolchain-cli.md) ▸ oracle). **Compared:** everything but `at`, `measured` and `budget`. **`at`** is each trail's resume point, mapped to a source statement (the ROM's from the `.sym` and the LIR block map; the interpreter's from the AST), and is what a divergence report prints beside the first differing tick, field and both values (R20; check C10). **`measured`** is the ROM's alone: the interpreter has no timing model, so `lag`, `tear` and `lcd_off` are reported, not compared, and `tear_unallowed > 0` fails the run as a budget violation named by tick (04 §7, §11; check C5). (**Revision 2:** revision 1 compared the three counters; corrected.)

## Alternatives considered

- **Compile to C and use GBDK/SDCC:** rejected. A second compiler with its own calling convention and bank model between us and the hardware; cycle costs opaque; the asm escape hatch would be SDCC's inline asm. The ruling says RGBDS via gbcli.
- **Flat state machine per script (Esterel-style automaton):** rejected; product blowup with `par` [V survey].
- **Stackful coroutines (one SM83 stack per trail):** rejected; 8 KB WRAM can't afford a stack per actor slot, and the interpreter oracle would have to model stack depth.
- **The interpreter on LIR:** the draft's choice, withdrawn (ruled; above).
- **A general register allocator:** edition 1 uses the per-op pattern table with `DE` as the frame base and `A/BC/HL` scratch; measured against hand asm in S7 before anyone builds more.
