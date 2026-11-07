# Review: the LoadHigh design (2026-11-07)

Independent, adversarial review of [2026-11-07-loadhigh-design.md](2026-11-07-loadhigh-design.md) and its eleven parts under [design/](design/), step 2 of the confidence plan in [2026-11-07-decision-loadhigh.md](2026-11-07-decision-loadhigh.md) ▸ ruling 5. Job leaf `Ez7lUD`. Reviewer: Opus. I read the design, the binding rulings, the house CLI guide (`agents-md/modules/cli-design.md`), the house principles in `AGENTS.md`, the bake-off findings, specs, strain reports and round-3 excerpts, the frame-semantics draft, gbcli's README, design (§5 protocol) and `crates/protocol/src/request.rs`, and gbcli's asset-pipeline plan and research. I checked the hardware claims below against Pan Docs on 2026-11-07.

**Markers.** **[V]** verified: I opened the source and it says what I state (file:line, or the Pan Docs page). **[I]** inferred: my own reasoning or arithmetic from verified facts, not measured. Where I sketch LoadHigh code, it is my sketch, written against the design's grammar and types as they stand.

**Sources of hardware fact** (all fetched 2026-11-07, gbdev.io/pandocs):
- *Rendering*: 456 dots per line, 70,224 per frame; mode 2 is 80 dots, mode 3 is 172–289, mode 0 is 87–204; VRAM is accessible in modes 0, 1 and 2, and OAM in modes 0 and 1.
- *LCDC*: "Stopping LCD operation … may be performed during VBlank ONLY"; "the screen will stay blank during the first frame" after re-enabling; bit 3 selects BG map `$9800`/`$9C00`.
- *OAM DMA Transfer*: 160 M-cycles; on DMG "the CPU can access only HRAM".
- *Window*: hiding the window doesn't advance its row counter, so the row shown next time "will be the same as if it had not been hidden".
- *Interrupts*: dispatch takes 5 M-cycles; IME is cleared on entry; VBlank has the highest priority.
- *Interrupt Sources*: VBlank "is requested every time the Game Boy enters VBlank (Mode 1)"; STAT is a rising edge on a shared line.
- *MBC5*: up to 8 MiB ROM.

## What the design gets right

So the findings below read in proportion. These are my own judgments, not the designer's.

- **Braces.** Braces with newline termination are the right call, for error recovery and formatter ownership. I don't dispute open question 1; I would not spend S4/S6 budget on an indentation re-run.
- **Three callables.** `fn`/`proc`/`task` with an honest `await` fixes a real, cited bug class (rpg/strain.md:42, scroller/strain.md:25 [V]).
- **Céu-style lowering.** Static trails with unions for sequence and structs for parallel is the right compilation model (survey:201–205 [V]).
- **Kernels in LoadHigh.** Writing kernels in LoadHigh, with an `asm`+`model` fallback, is right.
- **The gbcli seam.** One protocol crate and no twin types is right, and gbcli's key tokens (`A@0`, `-A@2`) already match the design's `--keys` grammar (gbcli design §5 update, `RunArgs.keys` [V]).

The problems are at the hardware edge, in the data model, and in whether the spikes can actually fail.

## Findings, most severe first

Severity: **blocker**: the design can't be built or can't keep a stated promise as written. **major**: it will cost a redesign or mislead the spikes if not fixed before them. **minor**: fix in revision. **nit**: cosmetic.

---

### F1 — blocker — "Hold the display rather than tear" has no hardware mechanism, and the oracle can't see it

**Concerns:** 04-semantics.md:65 and :92 (ruling 4: "Tearing is never acceptable"); 05-runtime-kernels.md:17 and :81; 06-compilation.md:72.

**Claim.** Background writes from one tick are staged and committed in the next VBlank. If they exceed B, "the display is held (LCD stays on, logic stalls) until the queue is empty", so the result is lag, not tearing.

**Evidence.**
- [V] Pan Docs ▸ Rendering: with the LCD on, the PPU draws whatever is in the tilemap every frame. Nothing "holds" a picture. A queue drained over k VBlanks shows k−1 partly committed frames, which is exactly the tearing that falling blocks T5 forbids (specs.md:331).
- [V] The bake-off's blocks agent knew this. It got atomicity with a *hidden back buffer*, two playfield copies in one 32-wide map flipped by SCX (blocks/strain.md:7–8, :183). The design's runtime keeps the frame-semantics draft's wording ("holds the display", frame-semantics.md:108) without that mechanism. The blocks kernel's "double-buffers across two ticks when B is smaller" (05:81) names no buffer.
- [I] Two more holes in the same path:
  - The VBlank handler "drain[s] the write queue up to B" every VBlank, including during a lag frame while the tick is still appending (06:72). That commits a partial tick.
  - It does OAM DMA in a lag frame. If the overrun happens during phase 6, it copies a half-written shadow OAM.
- [I] Read-your-writes is unspecified. Logic that reads the playfield (blocks collision and line checks) can't read VRAM during mode 3, and with staged writes VRAM is stale anyway. A writable map needs a WRAM shadow, which costs WRAM and isn't in the layout table (06:57–60).
- [I] **The oracle compares logical state only (04 §11, 06:98), so it is blind to this whole class.** A tearing ROM passes every oracle run.

**Recommendation.**
- Define commit atomicity physically:
  - a two-buffer scheme (the second BG map via LCDC.3 [V], or a hidden map region flipped by SCX as the blocks agent did), with the region and its sync cost declared;
  - or, honestly, "commits over B are visible in pieces, in this order" with a lint.
- Specify a committed-queue boundary (double-buffered queue or a commit marker) and a "shadow OAM complete" flag that gates DMA.
- Specify WRAM shadows for logic-readable maps and count them in `budget --wram`.
- Add a pixel-level check to S3: a gbcli screenshot per frame during a 4-line clear, compared with the before and after images, so that no intermediate frame is accepted.

---

### F2 — blocker — Records can't be mutated through parameters, so the kernels' calling convention doesn't type-check

**Concerns:** 03-types.md:26 and :54; 05-runtime-kernels.md:51–56; 01-language.md:117, :132 and :181.

**Claim.** Records are value types, copied on assignment (03:26). "Parameters are passed by value for values and by reference for actors, pools, arrays and rings" (03:54).

**Evidence.**
- [V] Every kernel call passes a record it expects to be updated: `platformer.step(self, body, HERO_BODY, level)` with `body: platformer.State` (05:51–54). `State` holds `grounded`, `was_grounded`, `coyote_left` and `buffer_left` (05:61), which `step` must write. Under 03:54 those writes land on a copy and are lost. Coyote time and the jump buffer (spec F4) can't work.
- [V] `proc hurt(t: Fighter, d: u8) { t.hp = max(0, t.hp - d) }` (01:132) has three problems:
  - it mutates a by-value parameter;
  - it reads `.hp` from a union, which needs a `match` (03:28);
  - `Fighter = Member | Foe` (01:181) isn't expressible, because the grammar has only named-variant unions (02:31–32) and no type alias or anonymous union.
- [V] `union Action { Fight(target: Foe), … }` (01:117). In the RPG, enemies are "drawn as background tiles" (specs.md:263), so they are records, not actors. `target: Foe` therefore copies the foe's stats into the action. Damage applied later goes to the copy. Spec R1's "a target that died earlier in the round is replaced" (specs.md:277) needs identity, not a snapshot.

**Worked sketch.** This is the RPG round written as the design permits:

```ldh
var party: Member[2] saved
proc hurt_member(i: u8, d: u8) { party[i].hp = … }   // works only by indexing a global
```

Every kernel and helper degrades to "pass an index into a global array". That defeats `std.battle.damage`, `platformer.step` and every `State` record pattern in part 5.

**Recommendation.**
- Add a parameter mode for in-place mutation of a record, such as `inout body: platformer.State` (Swift) or `&mut` (Rust). It must be explicit at the call site (`step(self, &body, …)`), so a reader sees the write, and the effect checker records it in `writes`. Make it legal only for lvalues with static addresses, which is every record in this design.
- Give the RPG an idiomatic way to reference a record in an array, such as a typed index (`Foe` as `foes.Index`).
- Fix 01:117, 01:132 and 01:181 to match, and require every example in the design to type-check under parts 2 and 3 (see F4).

---

### F3 — major — The arithmetic that the oracle depends on is defined two ways, and the headline type-safety claim contradicts its own rule

**Concerns:** 03-types.md:18–19; 04-semantics.md:51–52; 01-language.md:132.

**Evidence.**
1. [V] **fx × fx rounding.**
   - 03:18 says intermediate products are "computed wide … then truncated toward zero to the result type".
   - 04:52 says "`(a × b) >> 8` … arithmetic shift … floor, not truncation toward zero … **Changed**", and part 3 wasn't updated.
   - 04:51 also defines `as` from fx to integer as "truncation toward zero for positives and toward −∞ for negatives", which is floor in both cases. Yet 03:19 says "`as` truncates".

   R2/S2 exist precisely to pin this, and the design gives two answers.
2. [V] **Unsigned subtraction.** 03:18's rule is "result type is the wider operand's class … signed∘unsigned of the same width → signed of the next width". By that rule, `u8 - u8` is `u8` and wraps. Yet the same line claims "`atk * 2 - def` with `u8`s is `i16`, which fixes rpg/S:251 at the type level". With all-`u8` operands, no rule makes that `i16`.
   - [I] The flagship example `t.hp = max(0, t.hp - d)` (01:132) is the very underflow bug the design says the types catch. With hp=5 and d=7, `t.hp - d` is 254 and `max(0, 254)` is 254, so the target becomes almost immortal.
   - [V] Round 3 wrote the same line (round3/battle.tick:28).
3. [V] **Intermediate overflow.** 03:19 claims the shmup's `Q(56)*age/120` overflow (shmup/strain.md:86) is "caught statically". Only *assignment* narrowing is static (D-NARROWING); `56 * age` with `u8 age` is `u8∘u8 → u8` and wraps silently on the ROM. The interpreter warns only in debug runs.
4. [I] **Mixed int and fx.** `int∘fx → fx` regardless of the integer's width (03:18), so `ticks * 0.5` (`u32`∘`fx`) is an 8.8 value that overflows silently.

**Recommendation.**
- Pick one rounding rule for each operation and state it once, in part 4. Part 3 links to it and doesn't restate it.
- Decide the subtraction rule explicitly. My suggestion: `-` on unsigned operands yields a signed type one width up (or makes the type checker demand `as`), and `*` on integers yields the next width up.
- Keep the shmup and RPG citations only if the new rule actually catches them.
- Add both examples to S2's torture corpus.

---

### F4 — major — The "normative grammar" doesn't parse the design's own examples; S4's "≤ 5 grammar changes" threshold is already failed

**Concerns:** 02-grammar.md:3, :19–136; S4 in 10-risks-spikes.md:38.

**Evidence** [V] (each construct is used in the design, and none is in the EBNF):

| construct | used at | grammar problem |
|---|---|---|
| `let b = spawn Ball(…) else goto Title` | 01:68 | `spawn` is not an expression (`primary`, 02:124–127); `else` needs a block (02:81) |
| `let x = await t(…)`, `let i = await menu …` | 01:162, 03:49 | `await` is statement-only (02:92) |
| `await cut fade 16 { … }` | 01:153 | `cut` is a statement, not a `wait_expr` (02:97, 02:105) |
| `center "PONG" row 6` | 01:81 | no production; calls need parentheses |
| `if c then a else b` / `value if cond else other` | 01:164 vs 02:111, 02:141 | the conditional expression is specified two ways; `then` is a keyword for neither |
| `if let s = … { }` | 03:32, 08:36 | absent |
| `as!` | 03:19, 08:32 | absent |
| `+\|=` | 04:91, 08:80 | absent from `assign_op` |
| `rng bag seeded 7` | 04:56 | not an `item` |
| `tileprops { … }`, `anim run`, `map … edits 64`, `sprite … dmg "…"` | 09:43, 09:54, 05:19, 09:81 | absent |
| `hud top N`, `messages rows 4 at row 14`, `window rows at row` | 05:21, 05:25 | called "library" (02:152) but not call syntax |
| test statements (`hold … for`, `expect within N:`, `screen …`) | 07:81 | "in 07", not in the EBNF |
| `finally`, `flash`, `dialog`, `choice`, `wrap`, `axis`, `cursor`, `stop`, `point`, `bg`/`win`/`hud`, `it`, `line` | 02:94–109, 02:127, 04:67 | used as keywords but missing from the reserved list (02:10) |

That is more than 15 changes before transcription starts. S4's "≤ 5 grammar changes" (10:38) either fails on day one or will be gamed by counting each family as one change.

**Recommendation.**
- Before S4, make the grammar and every code block in `design/` agree. Mechanically, extract every fenced `ldh` block and parse it against the EBNF; a stub parser or a careful hand pass is enough.
- Replace S4's criterion with "every construct used in the transcriptions has a production, and no production is ambiguous (LL(2) conflicts listed)". Count changes by *surface decision overturned*, not by edit.
- Pick one conditional-expression form. See F17 on which.

---

### F5 — major — Loop-must-wait forbids bounded `while` loops in procs, fns and menus; the RPG's own round loop is rejected

**Concerns:** 04-semantics.md:39; 08-diagnostics.md:27.

**Claim.** "A `loop`/`while` body with a path that reaches the loop head without a primitive wait is D-LOOP-WITHOUT-WAIT … `repeat n` and `for` … are exempt."

**Evidence.**
- [V] round3/battle.tick:47–53 (the excerpt the design cites as its battle corpus): `while i < 2: if party[i].hp == 0: i += 1; continue`. The skip-dead-member path reaches the head without waiting, so it is an error. The loop can't be a `for`, because B moves `i` *backward*.
- [I] Any search loop in a `proc` or `fn` can never wait, so under this rule every `while` in a `proc`/`fn` is an error. The RPG's "replace a dead target with the next living enemy" (specs.md:277) is one example; finding a row to clear is another.
- [I] Adding `yield` to satisfy the checker shifts timing by a frame, which is exactly the class of bug procs were added to remove (rpg/strain.md:42).

**Recommendation.**
- Apply loop-must-wait to *scripts and tasks only*.
- In a `fn`/`proc`, require a static bound (`while c max 16 { }`), checked in the interpreter and reported in budgets. That is the same device as `grid.apply(…, max 8)` (05:65).
- In tasks, accept a loop whose every no-wait path strictly advances a bounded counter, or require the same `max N` form.

---

### F6 — major — Order within a tick is still underspecified where the bake-off said it mattered: resumed handlers

**Concerns:** 04-semantics.md:24; 06-compilation.md:46–48.

**Evidence.**
- [V] 04:24 orders "fired handlers in declaration order, then the main script and its branches". It doesn't say when a *handler that is mid-wait* resumes: in its declaration slot with the fired handlers, or after the main script.
- [V] 06:46 says the scheduler walks trails "in owner/declaration order", which suggests the former, but part 4 is supposed to be normative.
- [V] This is precisely the blocks agent's DAS problem: "a shift must reset the lock timer *before* this frame's grounded check" (blocks/strain.md:77). DAS written as `on press right { move(); wait 16; while held.right { move(); wait 6 } }` depends on the answer.
- [V] Related: 04:26 says a `when` edge is "initialized to the value at declaration time so a condition true at spawn fires once". If initialized to *true*, the false→true edge never happens. The sentence contradicts itself; it must mean "initialized to false".

**Recommendation.**
- State the full intra-owner order: fired handler entries and resumed handler trails interleaved by declaration order, then the main script and its `par`/`race` branches in textual order. Also state where an `emit`-started handler's continuation resumes.
- Fix the `when` sentence.
- Add DAS (T2, T4) to S2's oracle corpus, because it is the order-sensitive case.

---

### F7 — major — `cut` turns the LCD off, but the design doesn't say how ticks are paced or counted while it is off

**Concerns:** 04-semantics.md:65; 05-runtime-kernels.md:17; 06-compilation.md:72; spec A5 (specs.md:165).

**Evidence.**
- [V] Pan Docs ▸ LCDC: LCD off only during VBlank; "the screen will stay blank during the first frame" after re-enabling.
- [V] Pan Docs ▸ Interrupt Sources: VBlank is requested on *entering mode 1*.
- [I] With the PPU off there is no mode 1, so no VBlank interrupt. The main loop "`halt`s until the [VBlank] flag" (06:72) would hang during a cut unless pacing switches to the timer interrupt.
- [V] 04:65 says the ROM "commits with the screen off, over as many frames as needed", but no frames exist then.

**Unspecified, and the oracle needs every answer:**
- How many *ticks* does `cut { }` consume, logically, in both the interpreter and the ROM?
- Do other owners run during `cut fade 16`'s 16+16 fade ticks? Walkers moving during a room fade would surprise authors.
- Can a `cut` body wait?
- Does `ticks` advance while the LCD is off?
- Spec A5 ("transitions take 32 frames ± 2") depends on all of these.

**Recommendation.**
- Define a cut as: fade-out ticks (others frozen, as `suspend others`), then exactly one logical tick for the body whatever its real duration (excess real time is lag, which is never compared), then fade-in ticks.
- The body must not wait.
- The ROM turns the LCD off only inside VBlank and paces from the timer while it is off.
- Add S3(e) criteria for tick-count agreement, not only "≤ 2 frames".

---

### F8 — major — The interrupt plan ignores interrupt latency, the per-line ISR's cost to the main loop, and the cost of filling band tables

**Concerns:** 05-runtime-kernels.md:21–23; 06-compilation.md:70–74 and :78; S3 (10:36).

**Evidence.**
1. **VBlank handler versus early splits.**
   - [V] IME is cleared on handler entry (Pan Docs ▸ Interrupts).
   - [V] The VBlank handler does OAM DMA (160 M-cycles), drains up to B bytes, then runs hUGEDriver (06:72).
   - [I] A top HUD needs an LYC split at line 8N, about 1,140 + 8N×114 M-cycles after VBlank starts. If the handler runs that long with IME off, the split lands late and the HUD edge jitters.
   - [V] S3(d) measures only "a top-HUD LYC split's cost", not this interaction.
2. **Per-line ISR cost.**
   - [I] A table-driven mode-0 handler costs roughly 35–45 M-cycles per line: 5 for dispatch, pushes and pops, loading the pointer from WRAM, the write, storing the pointer, `reti`.
   - [I] For the road (96 lines) that is about 3,400–4,300 M-cycles, about 20–25% of the frame's 17,556 [V Pan Docs: 70,224/4]. That time comes out of game logic, and neither R7 nor S7 counts it.
3. **Band-fill cost.**
   - [V] Band expressions are evaluated per line in phase 6 into a 144-byte table (05:23).
   - [I] `curve * (line - 48)^2 / 256` over 96 lines with software multiply runs to roughly 10k+ M-cycles, most of a frame. Water's `2 * sin(line + t, 32)` over 48 lines adds more.
   - [V] `ldh budget` reports only the ISR's HBlank cycles (06:78), not the fill.
4. **The write window.**
   - [V] The raster agent: SCX fine bits are latched at the start of mode 3 (raster/strain.md:31). The safe window for SCX is mode 0 *plus the next line's mode 2* (80 dots).
   - The design budgets against mode 0 alone (87 dots, 05:23). That is conservative, but it reflects a misreading of which register latches when.
5. **Smaller gaps** [V Pan Docs ▸ Window; I for the rest]:
   - sprites drawing over a top HUD (disable OBJ at the split);
   - the window's row counter not advancing while it is hidden, which a top HUD plus a dialog window must model;
   - the classic bank-switch race when an ISR or hUGEDriver switches ROM banks.
6. [I] The `asm proc present_road(tbl: u16 in hl)` example (06:83) takes an argument in HL, but an ISR has no caller.

**Recommendation.**
- Write an interrupt plan: IME discipline (re-enable early in VBlank after DMA, or keep VBlank work short and move audio after the split), priorities, and a bank-switch protocol.
- Count per-line ISR cycles and band-fill cycles in the tick budget.
- Make bands over `line` either table lookups with a reported fill cost, or reject non-table expressions whose estimated fill cost exceeds a threshold.
- Extend S3 with PASS/FAIL on: split stability under worst-case hUGEDriver and a full queue; total per-line ISR cost for 96 lines; band-fill cost for the road and the water.

---

### F9 — major — The oracle runs the same LIR on both sides, so it can't catch lowering bugs; this departs from ruling 3, and the runtime is written twice anyway

**Concerns:** 06-compilation.md:3 and :38; 05-runtime-kernels.md:8; decision ruling 3.

**Evidence.**
- [V] Ruling 3: "gbcli runs the ROM, the LoadHigh interpreter runs **the source**". The design has the interpreter run LIR "so the oracle compares two executions of *one* lowering" (06:3).
- [I] That is a deliberate narrowing, but it isn't flagged as a departure. It means bugs in `ldh-lower` show up identically on both sides and are invisible to the oracle: wrong frame-union overlap, a mis-sized trail table, wrong scheduler order, a wrong raster schedule. Only hand-written `test` expectations catch them.
- [V] The design's argument (06:38) is that with an AST interpreter "any disagreement … could be either a compiler bug or an interpreter bug". That is what differential testing is for, not a reason against it.
- [V] Meanwhile the *runtime* is implemented twice: "hand-written RGBDS asm … plus a Rust model" (05:8). That covers menu, say/dialog, fades, flicker, streaming, link, SRAM, and math tables. Those are large, timing-laden services whose two implementations must agree bit for bit, so the "isolates code generation" property doesn't hold for most of what the RPG and top-down games do.

**Recommendation.**
- Raise the ruling-3 departure to Ben explicitly.
- Shrink the dual-implemented runtime to the irreducible hardware layer: DMA, queue drain, ISRs, link byte exchange, SRAM copy. Write menu, say, dialog, fades, flicker and the streamer's *logic* in LoadHigh `std`, like the kernels. That reduces both the oracle surface and the build.
- Consider a small reference evaluator over the typed AST (locals as a map, no layout) used only for differential tests of the lowering. It is cheap next to a Rust runtime model.
- Add the lowering blind spot to the risk register (F12).

---

### F10 — major — The code shape doesn't fit the SM83: AoS pool slots, HL as frame base, `jp hl`, and 24-bit positions everywhere

**Concerns:** 06-compilation.md:46, :59 and :106; 03-types.md:12–13.

**Evidence.**
- [V] 06:46 resumes a trail by "`jp hl` … with `HL` = frame base". `jp hl` jumps to the address in HL, so HL can't also hold the frame base at that instruction.
- [I] The SM83 has no indexed addressing (no IX/IY). The design lays out pool slots as array-of-structs ("slot = kind fields + trail table + frame", 06:59) and addresses them through HL plus a per-op pattern table (06:106). Every actor field access becomes `ld de, k; add hl, de` or a recomputation. This is the known weak spot of SDCC-style struct access on the Game Boy.
- [I] The standard fix (NESFab on the 6502 does the same) is struct-of-arrays: each field in a 256-aligned array indexed by slot, so `ld h, HIGH(field); ld l, slot; ld a, [hl]`.
- [V] `px` is 24-bit for every actor's `pos` (03:12–13), including single-screen games (Pong, Sokoban, shmup, blocks, top-down) whose integer part fits in 8 bits.
- [I] Every movement add, every AABB test (the shmup has about 52 collision pairs per tick: 4×8 + 12 + 8) and every screen-position subtraction is three-byte arithmetic. The per-pair edge state for `on hit` isn't in the layout either.

**Recommendation.**
- Decide SoA versus AoS before S1 and S7, and write the per-op pattern table down *before* either spike runs, so the hand-lowering is the compiler's and not a human's best effort (F11).
- Fix the resume convention (frame base in DE or BC, or push and `ret`).
- Measure 24-bit versus 16-bit positions in S7, and consider a per-game or per-kind position width.
- Count collision pairs and their edge bits in the WRAM layout and the cycle budget.

---

### F11 — major — Several spikes can "pass" without settling their risk

**Concerns:** 10-risks-spikes.md:32–52.

**Evidence and fixes**, spike by spike:
- **S1** [V 10:32; I].
  - PASS is "≤ 1,500 M-cycles at 24 trails", but R1 names "shmup with 8+8+4 pool slots". With one main trail per actor plus each handler as a trail (06:44, 06:48), the shmup scene has roughly 50–80 trails.
  - "Hand-write … the RGBDS output as the compiler would emit it" lets a human optimize.
  - *Fix:* measure at the shmup's real trail count, and emit only from a frozen pattern table.
- **S3** [I]. "B ≥ 128 bytes from (a) alone" will almost certainly pass. VBlank is 1,140 M-cycles [V Pan Docs], DMA takes 160, and an unrolled copy runs a few M-cycles per byte, so B lands in the hundreds. Meanwhile the real risks go unmeasured: atomicity (F1), interrupt interplay and per-line cost (F8), and cut timing (F7).
  - *Fix:* add PASS/FAIL for each of those.
- **S4.** Already failed under its own threshold (F4).
- **S6** [V 10:42].
  - The "keyword errors … after the first check" criterion needs a working `ldh check` with effect inference, which is most of a front end. The spike order doesn't say S6 depends on that.
  - One game per model is one sample.
  - *Fix:* state the dependency, or run the diagnostics Wizard-of-Oz (a human renders them from the catalog) and say so. Use at least two games per model.
- **S7 versus R7** [V 10:17, 10:44]. R7's evidence is "≤ 40% of a frame" for kernel calls; S7's PASS is "worst tick ≤ 60%". Say which governs, and include the scheduler, collisions, OAM build, streaming prep and the raster ISR in S7's tick.
- **S9** [V 10:48; gbcli `Op` enum, request.rs:48–81]. gbcli has no two-machine or serial op today. The fallback ("the interpreter's pairing plus a single-ROM echo test") tests the model against itself.
  - *Fix:* either gbcli gains a linked pair (a gbcli leaf, filed before S9), or S9 is marked blocked and link is out of edition 1 (F13).
- **S10** [V 10:50]. "Preferred over a placeholder box" is a near-certain pass. Compare against a stock sprite as primary, which the spike already names as a second comparison.
- **Missing: an end-to-end spike.** Every spike hand-writes a piece. The riskiest integration (LIR → asm → `gbcli build` → oracle trace reads at tick boundaries) is never run whole before implementation.
  - *Fix:* add S0, one 20-line program through a throwaway lowering of 5–10 ops, built and oracled, once S1 and S2 pick their conventions.

---

### F12 — major — The risk register is missing risks that ruling 5 needs evidence for

**Concerns:** 10-risks-spikes.md:9–26.

Ruling 5 says nothing is implemented "until every risk in the design's risk register has evidence". A risk missing from the register is a risk that implementation starts without. These are missing:

1. **Display atomicity and tearing** (F1). The oracle can't detect it.
2. **Interrupt interplay**: VBlank length versus splits, per-line ISR cost, band-fill cost, bank-switch races (F8).
3. **Cut pacing and tick accounting with the LCD off** (F7).
4. **The oracle's blind spot for lowering bugs, and the dual-implemented runtime** (F9).
5. **Link lockstep.** S9 exists, but no R-number does (F13).
6. **gbcli capability dependencies** [V gbcli request.rs:48–81].
   - The design assumes ops that don't exist: a `version` op (07:88), a two-machine link, and an `assets` op (09:33, acknowledged as R12).
   - Things that do exist: `measure`, `checkpoint`/`restore`, `power_cycle`, `sym` and `equiv`.
7. **Build scope.** Fourteen crates (07:9–23) plus a type checker with effect inference, Céu lowering, a backend, an asm runtime and its Rust model, a formatter, a fixer with editions, lints, an oracle, fuzz, assets with a PNG codec, and `asm` with `model`. Nothing assesses whether edition 1 is buildable, or which slice proves the language first (F14).

**Recommendation.** Add R17–R23 for these, each with a spike or an explicit "accepted, because…".

---

### F13 — major — Link play is specified at the level of a wish

**Concerns:** 04-semantics.md:77–79; 05-runtime-kernels.md:33; spec T6.

**Evidence** [V where cited; I otherwise]:
- **Protocol.** "The master clocks one byte per tick in phase 1 and retries until the ack byte matches" (05:33). An ack is a second exchanged byte, so the protocol carries framing beyond the language's "one byte each way". The protocol isn't written down.
- **Roles.** Who is master is unspecified: both units run the same ROM, and "the first unit to press Start" (specs.md:319) needs a role handshake.
- **Stalls.**
  - `suspend others` (pause) freezes the link handler; L-LINK-NOT-FIRST asks only for declaration order.
  - A `cut` stops ticks.
  - With lockstep, either one stalls the other unit indefinitely. Nothing in the design says that a link game must not pause, or how pause propagates.
- **Testing.** `ldh test` has no two-unit form (07:81). T6 ("both units' records of the gap columns agree") can't be a `test` block, and S4 requires every acceptance behavior to be one (10:38).
- **Static check.** D-LINK-TWICE as a static check across handlers, scripts and scene changes is undecidable in general. Say it is conservative, or make it a run-time check in the interpreter.

**Recommendation.**
- Ask Ben whether link belongs in edition 1, given gbcli can't yet run two machines.
- If yes, write the wire protocol (roles, framing, retry, timeout) as a runtime spec, add a `link` test form (`test T6 linked { unit 1 { … } unit 2 { … } }`), and file the gbcli leaf.

---

### F14 — major — Scope: over-designed for edition 1 where it is cheap to defer, and under-designed where it is load-bearing

**Over-designed for a first edition** [V for locations; I for the judgment]. These can each be backlogged with an un-park trigger:
- editions and `fix --edition` migrations (08:85);
- the `ldh undo` event log (07:62);
- `fuzz` (07:53);
- `.pix` authoring with a hand-written PNG codec (09:13, Q3);
- `asm` `cycles <=` verification (06:91);
- `both` builds;
- L-SATURATE-SCORE and similar style lints;
- `ldh measure` reconciliation, at least until S5.

**Under-designed and load-bearing:**
- F1, F2, F5, F6, F7, F8 and F13.
- Menu rendering: what a `targets` menu shows for each entry, and where the cursor sits. The RPG's foes aren't actors, so `targets` (04:75) doesn't apply to them at all.
- `disabled [...]` semantics: indices, labels or booleans.
- Map-legend spawn activation (02:40's `on IDENT` has no semantics). Scroller X4's "squashed never respawns, distance-removed does" needs per-spawn-point state, which nothing declares.
- Map-edit persistence across scenes. The edit log lives in the scene union (06:59), so a door opened in a room scene is lost on `goto` and back, which spec A4 forbids.

**Recommendation.** Write an edition-1 cut: the smallest language plus toolchain that runs Pong, Sokoban and the platformer end to end through the oracle. Grow to the other six games by spikes, not by design pages.

---

### F15 — minor — `D-ROM-INTO-RAM` contradicts value-type records and blocks the RPG's most natural line

**Concerns:** 03-types.md:26 vs :75; 08-diagnostics.md:49.

[V] Records are "copied on assignment" (03:26), yet "a ROM value can't be assigned into RAM" (03:75). `foe.stats = foes[kind]`, which initializes a battle enemy from the table, is forbidden, and the remedy is copying field by field. The cited strains (shmup/strain.md:69, topdown/strain.md:81 [V]) were about *aliasing*, which value semantics already solves.

**Recommendation.** Allow ROM→RAM record copy as a copy. Keep only the rule that ROM is never written.

### F16 — minor — Actor references: the non-optional type reads as `none`, `K.field` rejects the flagship example, and generations wrap

[V] 03:33 says a non-optional `Kind` reference stored across ticks "reads as `none`", which breaks the type.

[V] 02:145 allows `K.field` only for a kind "spawned outside a loop", yet the Pong example spawns `Ball` inside `loop` (01:68) and reads `Ball.pos.y` (01:41). The flagship program fails its own singleton check. What `K.field` reads when zero instances are live is undefined.

[I] An 8-bit generation counter wraps after 256 reuses of a slot (ABA). That is harmless for the oracle but a latent game bug.

**Recommendation.**
- Make `Kind` legal only for locals not live across a wait and for parameters; stored or held references are `Kind?`.
- Define the singleton rule as "at most one live" by flow, with a defined zero-live behavior.
- Document the generation wrap.

### F17 — minor — Learnability: the surface diverges from TypeScript and Rust where the meaning is the same, against ruling 1

[V] Ruling 1 asks for familiar syntax "wherever the meaning matches". The design keeps Tick's `and`/`or`/`not` and a Python-order conditional (02:111). The reason given, that `? :` collides with `T?`, is weak: TypeScript has both.

[I] Agents trained on TS and Rust will emit `&&`, `||`, `!` and `c ? a : b` constantly, and a Rust-trained agent will write `fn` for everything (R9).

**Recommendation.**
- Adopt Rust's `if c { a } else { b }` as the expression form, which is consistent with braces.
- Either accept `&&`/`||`/`!` or make them a `fixable` diagnostic.
- Make D-FN-IMPURE `fixable` (fn → proc) when the callable is used only in statement position.
- Count these in S6.

### F18 — minor — The Pong example isn't game 1, and says it is

[V] 01:91: "That is the whole of game 1." Against specs.md:22–54, the example differs in these ways:
- paddles 8×16, not 8×24;
- CPU paddle speed 1.5, not 1, with no 4-px dead zone;
- no rally-hit speed-up (P5);
- first to 7, not 5;
- no Result screen;
- the serve doesn't go toward the last loser (P6);
- velocity is fractional, where the spec requires integers.

It is the most-read code in the design and the primer's likely seed.

**Recommendation.** Write the real game 1, make it pass F4's parse check, and keep its size claim honest.

### F19 — minor — `ldh test --on rom` can't run test statements that call game code; power-cycle and two-unit tests are missing

[V] The R4 test (07:74–78) calls `save(0)` and `restore(0)` inside a test and assigns a `var` directly, while 07:81 lists `set x = e` as the assignment form. On the ROM, gbcli can poke memory but can't invoke `save`.

[V] R4 needs a power cycle, and gbcli has a `power_cycle` op (request.rs:79), but there is no test statement for it.

**Recommendation.** Restrict `--on rom` tests to input, `set` (poke), `tick`, `power_cycle` and `expect`. Make game-code calls interpreter-only and say so.

### F20 — minor — CLI inconsistencies against the house guide

- [V] Verbs used but missing from the verb table: `ldh undo` (07:62), `ldh assets show/export/import` (09:13, :79), `ldh schema tables` (04:55; the schema topics at 07:38 lack `tables`), `ldh measure --asm` (06:91), `ldh test std` (05:61, where the target isn't a path).
- [V] `play` returns 5 ("environment") for a deferred verb (07:54). It should be absent, or usage error 2.
- [V] It is unstated whether a *warning* makes `check` exit 1. If W-INEXACT-LITERAL does, `ldh check . && ldh test .` breaks on `0.1`.
- [V cli-design ▸ Reads carry a revision] The guide says "Scope the token as narrowly as the data allows". The design's `rev` hashes all inputs (07:60), so an agent fixing two files in sequence fails its second `--rev`. Make it per file.
- [I] Name gbcli's `KeyEvent`/`parse_keys` as the parser for `--keys`, so the key grammar can't fork.

### F21 — minor — Diagnostic codes are already unstable

[V]
- Part 3 and part 5 use `W-` codes: W-INEXACT-LITERAL, W-INDEX-UNCHECKED, W-TEXT-OVERFLOWS, W-OAM-OVERSUBSCRIBED, W-INFERRED-SIGNED, W-RAW-REGISTER, W-SHIFT-SIGNED-DIVIDE.
- The catalog in part 8 spells three of them `D-… (warning)` and omits the rest.
- D-ASSET-MISSING, D-ASSET-FRAME-COUNT (09:52–53) and D-ORDER (08:92) aren't in the catalog.
- D-MATCH-NOT-EXHAUSTIVE's fix inserts "todo bodies" (08:35), but `todo` isn't a construct.

**Recommendation.** One prefix scheme by severity, the catalog as the single source, and a test that greps the design and the code for codes not in the catalog.

### F22 — minor — Text placement doesn't solve "text over a scrolling background"

[V] The findings listed "text over a scrolling background" as a missing service (findings.md:72). The design answers that text goes to the HUD or window by default (04:62).

[I] In the shmup (top HUD of one row, scrolling stars), `text "PAUSE" at (8, 8)` has no defined target. The window is turned off below the split (05:21), and row 8 isn't in the HUD.

**Recommendation.** Define an overlay rule: a text region shown through a second window segment, using the window's row-counter behavior [V Pan Docs ▸ Window], or an explicit `text … on bg` with a camera-relative row. Make the lint point at it.

### F23 — minor — DMG-first conflicts with a reference game

[V] Spec 4 requires "the same ROM runs on both" (specs.md:157) and A6. Open question 6 recommends `both` builds only in edition 1.1, and S4 requires every acceptance behavior to be expressible.

**Recommendation.** Ask Ben: scope A6 out of edition 1, or bring `both` in.

### F24 — minor — Unverifiable evidence base

[V] The design cites a "mistake inventory" ("54 concrete mistakes", design:7; "inventory items 5–11", 04:22; "inventory: sokoban/T:49", 02:143) that exists in no file in the repo. The file:line citations I spot-checked mostly hold (34 checked; rpg/S:45 is about rendering state rather than a shared cursor, a loose fit).

**Recommendation.** Commit the inventory under `project/bakeoff/notes/`, or drop the count.

### Nits

- **N1.** "Over 2 MB" is D-ROM-OVERFLOW (06:68), but MBC5 maps 8 MiB [V Pan Docs ▸ MBC5].
- **N2.** OAM order is stated two ways: "pool declaration order then slot order" (04:64) versus "the scene's single actors first" (05:15).
- **N3.** `target()` is "a constant per build" yet a `both` build selects at boot (04:98).
- **N4.** `let x = 0; x -= 1` infers `i8` (03:65), which is odd under a wrapping policy where `u8` minus 1 is well defined.
- **N5.** 04:99 says `finally` blocks run "in the old scene's last tick" on `goto`, but 04 §3 says `goto` aborts at once. Say whether `finally` code may itself `goto` or `emit`.
- **N6.** 06:53 marks HRAM 127 B and WRAM 8 KB as [R] "to confirm in S1". Both are standard Pan Docs memory-map figures and need no spike; mark them verified.

## Worked sketches against the reference games

These are where the strain claims come from.

**RPG battle round** (from round3/battle.tick:45–60):
- The member loop is a `while` with a no-wait path → D-LOOP-WITHOUT-WAIT (F5).
- `choose` returns `Action` or `none`, but optional values are forbidden (03:32). It needs a `Back` variant.
- `Fight(target: Foe)` copies a record (F2).
- `hurt` underflows `u8` (F3).
- `living(foes)` and `living(party) + living(foes)` build arrays dynamically, which is impossible here. It needs `for f in foes if f.hp > 0`, or a fixed `Fighter[5]` filled by a proc.
- `menu targets` can't target background-tile enemies (F14).

Everything else maps cleanly: nested menus as control flow, `Choice`, templates with table-row names, `race { wait 40 } with { wait press a }` for message holds, `saved` vars. The sequence half of the language is genuinely good here.

**Falling blocks with link:**
- DAS needs F6's ordering answer.
- The line-clear flash is a natural `repeat 3 { … wait 4 … }` in the scene script, but every tick must still call `link` from a first-declared `every frame` handler. Pausing freezes that handler and stalls the peer (F13).
- The clear's ~170 writes need F1's back buffer.
- Collision reads need F1's WRAM shadow.
- The bag's `rng` stream works, once `rng` is in the grammar (F4).
- T6 can't be a `test` block (F13).

**Scroller with streaming and cuts:**
- Column streaming via the edit log is sound in outline. The per-column log scan costs about 64 × ~20 M-cycles [I], once per ~5 ticks at 1.5 px/f, which is fine.
- X4's spawn activation and persistence have no semantics (F14).
- Respawn `await cut fade 16 { … }` doesn't parse (F4), and its tick count is undefined (F7).
- The lift ride via `platformer.ride` is fine, but every kernel `State` write is lost (F2).

**Shmup boss:**
- Phase change as `race { loop { wait 60; fire() } } with { wait until hp <= 15 }` reads exactly like the spec; this is the design at its best.
- The hit-flash handler that `yield`s drops hits during the flash (L-HANDLER-WAITS catches it). The fix is a flash counter.
- The entry `-32 + 56 * age / 120` overflows `u8` silently (F3).
- 32×32 is 8 objects in 8×16 mode, and the total of about 34 fits 40 [I].
- Pause via `on press start { suspend others { wait press start } }` satisfies H8.
- "PAUSE" text has no home (F22).
- Roughly 50+ collision pairs per tick at 24-bit is S7's real question (F10).

## Verdict

**Not ready for spikes as written; ready after one focused revision.** The model is right: waiting scripts, Céu lowering, three callables, kernels in the language, and the gbcli seam. But two blockers (F1, F2) and the arithmetic and grammar contradictions (F3, F4) mean the spikes would currently measure an inconsistent design, and several of them can pass without settling their risk (F11). The revision is mostly writing down physical mechanisms and making the documents agree, not rethinking the language.

**The three changes I'd insist on before any spike runs:**
1. **Specify the display and timing physics.** Atomic commits with a named back buffer and WRAM shadows (F1), cut pacing and tick accounting (F7), and an interrupt plan with per-line costs in the tick budget (F8). Add each to S3's PASS/FAIL and to the risk register.
2. **Make the data model and arithmetic consistent.** In-place mutation of records via explicit `inout` parameters (F2), one rounding and result-type rule stated once (F3), bounded loops in procs (F5), the full intra-tick order (F6), and a grammar that parses every example in the design (F4).
3. **Rewrite the spikes so they can fail.** Real trail counts and a frozen pattern table for S1/S7, decisive S3 criteria, a new S4 criterion, S6's dependency stated, S9 tied to a gbcli two-machine leaf or descoped, a new end-to-end S0, and R17–R23 added (F11, F12).

## For Ben to decide

1. **The oracle's interpreter: LIR or source?** Ruling 3 says source; the design runs LIR, which blinds the oracle to lowering bugs (F9). Options: accept and add a small AST reference evaluator for differential tests; or run the interpreter on the typed AST as ruled.
2. **How much runtime is written twice?** Recommend: only the hardware layer in asm+Rust; menu, dialog, fades, flicker and streaming logic in LoadHigh `std` (F9).
3. **Edition-1 scope.** Approve a cut along F14: defer editions, undo, fuzz, `.pix` and the PNG codec, `cycles` checking and `both` builds; prove Pong, Sokoban and the platformer end to end first.
4. **Link in edition 1?** gbcli can't yet run two linked machines (F13).
5. **`both` builds and spec A6** (F23).
6. **Surface familiarity:** `&&`/`||`/`!` and the conditional-expression form (F17).
7. **Mutation syntax** for F2 (`inout` / `&mut` / other). It is architectural and touches every kernel signature.
