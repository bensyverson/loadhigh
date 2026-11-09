# LoadHigh LIR → SM83 pattern table (frozen for S1, S0, S7)

> **Errata 1 (2026-11-07).** Rows **C8, C9, C10 and C11** as first frozen (SHA-256 `826be57b2069884d66473604692a8b8b4b7f72dc4441d02fa0b9c998693b88d1`) applied `xor $80` to the high byte *between* `sbc`s; `xor` clears carry, so the borrow from the lower bytes was lost and `x < imm` was wrong whenever they borrowed. Found by S1 while lowering (finding ▸ D1); only S1 had lowered from the table. The rows now bias the high byte into `B` before the chain: C8 14 M (was 10), C9 and C10 20 M (were 14), C11 + 9 for the high byte's preparation. No other row and no §9 count changed.

> **Errata 2 (2026-11-07): the compiled walk and `rand`.** As frozen under SHA-256 `79e5e674ed578912a3382ca6af22437fd2de7505bf25716010366b5af92057c0`, §8 and §9 held a runtime walk (`SchedWalk`) over one 4-byte trail record per trail, resume first, ended by a `$FF` sentinel. S1 measured it at 498 M-cycles at 11 trails and 2,933 at 64, against limits of 400 and 1,500. 06 ▸ Lowering waits (Trails, Resume and Handlers, Revision 3; [recommendation](../project/2026-11-07-rec-scheduler-walk.md), agreed by an independent breaker) replaces it with a walk the compiler emits per scene and per kind. Changed: **§8** the slot layout's `T` row (R 2 bytes, T 4 bytes, D none; no sentinel), the trail record (three shapes D, R, T; T's timer first), the scene owner record's wording, and the idle-trail table (a shape column); **§9** rewritten as the shapes **CW_D**, **CW_R** and **CW_T**, the slot forms **CW_SLOT** (unrolled) and **CW_POOL** (looped), the suspension test **CW_SUSP** with its second walk and guard, all with `spikes/s1/include/cw.inc`'s measured costs; **retired** with a marked note at §9's end: `SchedWalk` and its per-trail costs, its per-pool slot loop (whose "+1 on a page crossing" is 0), and the per-pool `wSuspend` test (stated as 7 M; it is 8). Rows: **T6** (the timer is stored first, at `t`; T records only), **T7** and **T10** (the store goes to the resume's offset, `t + 2` in a T record; T10 in a D handler is `ret`), **T11** (D handlers; `every N` re-arms its timer), **T12** (12 per extra branch, was 18: a null T record's timer is 0), **T13** (a T loser zeroes its timer too, 12), **K8** (the idle test is only for waiting handlers), and §10's phase-4 entry. **K12**: the frozen row named a Galois LFSR (taps $B400) with a multiply-shift range at 6 + 38 + 30; that was S1's lowering bug (S1 finding ▸ Erratum after S2's Pong comparison), and the cost never held. It is now 04 §6's xorshift16 (7, 9, 8), seed 1, `lo + next() mod count`, as in `spikes/s1/include/rt.inc`'s `Rand0` and `Range`, at the measured 116 + 236 = 352 M. No other row changed.

> **Errata 3 (2026-11-08): suspension.** As frozen under SHA-256 `ce0e0b694e3abd69a2f844d9a4c5ada04b3d302ed1f297e9f31308cec4f22fa4`, **T16** set `wSuspend` to the set's bit and cleared it at the body's end, so an inner suspension's end lifted an outer one, where 04 §5 unions nested suspensions; and §9 ▸ Suspension gave a pooled actor's `suspend others` no row, since its slot is not static (found by the fourth session's errata agent; 2026-11-07 handoff ▸ Open in the pattern table). Changed: **T16** (each suspend site has its own static bit, OR'd in and cleared alone, 7 + 7, was 6 + 6; a pooled `others` site records its owner in `wSuspOwner`, + 8; a site that can be active on several owners at once counts its activations, 13 + 9 or 15), and **§9** ▸ Suspension (the bit allocation, the second walk's block per issuing script, `wSuspOwner`, and the case where one site nests within itself) with two cost rows, **CW_SUSP owner** and **CW_SUSP**'s multi-byte form, and the **CW_SUSP guard** row's byte offset `+ i` (its cost unchanged). Every new figure is [I], counted per instruction from the SM83 timings as the other rows are; none is measured. The frozen 6 + 6 was row S6's store (`ld a, n` / `ld [nn], a`) each way, jumps not counted; the new 7 + 7 likewise leaves out T1. S7 lowered the frozen T16 (its Sokoban, `spikes/s7/include/soko.inc`, and platformer, `spikes/s7/rom/plat/main.asm`, each have one scene-level `suspend others`): one site cannot nest, so the union changes nothing it observes, and the new form costs 1 M more each way, outside the per-tick walk. Still without a row, and reported as an open design question, not a table defect: two owners whose `suspend others` are active at once (§9 ▸ Suspension). No other row changed.

> **Errata 4 (2026-11-09): R13's order rulings.** As frozen under SHA-256 `0714ba1c25a8b590fff607f38a7c601f6400b3a4fffb26803bd27b6aebc0600c`, the compiled walk resumed a `wait N` entered through an `emit` from an owner earlier in the walk at t + N − 1, and such a `yield` in t itself, against 04 §3 as ruled (rulings ▸ Fourteenth round 9; S2 measured it, `rom/ev_cw`, 9 field-ticks); there was no row for `for` over a pool, so ruling 9's "skips a slot killed earlier in the same tick" had no lowering, and S7's protocol walks used CW_POOL's slot test, which visits such a slot; the walk ran a kill-pending slot's turn, and the rest of a slot's walk after its own `kill`, against rulings ▸ Fifteenth round 1; a suspension took effect from the next tick's CW_SUSP, against Fifteenth round 2 (at the statement); and neither a second `others` issuer in one tick (Fourteenth round 3) nor a `cut` beside one (Fifteenth round 3) had a row. Changed: **K8** gains the **K8 raise** (after an entry into a record ahead of the emitter, the timer + 1 when the entry left its resume set, a yield's 0 becoming 2; static but between two slots of one pooled kind, where it is a slot-base compare), measured; **§8** (a handler that an `emit` can enter ahead of the walk and that can yield is a **T** record, not R; a trail that can park at a suspend or cut site has a record) and **T7**'s note to match; new row **F1** (`for k in pool`, `any`, `all`: the slot test `dec a` / `cp $3F` / `jr nc` skips free, reserved and kill-pending slots alike), measured; **§9**'s **CW_SLOT** and **CW_POOL** take F1's test (live unchanged at 20 and 35; free 11, was 9, and 19, was 17; reserved unchanged; kill-pending now skipped at 11 and 19), and new **CW_KILL** after a trail that can kill its own slot (6 alive, 9 killed), measured; **K4**'s note; **T16** (the park test at a site an entry can reach while another script's `others` or cut bit is set), **T17** (a cut is an issuer: its own static bit, set at the statement, cleared at the start of tick T + 2N's phase 3), and **§9 ▸ Suspension** (the first walk's guard after each trail and kind holding an `others` or cut site, so the freeze starts at the statement; the two-issuer and cut rules; the paragraph *No row: two `others` issuers at once* replaced; a new open question, *No row: when a suspension's end takes effect*), with a new [I] row, **CW_SUSP at the statement**. `spikes/s1/include/cw.inc` carries the new shapes (CW_SLOT, CW_POOL, CW_KILL, FOR_INIT/FOR_TEST/FOR_STEP, EMIT_RAISE). Measured: `python3 -B -I spikes/s2/r13_cost.py WORKDIR` (8 spans, each equal to its count); agreement: `python3 -B -I spikes/s2/run_all.py WORKDIR` (exit 0), where ROMs lowered from these rows (`spikes/s2/include/r13.inc`) agree with S2's interpreter on r13-wait, r13-for and r13-walk with 0 divergences, and the same programs lowered from Errata 3's rows diverge (3, 2 and 5 field-ticks; CW_KILL left out, 3). S1's measured walk figures (cw11, cw64, cw64p, cw64l) hold, since every slot in them is live. No other row changed.

> **Errata 5 (2026-11-09): the Nineteenth round.** As frozen under SHA-256 `9e2444c057b1141f44a12a65c7d5bc820bd5309deba8e06091e8d415f30a0d48` (Errata 4), the second walk held only the issuing scripts' blocks, so a suspension that ended in the issuer's turn left every later trail frozen until the next tick, against rulings ▸ Nineteenth round 1 (the end at the statement); K8 entered a handler on its idle test alone, so the issuer's body could emit into a frozen owner, against Nineteenth 2; K8 and phase 4 entered a slot by K6's liveness test, which passes a kill-pending slot, against Nineteenth 3; and an entry that left a `wait press` got no raise, so a record ahead of the emitter tested the very press that entered it, against Nineteenth 4. Changed: **§9 ▸ Suspension** (*the second walk*: every trail of the first, each run of trails a suspension can freeze under a CW_SUSP guard tested at its turn; a pooled `others` issuer's script in every slot of its kind behind the new **CW_SUSP owner test**, which replaces Errata 3's **CW_SUSP owner** row; the first walk's test after a trail that can reach a site through an `emit` jumps into the second walk at the same point; *No row: when a suspension's end takes effect* replaced by the rule; the *Two issuers* paragraph's park test retired), the **CW_SUSP guard** and **CW_SUSP at the statement** rows (costs unchanged, now measured); **K8** gains the **freeze test** before each entry where a suspension can be active and the **slot test** (F1's) before each entry into an actor's handler, measured; **K8 raise** takes a `wait press` by the yield's branch, measured, with an [I] label test where an entry can leave either a `wait until` or a `yield`/`wait press`; **§8** (a handler that an `emit` can enter ahead and that can reach `wait press` is a **T** record; the park-test record rule retired; the 65,534 bound ruled, Nineteenth 5); **T9**'s note; **T16** and **T17** (the park test retired: Nineteenth 2 leaves it nothing to catch, as open question 11 predicted); **K4**'s note; and **§10**'s phase 4 (F1's slot test before each side's entry, so a pair with a slot killed this tick fires no further side). `spikes/s1/include/cw.inc` carries the new shapes (SUSP_GUARD, EMIT_FREEZE, EMIT_SLOT; no existing macro's code changed). Measured: `python3 -B -I spikes/s2/r19_cost.py WORKDIR` (11 spans, each equal to its count); agreement: `python3 -B -I spikes/s2/run_all.py WORKDIR` (exit 0), where ROMs lowered from these rows (`spikes/s2/include/r19.inc`) agree with S2's interpreter on r19-susp, r19-kill and r19-press with 0 divergences, and the same programs lowered from Errata 4's rows diverge (45, 13 and 19 field-ticks; Errata 5's walks with K8's freeze test left out, 15). The rows marked [I] below (the CW_SUSP owner test, the raise's label test, the emit-reached jump) are counted, not built. S1's measured walk figures hold, since none of their ROMs has a suspend site or an emit. No other row changed.

> **Errata 6 (2026-11-09): a raised record frozen in its tick, and the Twenty-second round.** As frozen under SHA-256 `0b2bc1019e637e2987c0abd11883b55f9f7c3a7901fee8eb1524d5271833a78d` (Errata 5), K8 raise added one count that CW_T takes back at the record's turn in the entering tick, and nothing took it back when that turn was frozen: a suspension reached later in the tick, ahead of the record (by the emitter's own trail after the emit, by a handler that a later entry of the same emit enters, or by a trail between them), made the first walk's test at the statement skip to the end, or a CW_SUSP guard skip the record, so the raise stood and the wait ended a tick late: a `yield` at t + 2, a `wait N` at t + N + 1, a `wait press` tested from t + 2. That is against 04 §3 (the entering tick's turn "neither counts the wait nor resumes it") and 04 §5 (a frozen trail neither runs nor counts its timer), by which freezing that uncounted turn changes nothing; found by the independent review of f27ec7f, where S2's interpreter had the same defect for `yield` and `wait N` (fixed with this) and diverged from the table for `wait press`. Also, rulings ▸ Twenty-second round 2 and 3 (open questions 15 and 16): phase 4 entered `on hit` handlers with no freeze test, so a `suspend others` reached in an `on hit` did not freeze the later entries of that tick; and K6 read a kill-pending slot as alive. (Twenty-second round 1, that an emitting trail finishes its turn, was already Errata 5's lowering; §9's text now cites it.) Changed: **K8 raise** gains the **raise list** (in a scene with a suspend site, each raise notes its record's timer address in `wRaised`, `cw.inc`'s EMIT_RAISE_L / RAISE_NOTE, + 19, measured; emptied at the top of phase 3, RAISE_CLEAR, 5); the **CW_SUSP guard** over a run holding a record K8 raise can reach takes this tick's raises in the run back on its skip path (RAISE_UNDO_TEST, RAISE_UNDO, RaiseUndo; 8 with the list empty, by count; measured with three); **CW_SUSP at the statement** jumps into the second walk at the same point, Errata 5's emit-reached form, wherever such a record lies later in the walk, so a frozen record is skipped only by a guard (phase 3's form measured, 9 and 10); §9's *At the statement* and timers paragraphs; **§10**'s phase 4 (each `on hit` entry that a suspension can freeze passes K8's freeze test, EMIT_FREEZE, at each entry); and **K6** (F1's slot test, 9 alive, 10 not, the same cost [I]). `spikes/s1/include/cw.inc` carries the new shapes (EMIT_RAISE_L, RAISE_NOTE, RAISE_CLEAR, RAISE_UNDO_TEST, RAISE_UNDO, RAISE_UNDO_ROUTINE; no existing macro's code changed). Measured: `python3 -B -I spikes/s2/r19_cost.py WORKDIR` (16 spans, each equal to its count, 5 of them new); agreement: `python3 -B -I spikes/s2/run_all.py WORKDIR` (exit 0), where `rom/r19_freeze`, lowered from these rows, agrees with S2's interpreter on r19-freeze (a record an `emit` enters ahead and the emitter then freezes, for a `yield`, a `wait 2` and a `wait press b`) with 0 divergences, and `rom/r19_freeze_e5`, the same program lowered from Errata 5's rows, diverges (18 field-ticks). Phase 4's freeze test is lowered in S7's platformer (`spikes/s7/rom/plat/main.asm`, re-lowered from these rows with Errata 4's and 5's suspension rows, leaf HwXQiq), which `python3 -B -I spikes/s2/plat_oracle.py WORKDIR` compares with the interpreter; K6's new test is counted, not built. S1's measured walk figures hold, since none of their ROMs has a suspend site or an emit. No other row changed.

Written for spike S1 (job leaf `4UqWgo`) before any lowering, from [06 ▸ LIR, Trails, Data layout](../project/design/06-compilation.md). S1, S0 and S7 hand-lower **only** from this table: a construct with no row here is a table defect, reported as a deviation, never lowered by hand-tuning. Cycle counts are M-cycles (1 M = 4 dots), from the SM83 instruction timings [V Pan Docs ▸ CPU Instruction Set]; where a pattern branches, `t/n` is taken/not taken and the row gives both paths. Counts are per pattern as written; nothing is peephole-merged across rows.

## 1. Conventions

- **`DE` = the current owner's record base** (an actor's slot, or the scene's owner record), for the whole of a block. Every block, proc and `fn` preserves `DE` (callee-saved); a call that needs another owner's base saves `DE` with `push de`/`pop de` (7) around it. `A`, `BC`, `HL` are scratch and die at every op boundary unless a row says it leaves a result there.
- **Values are typed slots** (06 ▸ LIR); the classes an operand can be:

  | class | where | address form |
  |---|---|---|
  | `imm` | a constant | in the instruction |
  | `var` | a program `var` or scene-union global, absolute WRAM | `[nn]` |
  | `fld` | a field of the current owner, at static offset `k` from `DE` | `DE + k` |
  | `loc` | a frame local of the current script (the frame is inside the owner record, so it is addressed exactly like `fld`) | `DE + k` |
  | `tmp` | an expression temporary, never live across a wait or a call: HRAM `hT0`…`hT7` | `[$FF00+n]` |
  | `ref.f` | field `f` of another owner through a reference already resolved to an address in `HL` (§5) | `HL + k` |
  | `rarg` | an `inout`/actor parameter: a `loc` holding a 2-byte address | load it, then `ref.f` |

- **Widths.** `u8 i8 bool` 1 byte; `u16 i16 fx` 2 bytes little-endian; `px` 3 bytes little-endian (`frac, lo, hi`: signed 16.8). `bool` is 0 or 1. Multi-byte values never straddle a page inside a record (§7), so a record field's bytes are reached with `inc l`.
- **Flags out.** A comparison row leaves its result in the carry/zero flags *and* nowhere else; `If` consumes it directly when it immediately follows (the `If` row says which flag). When a comparison's result is stored, the `cmp→bool` row materializes it.

## 2. Addressing prologues (shared by every row)

| id | operand | code | M |
|---|---|---|---|
| A1 | `fld`/`loc` at `k` → `HL` | `ld h, d` / `ld a, e` / `add k` / `ld l, a` | 5 |
| A2 | next byte of the same multi-byte field | `inc l` | 1 |
| A3 | `var` → `HL` (for read-modify-write) | `ld hl, nn` | 3 |
| A4 | `ref.f` at `k`, `HL` = record base | `ld a, l` / `add k` / `ld l, a` | 4 |

## 3. Load and Store (`A` holds a 1-byte value, `BC` a 2-byte one, low in `C`; `px` moves byte by byte)

| id | op, class, width | code | M |
|---|---|---|---|
| L1 | Load `imm` u8 → A | `ld a, n` | 2 |
| L2 | Load `var` u8 → A | `ld a, [nn]` | 4 |
| L3 | Load `fld`/`loc` u8 → A | A1 + `ld a, [hl]` | 7 |
| L4 | Load `tmp` u8 → A | `ldh a, [n]` | 3 |
| L5 | Load `ref.f` u8 → A | A4 + `ld a, [hl]` | 6 |
| S1 | Store A → `var` u8 | `ld [nn], a` | 4 |
| S2 | Store A → `fld`/`loc` u8 | `ld c, a` + A1 + `ld [hl], c` | 8 |
| S3 | Store A → `tmp` u8 | `ldh [n], a` | 3 |
| S4 | Store A → `ref.f` u8 | `ld c, a` + A4 + `ld [hl], c` | 7 |
| S5 | Store `imm` → `fld`/`loc` u8 | A1 + `ld [hl], n` | 8 |
| S6 | Store `imm` → `var` u8 | `ld a, n` / `ld [nn], a` | 6 |
| L6 | Load 2-byte `var` → BC | `ld a, [nn]` / `ld c, a` / `ld a, [nn+1]` / `ld b, a` | 10 |
| L7 | Load 2-byte `fld`/`loc` → BC | A1 + `ld c, [hl]` / A2 / `ld b, [hl]` | 10 |
| S7 | Store BC → 2-byte `fld`/`loc` | A1 + `ld [hl], c` / A2 / `ld [hl], b` | 10 |
| S8 | Store BC → 2-byte `var` | `ld a, c` / `ld [nn], a` / `ld a, b` / `ld [nn+1], a` | 10 |
| M1 | Copy `px` (3 bytes) any → any | per byte: source load row + destination store row, `tmp` between when both need `HL` | Σ rows |

Bit-exactness: a load never sign-extends; widening is a `Cast` row.

## 4. Arithmetic and logic (`Bin`, `Un`), 1-byte, second operand class `imm`/`var`/`tmp` (`fld`/`loc`/`ref.f` second operands are first loaded to a `tmp` with L3/L5 + S3)

| id | op | code (first operand already in A) | M |
|---|---|---|---|
| B1 | add/sub/and/or/xor u8·i8 with `imm` | `add n` (`sub`, `and`, `or`, `xor`) | 2 |
| B2 | same with `tmp` | `ld b, a` / `ldh a, [n]` / `ld c, a` / `ld a, b` / `add c` | 7 |
| B3 | same with `var` | `ld b, a` / `ld a, [nn]` / `ld c, a` / `ld a, b` / `add c` | 8 |
| B4 | `fld += imm` / `fld -= imm` in place, u8·i8 | A1 + `ld a, [hl]` / `add n` / `ld [hl], a` | 11 |
| B5 | `var += 1` u8 | `ld hl, nn` / `inc [hl]` | 6 |
| B6 | `fld += 1` u8 | A1 + `inc [hl]` | 8 |
| B7 | `x % 2^k`, `x & m` unsigned, `imm` | `and 2^k − 1` | 2 |
| B8 | `x % y`, `x / y` general (04 §6: truncating, sign of dividend) | operands to `hT0`,`hT1`; `call __divmod8s` (or `u`); quotient `hT2`, remainder `hT3` | 6 + routine (§10) |
| B9 | `u8 * u8 → u16` | operands to `hT0`,`hT1`; `call __mul8u` → BC | 6 + routine |
| U1 | neg i8 | `cpl` / `inc a` | 2 |
| U2 | not bool | `xor 1` | 2 |
| U3 | abs i8 | `bit 7, a` / `jr z, .p` / `cpl` / `inc a` / `.p:` | 5 t / 6 n |
| U4 | sign i8 → i8 (−1, 0, 1) | `and a` / `jr z, .z` / `bit 7, a` / `ld a, 1` / `jr z, .z` / `ld a, $FF` / `.z:` | 4 zero / 10 positive / 11 negative |

**16-bit and `px` arithmetic** (first operand's bytes in memory at `HL` from A1/A3/A4, low byte first; `imm` is a constant of the same type, already scaled: `1` as `px` is `$00,$01,$00`):

| id | op | code | M |
|---|---|---|---|
| W1 | `px += imm`, in place | `ld a, [hl]` / `add b0` / `ld [hl+], a` / `ld a, [hl]` / `adc b1` / `ld [hl+], a` / `ld a, [hl]` / `adc b2` / `ld [hl], a` (the last `[hl+]` is `[hl]`; record fields use `inc l` semantics, so `[hl+]` never carries across a page there) | 18 + prologue |
| W2 | `px −= imm`, in place | as W1 with `sub`/`sbc` | 18 + prologue |
| W3 | `px` `+`/`−` `px` into `tmp` (3 bytes `hT0..hT2`), both operands addressed | per byte: L-row + `add`/`adc` with the other's byte via `tmp`; written out as: load b of x → `ldh [hT4+b]`; then for b = 0..2: load y's byte b, `ld c, a`, `ldh a, [hT4+b]`, `adc c` (`add` at b = 0), `ldh [hT0+b], a` | 3 × (y load + 8) + x copy |
| W4 | `i8 → px` sign-extend into `tmp` (A = value) | `ldh [hT1], a` / `add a` / `sbc a` / `ldh [hT2], a` / `xor a` / `ldh [hT0], a` | 12 |
| W5 | `u8 → px` into `tmp` | `ldh [hT1], a` / `xor a` / `ldh [hT0], a` / `ldh [hT2], a` | 10 |
| W6 | `px → i16` (drop frac, 04 §6: floor) | the `lo, hi` bytes | 0 (addressing) |
| W7 | 16-bit `+= imm` in place | `ld a, [hl]` / `add lo` / `ld [hl+], a` / `ld a, [hl]` / `adc hi` / `ld [hl], a` | 12 + prologue |

## 5. Comparisons (`Bin(cmp)`), leaving flags

| id | op | code | M | flag for `If` |
|---|---|---|---|---|
| C1 | u8 `==`/`!=` `imm` | `cp n` | 2 | Z |
| C2 | u8 `<` `imm` (unsigned) | `cp n` | 2 | C |
| C3 | u8 `>=` `imm` | `cp n` | 2 | NC |
| C4 | u8 `<=` n, `>` n | `cp n+1` (`<=` → C; `>` → NC); n = 255 folds to true/false | 2 | C / NC |
| C5 | i8 `<`,`>=` `imm` (signed) | `xor $80` / `cp n ^ $80` | 4 | C / NC |
| C6 | i8 `<=`,`>` `imm` | `xor $80` / `cp (n+1) ^ $80` | 4 | C / NC |
| C7 | i8/u8 `==`/`<` `tmp` or `var` | `ld b, a` / load other (L4/L2) / `ld c, a` / `ld a, b` / (`xor $80` both for signed: + 4) / `cp c` | 7–8 (+4) | as C1–C3 |
| C8 | 16-bit signed `x < imm`, `x >= imm` (x's lo, hi at `HL`); both sides biased by `$8000`, the high byte biased **before** the chain so `xor` cannot clear the borrow | `inc l` / `ld a, [hl]` / `xor $80` / `ld b, a` / `dec l` / `ld a, [hl]` / `sub lo` / `ld a, b` / `sbc hi ^ $80` | 14 | C / NC |
| C9 | `px` signed `x < imm`, `x >= imm`, frac included (x at `HL`, frac byte) | `inc l` / `inc l` / `ld a, [hl]` / `xor $80` / `ld b, a` / `dec l` / `dec l` / `ld a, [hl+]` / `sub b0` / `ld a, [hl]` / `sbc b1` / `ld a, b` / `sbc b2 ^ $80` | 20 | C / NC |
| C10 | `px` `x <= imm`, `x > imm` | C9 against imm + 1 ulp (`$01` frac) | 20 | C (`<=`) / NC (`>`) |
| C11 | `px` `x < y`, `x >= y`, both addressed | x's 3 bytes to `hT4..hT6` (hi `xor $80`, before any subtraction); y's hi byte, `xor $80`, into `B` first (addressing + `ld a, [hl]` / `xor $80` / `ld b, a`); then b = 0: load y's byte 0, `ld c, a`, `ldh a, [hT4]`, `sub c`; b = 1: A2, load y's byte 1, `ld c, a`, `ldh a, [hT5]`, `sbc c`; b = 2: `ldh a, [hT6]` / `sbc b` | x copy + y-hi prep (9 from the frac byte) + 7 + 8 + 4 | C / NC |
| C12 | cmp → bool (materialize) | `ld a, 0` / `jr cc, .f` (inverted) / `inc a` / `.f:` | 6 t / 5 n | — |
| C13 | bool `&&`, `\|\|` | short-circuit `If` chains (no row of its own) | — | — |

## 6. Control terminators (`Term`)

| id | term | code | M |
|---|---|---|---|
| T1 | `Goto(b)` | `jr b` (`jp` if out of range; fall-through when `b` is next: 0) | 3 (4) |
| T2 | `If(v, b1, b2)` after a flag-setting row | `jr ncc, b2` (or `jp ncc`), fall into `b1` | 3 t / 2 n (4/3) |
| T3 | `If` on a stored bool `v` | load row + `and a` + T2 | load + 1 + T2 |
| T4 | `Switch(v, [(k, b)])` dense from 0 | `add a` / `ld l, a` / `ld h, 0` / `ld bc, tbl` / `add hl, bc` / `ld a, [hl+]` / `ld h, [hl]` / `ld l, a` / `jp hl` | 17 |
| T5 | `Return(v)` from `fn`/`proc` | value in A (1 B) or BC (2 B); `ret` | 4 |
| T6 | `WaitTicks(n, resume=b)` on a **T** record at `t` (§8; timer first. Errata 2: the stores were resume first) | A1 at `t` + `ld [hl], LOW(n)` / A2 / `ld [hl], HIGH(n)` / A2 / `ld [hl], HIGH(b)` / A2 / `ld [hl], LOW(b)` / `ret`; only a T trail can reach it (the lowering asserts the `waits` fact, 06 ▸ Trails) | 5 + 3+1+3+1+3+1+3 + 4 = 24 |
| T7 | `Yield(resume=b)` | A1 at the record's resume hi (`t` for R, `t + 2` for T) + `ld [hl], HIGH(b)` / A2 / `ld [hl], LOW(b)` / `ret`; a T record's timer is already 0 whenever its trail runs (Errata 2: was "as T6 with the timer stores omitted"). A handler that an `emit` can enter ahead of the emitter in the walk and that can yield is a T record (§8), so the emitter's K8 raise can make the yield's timer 2 (Errata 4) | 5 + 7 + 4 = 16 |
| T8 | `WaitUntil(c, resume=b)` | the resume label is `c`'s pure block `b_c`; T7 with `b = b_c`, then **falls into `b_c` at once** (04 §3: a true condition costs 0 ticks); `b_c` ends with `If(c, b, ret)`: `jr cc, b` / `ret` | T7 − 4 + cond + 3 (true) or + 2 + 4 (false) |
| T9 | `WaitEdge(button, resume=b)` (`wait press x`) | T7 to `b_e`, `ret`; `b_e`: `ldh a, [hPressed]` / `and MASK` / `ret z`, fall into `b`. Its edge is first tested at the trail's next turn, in a later tick (rulings ▸ Nineteenth round 4): in a handler that an `emit` can enter ahead of the emitter in the walk, the record is T (§8) and the K8 raise makes its timer 0 a 2, as for a yield, so the record's turn in the entering tick does not test the edge (Errata 5) | 16; b_e: 3+2+5/2 = 10 false, 7 true |
| T10 | end of a script (`End`) | A1 at the record's resume hi (`t` for R, `t + 2` for T) + `ld [hl], 0` / `ret` (resume hi = 0 is null; a T record's timer is already 0). In a D handler, which has no record: `ret` (Errata 2) | 12; D 4 |
| T11 | end of a handler body (Errata 2: D handlers and `every N` added) | a D handler (its body never waits; no record): `ret` (4). A waiting `every frame`, `on press`, `when` trigger: A1 at the resume hi + `ld [hl], HIGH(idle)` / A2 / `ld [hl], LOW(idle)` / `ret` (16); a waiting `on hit`/event: as T10 (12). `every N` (a T record, §8) re-arms its timer: a body that never waits, A1 at `t` + `ld [hl], LOW(N)` / A2 / `ld [hl], HIGH(N)` / `ret` (16, the resume stays its entry); a body that waits, T6 with (N, entry) (24) | 4 / 16 / 12; `every N` 16 / 24 |
| T12 | `Fork(par/race, [b1…bk], join)` | for each branch i ≥ 2 on its own record `t_i`, R or T by its own waits: A1 at its resume hi + `ld [hl], HIGH(b_i)` / A2 / `ld [hl], LOW(b_i)` (5 + 7); a null T record's timer is already 0 (§8), so it is not stored (Errata 2: was 5 + 13 with the timer stored); `race`/`par` state byte in the frame (`par`: k − 1 outstanding); then fall into `b1` on the parent trail | 12 (k − 1) + 8 |
| T13 | race branch completes | for each other branch's record: an R loser, A1 + `ld [hl], 0` (5 + 3); a T loser zeroes its timer as well as its resume (06 ▸ Trails; Errata 2), A1 at `t` + `xor a` / `ld [hl+], a` / `ld [hl+], a` / `ld [hl], a` (5 + 7); and its `finally` calls in reverse nesting order; then `jp join` (the join block's waits store to the **parent** trail `t_1`, whatever trail runs it) | 8 per R loser, 12 per T loser, + 4 |
| T14 | par branch completes | `dec` the frame counter (A1 + `dec [hl]` = 8); `jr nz` → T10 on this trail; at 0: `jp join` | 8 + 2/3 + … |
| T15 | `GotoScene(s)` | `ld a, s` / `ld [wNextScene], a` / T10 on the issuing trail (04 §3: the trail stops at once) | 6 + 12 |
| T16 | `Suspend(set, body, resume)` (scene: `others` = all owners but the issuing script's; §9 ▸ Suspension. Errata 3: was "set `wSuspend` to the owner set's bit, `jp body`; at body end clear it and `jp resume`", 6 + 6, which overwrote an outer suspension) | the site's own static bit `b` (§9 ▸ Suspension) is OR'd in: `ld hl, wSuspend` / `set b, [hl]` (3 + 4), then T1 into `body`; at body end only that bit is cleared: `ld hl, wSuspend` / `res b, [hl]` (3 + 4), then T1 to `resume`. A `suspend others` in a pooled kind first records its owner: `ld hl, wSuspOwner` / `ld [hl], e` / `inc l` / `ld [hl], d` (3 + 2 + 1 + 2). A `suspend <pools or kinds>` in a kind with more than one slot in the scene counts its activations in its own byte `wSuspN_k`: entry `ld hl, wSuspN_k` / `inc [hl]` (3 + 3) before the bit is set; end `ld hl, wSuspN_k` / `dec [hl]` / `jr nz, .keep` (3 + 3 + 3/2) around the bit's clear. (**Retired, Errata 5:** Errata 4's **park test**, `ld a, [wSuspend + i]` / `and OTHER` / `jr nz, .park` (8; parked 9 + 16 = 25 [I]), at an `others` site that an entry could reach while another script's `others` or cut bit was set. No entry can reach one now: the walk's guards freeze every other trail at the statement, K8's freeze test enters no frozen handler (rulings ▸ Nineteenth round 2), and phase 4 is skipped while such a bit is set (§10); a site nested in the issuer's own script still unions, as before) | 7 + 7 (+ T1 each way); pooled `others` 15 + 7; counted 13 + 9 (another activation still in its body) or 15 (the last) [I] |
| T17 | `Cut(fade, body, resume)` | `ld a, fade` / `ld [wCutReq], a` / store `body` in `wCutBody` (6 + 8) / T7 to `resume`; the main loop runs the cut (S3's flush). **A cut is a suspend issuer** (Errata 4; rulings ▸ Fifteenth round 3): it has its own static bit in `wSuspend`, numbered as T16's sites are, OR'd in at the statement before the stores (`ld hl, wSuspend` / `set b, [hl]`, 3 + 4) (Errata 5: was "after T16's park test when an entry can reach it while another script's `others` or cut bit is set", + 8; the park test is retired, T16); the runtime clears it at the start of tick T + 2N's phase 3 (T + 1 for a bare cut), where 04 §7 lifts the cut's suspension (`ld hl, wSuspend` / `res b, [hl]`, 7, in §10's cut sequencing) | 14 + 16 + 7 [I for the 7] |
| T18 | `AwaitTask(task, args, resume)` | args to the callee frame (Store rows); `call task_entry` (the task's first segment runs in the caller's trail, so its waits store to the **caller's** trail `t`, and its resume blocks carry the caller-specific continuation: a task is lowered once per call site, 06 ▸ Frames) | args + 6 |
| F1 | `For(k, pool, body)`: `for k in pool`, and `any(pool, …)`, `all(pool, …)` and a protocol walk over each pool of a protocol, in pool order (Errata 4; was no row, and S7 lowered its protocol walks with CW_POOL's slot test, S7 finding ▸ convention 6) | `cw.inc`'s FOR_INIT / FOR_TEST / FOR_STEP: `push de` (the owner's base, saved) / `ld de, slot0` / `ld a, capacity` / `ld [count], a` (S6: the count is a static byte, since the body's calls clobber BC); per slot, the **slot test** `ld a, [de]` / `dec a` / `cp $3F` / `jr nc, .step` (live kind ids are 1–63, so free 0, reserved bit 7 and kill-pending bit 6 all land at $3F or above: one compare skips the three, and a slot killed earlier this tick, before the loop or by its body, is skipped when reached, 04 §3), then the body with **`k` in `DE`** (its fields by A1, as `fld`; the owner's own fields through the saved base, `pop hl` / `push hl` + A4, 7 + 4), then `.step`: `ld a, e` / `add STRIDE` / `ld e, a` / `jr nc, .nc` / `inc d` / `.nc:` / `ld hl, count` / `dec [hl]` / `jr nz, .slot` (`jp nz` when out of range: + 1), and at the end `pop de`. `any`/`all` leave the body on their answer with `pop de` before the jump out. The slots live at loop entry are those the test passes, since a spawn this tick is reserved until phase 5 | init 13; **7** + body + **16** per visited slot; **8 + 16** per skipped slot; − 1 at the last slot; 3 at the end [measured: `python3 -B -I spikes/s2/r13_cost.py WORKDIR`, 153 over 3 visited slots and 131 with one skipped, each equal to the count] |

## 7. Calls, effects and services

| id | op | code | M |
|---|---|---|---|
| K1 | `Call(proc\|fn)` on the current owner | args stored into the callee's frame slots (Store rows; callee frames are nested static slots, 06 ▸ Frames); `call label` | args + 6 + callee |
| K2 | call with an actor/`inout` argument | the argument's address in a `loc` of the callee (S7 to a 2-byte `loc`); the callee reaches it by `rarg` | 10 + K1 |
| K3 | `Spawn(kind, pool, args)` | `ld hl, pool_desc` / `call __spawn` → `HL` = slot base or `HL` = 0 (full), `A` = slot index; then each argument by `ref.f` Store rows; a `let r = spawn` stores `(index, gen)` to `r` (2-byte `loc`) | 3 + 6 + __spawn + args |
| K4 | `Kill` self | `ld a, [de]` / `or $40` / `ld [de], a` (pending kill, applied in phase 5) / then T10 on the issuing trail. A killed slot runs nothing more this tick (rulings ▸ Fifteenth round 1): the kind's walk follows a trail that can reach K4 with CW_KILL, and later slot visits skip it by CW_SLOT's and F1's test (§9; Errata 4), as do K8's and phase 4's entries (K8's slot test, §10; Errata 5, rulings ▸ Nineteenth round 3) | 5 + 12 |
| K5 | resolve a reference `r` (`loc`: index in C, gen in B) to `HL` = the slot base, or to `none` | L7 to BC / `ld hl, pool_addr_tbl` (page-aligned ROM table) / `ld a, c` / `add a` / `add l` / `ld l, a` / `ld a, [hl+]` / `ld h, [hl]` / `ld l, a` / `inc l` / `ld a, [hl-]` / `cp b` / `jr nz, none` (generation check) | 28 (29 to `none`) |
| K6 | `Kind.alive` (a kind with one slot) | (Errata 6; rulings ▸ Twenty-second round 3: `Kind.alive` reads false for an actor killed this tick.) F1's slot test: `ld a, [slot0]` / `dec a` / `cp $3F` / `jr nc, false` (free, reserved and kill-pending slots alike read false, so one "killed this tick" rule covers queries too). Errata 5 and before: `ld a, [slot0]` / `add a` / `jr z, false` / `jr c, false` (free, or reserved and not yet live; kill-pending was still alive), 9 alive / 8 or 10 not | 9 alive / 10 not [I] |
| K7 | `Kind.f` on a singleton (`Ball.pos.y`) | `ld hl, slot0 + k` then `ref.f` byte reads (`ld a, [hl]`, A2) | 3 + 2 per byte |
| K8 | `Emit(e)` | `call e_dispatch` (the compiler's list of `(owner, handler entry)` pairs in order; each entered with DE set; a handler that waits (an R or T record) only while its trail is null; a D handler, which never waits and has no record, always, with no idle test. Errata 2: "only when its trail is idle" applied to every handler). (Errata 5.) Each entry into an actor's handler first passes the **slot test**, F1's on the slot's kind byte: `ld a, [slot]` (or `ld a, [de]` with the slot in `DE`) / `dec a` / `cp $3F` / `jr nc, .skip` (`cw.inc`'s EMIT_SLOT), so a free, reserved or kill-pending slot is not entered (rulings ▸ Nineteenth round 3; was K6's `add a` / `jr z` / `jr c`, which enters a kill-pending slot). In a scene with a suspend site, each entry into a handler that a suspension can freeze first passes the **freeze test**: `ld a, [wSuspend + i]` / `and FREEZE` / `jr nz, .skip` (EMIT_FREEZE), FREEZE being every `others` and cut bit, and every `suspend <pools or kinds>` bit whose set names the handler's kind, outside the handler's own script (rulings ▸ Nineteenth round 2: an `emit` does not enter a frozen owner's handler). It is tested at each entry, not once per emit, since an earlier entry of the same emit can reach a site and set a bit; the compiler may leave it out of an emit that provably runs with no such bit set | 6 + per handler 20; slot test **9** live, **10** skipped (an absolute slot; 7 and 8 with `ld a, [de]`); freeze test **8** run, **9** skipped [measured: `python3 -B -I spikes/s2/r19_cost.py WORKDIR`] |
| K8 raise | after `Emit`'s entry into a waiting handler whose record lies **ahead of the emitter in this tick's walk** (Errata 4; rulings ▸ Fourteenth round 9: a wait entered in tick t resumes at t + N, a yield at t + 1, whatever the owner order) | `cw.inc`'s EMIT_RAISE, with `DE` = the entered owner and its T record at `k` (such a handler is T when it can yield, §8): A1 at `k + 2` / `ld a, [hl]` / `and a` / `jr z, .x` (the entry left no wait); `dec l` / `dec l` / `ld a, [hl+]` / `or [hl]` / `jr nz, .nz`; a yield's timer 0: `dec l` / `ld [hl], 1` / `jr .inc`; `.nz:` `dec l`; `.inc:` `inc [hl]` / `jr nz, .x` / `inc l` / `inc [hl]`; `.x:`. The timer is one count higher, which the walk takes back at the record's turn this tick (CW_T), so a yield's 2 is due at t + 1 and a wait's N + 1 at t + N. **A `wait press` takes the yield's branch** (Errata 5; rulings ▸ Nineteenth round 4: a `wait press` entered by an `emit` waits for a press in a later tick): T9 leaves the T record's timer 0 with its resume at `b_e`, the raise makes it 2, the record's turn in t counts it to 1, and at t + 1 it is due and tests the edge; the handler is a T record for this (§8). An entry that can leave only a `wait until` needs nothing here, since 04 §3 tests `c` at the waiting trail's turn whatever entered it (Errata 4 said the same of `wait press`). Where one entry can leave either a `wait until` or a `yield`/`wait press`, the raise first tests whether the resume it left is a `wait until`'s pure block `b_c`, per such block, with `HL` at the resume hi after the raise's first test, `ld a, [hl]` / `cp HIGH(b_c)` / `jr nz, .no` / `inc l` / `ld a, [hl]` / `dec l` / `cp LOW(b_c)` / `jr z, .x` / `.no:` (15 when it is one; 7 or 14 when not) [I]. A record behind the emitter needs nothing. **Whether the record is ahead is static** for an emit into the scene from an actor (never), into an actor from the scene (always), into another kind (kinds in declaration order), into another handler of the emitting owner (by declaration order; the main script and its branches come after every handler), and from phase 4 (never: phase 3 is over), so the raise is emitted or left out at compile time. **Between two slots of one pooled kind** it is dynamic: the emitter's base is saved in `wEmitter` once per emit (`ld a, e` / `ld [wEmitter], a` / `ld a, d` / `ld [wEmitter+1], a`, 10), and before each slot's raise `ld a, [wEmitter+1]` / `cp d` / `jr c, .ahead` / `jr nz, .behind` / `ld a, [wEmitter]` / `cp e` / `jr nc, .behind` (a slot of a higher base is ahead, since a pool's slots rise in address, §8 ▸ Pool; equal bases are the emitter's own slot, behind; when the entered handler comes after the emitting trail in the kind's walk, the low bytes are compared the other way, `ld a, e` / `ld hl, wEmitter` / `cp [hl]` / `jr c, .behind` (+ 1), so equal bases count as ahead, by the handler-order rule). (Errata 6.) **The raise list.** In a scene with a suspend site, a suspension reached later in the entering tick, ahead of the record (by the emitter's own trail after the emit, by a handler that a later entry of the same emit enters, or by a trail between the two in the walk), freezes the record's turn, so CW_T does not take the count back; each raise there therefore also notes the record's timer address in the tick's list `wRaised` (`cw.inc`'s EMIT_RAISE_L, whose raised paths end in RAISE_NOTE: `ld hl, wRaisedN` / `ld a, [hl]` / `inc [hl]` / `add a` / `add LOW(wRaised)` / `ld l, a` / `ld a, e` / `add k` / `ld [hl+], a` / `ld [hl], d`, 19), and the CW_SUSP guard that skips the record takes it back (CW_SUSP guard row). `wRaisedN` and `wRaised`, directly after it, share one page in the scene union; the list holds at most one entry per record K8 raise can reach (per slot, for a pooled kind), since K8 enters only an idle trail; RAISE_CLEAR (`xor a` / `ld [wRaisedN], a`, 5) empties it at the top of phase 3, before CW_SUSP. A scene with no suspend site keeps no list | **11** no wait; **26** after a wait (**29** when the timer's low byte carries); **31** after a yield or a `wait press` [measured, the 26 and the 31: `python3 -B -I spikes/s2/r13_cost.py WORKDIR`, and the 31 after a `wait press`: `python3 -B -I spikes/s2/r19_cost.py WORKDIR` (Errata 5); the 11 and the 29 by count]; the `wait until` label test 15, or 7 or 14, per block [I]; the pooled compare 8 or 10 when the bases differ in page, 16 ahead or 17 behind in one page, + 10 per emit [I]; with the note (Errata 6), + 19 on a raised path: **45** after a wait (**48** when the low byte carries), **50** after a yield or a `wait press` [measured, the 45 and the 50 (a yield): `python3 -B -I spikes/s2/r19_cost.py WORKDIR`; the 48 by count], and RAISE_CLEAR 5 per tick [by count] |
| K9 | `Text(fmt, at)` | each piece into `wTextBuf` (literal: `ld hl, str` / `call __strcpy`; `u8` piece: `call __fmt_u8` decimal, no padding), then `ld de, $9800 + 32y + x` / `ld hl, wTextBuf` / `ld c, len` / `call QAppendCopy` (S3's API; `push de`/`pop de` around it) | pieces + 22 + queue |
| K10 | `QueueWrite` (settile etc.) | S3's `QAppendCopy`/`QAppendDouble` with `DE` saved | 7 + 9 + queue |
| K11 | `Play(sfx)` | `ld a, id` / `ld [wSfxReq], a` | 6 |
| K12 | `Rand(stream, lo, hi)`, `lo`/`hi` constant (else B, C from load rows) | `call __rand_<stream>` (04 §6's xorshift16 (7, 9, 8), seed 1, one step per call; `Rand0` in `rt.inc`: → HL = next(), A = its low byte; BC, DE kept) / `ld b, hi − lo + 1` (0 means 256) / `ld c, lo` / `call __range` (`Range`: A = `lo + next() mod count` by 16 restoring steps; DE kept, HL clobbered). Errata 2: was a Galois LFSR with taps $B400 and a multiply-shift range at 6 + 38 + 30, S1's lowering bug, whose cost never held | 116 + 236 = **352** [V, count 2: `python3 -I spikes/s2/rand_cost.py WORKDIR`]; `Range`'s 236 holds for every count 1–128 (13 per step on both paths); above 128 a step that carries out costs 11; count 256: 21 [I] |
| K13 | `Asm(id)` | the block verbatim | as written |
| K14 | `held.x` / `pressed.x` (bool) | `ldh a, [hHeld]` / `and MASK` (Z = false) | 5 |

## 8. The AoS slot layout and the trail records

**Actor slot** (one contiguous record, never crossing a 256-byte page):

| offset | bytes | field |
|---|---|---|
| +0 | 1 | `kind`: 0 = free; kind id 1..63 = live; bit 7 set = reserved this tick (spawned, not live until phase 5); bit 6 set = kill pending (live until phase 5) |
| +1 | 1 | `gen`: generation, bumped on free |
| +2 | 3 | `pos.x` (`px`) |
| +5 | 3 | `pos.y` (`px`) |
| +8 | 1 | `frame` (sprite frame id) |
| +9 | 1 | `flip` (bool) |
| +10 | 1 | `pal` (u8) |
| +11 | 1 | `visible` (bool, default true) |
| +12 | 1 | `anim` (animation id, 0 = none) |
| +13 | 1 | `anim_t` (the animation's tick counter) |
| +14 | Σ | kind fields: protocol fields first, most-shared protocol first (06 ▸ Data layout), then declaration order, natural size, no padding |
| T | Σ | the trail records, in walk order (below): R 2 bytes, T 4 bytes, a D handler none; no sentinel (Errata 2: was `4 × n + 1`, n 4-byte records then a `$FF` sentinel) |
| F | Σ | the frame: locals live across a wait (06 ▸ Frames: sequential union, `par` struct, nested task frames), then `when`-edge bits, one byte each |

**Trail records** (06 ▸ Trails, Revision 3; Errata 2: was one 4-byte record per trail, `+0 resume hi`, `+1 resume lo`, `+2 timer lo`, `+3 timer hi`, with a `$FF` sentinel ending the table). A trail's shape follows from the three-valued `waits` fact (none / untimed / timed, transitive through `await`, `cut` and `every N`), and the lowering asserts it: no timed terminator lands in an R trail, no wait in a D handler.

| shape | trail | record | byte order |
|---|---|---|---|
| **D** | a handler whose body never waits | none: always idle | — |
| **R** | a trail none of whose waits is timed | 2 bytes `{ resume }` | `+0 resume hi`, `+1 resume lo` |
| **T** | a trail that can reach `wait N`, or an `every N`, or (Errata 4) a waiting handler that an `emit` can enter ahead of the emitter in the walk and that can reach a `yield`, or (Errata 5) a `wait press`, as the first wait of an entry (K8 raise needs its timer) | 4 bytes `{ timer, resume }`, timer first | `+0 timer lo`, `+1 timer hi`, `+2 resume hi`, `+3 resume lo` |

(Errata 4.) ~~A handler whose body never waits but holds an `others` or cut site that T16's park test guards is not D: parking is an untimed wait, so it gets at least an R record.~~ (Errata 5: retired with the park test, T16.) A `wait N` in a handler that K8 raise can reach stores at most $FFFE, since the raise adds 1; the lowering asserts it. (Errata 5: ruled, rulings ▸ Nineteenth round 5: in such a handler N is at most 65,534, and a larger constant is a checker diagnostic, so the assertion never fires on a program that checked.)

Resume hi = 0 is the **null** trail (an idle waiting `on hit`/event handler, an unforked branch, or an ended script); every resume label is in ROM, `$0100–$7FFF`, stored high byte first so the null test is the first load of it. **A null T record's timer is 0**: a T trail runs only at timer 0, so T10 leaves it 0; an abort zeroes it (T13); records start at their idle values. T12 relies on this. Records are ordered as 04 §3 walks the trails: handlers in declaration order (a D handler keeps its position in the kind's walk code, with no record), then the main script, then the main script's extra `par`/`race` branch records in textual order (a `par` of k adds k − 1 records after its parent; nested forks recursively).

**Scene owner record**: the same shape without the 14-byte actor base: `+0` scene id, then the scene's fields, trail records and frame, ≤ 256 bytes and page-safe. The scene's pools follow it in the scene union.

**Pool**: `capacity` slots of the kind's record size `S`, consecutive; a slot that would cross a page boundary starts at the next page instead (the padding is reported). A page-aligned ROM table `pool_addr_tbl` gives each slot's address. A reference `Kind?` is `(slot index, gen)`, 2 bytes.

**Idle trail values** (what a trail holds when its owner starts and between triggers; Errata 2: the shape column added, and handlers that never wait have no record):

| trail of | shape | idle resume | idle timer |
|---|---|---|---|
| main script | R or T | its entry block | 0 |
| `every frame [when g]` | D when its body never waits: `call entry` at its turn (the guard is the body's first `If`; false → T11's bare `ret`, 4); else R or T | its entry block (R/T) | 0 |
| `every N` | T, its resume fixed at its entry when the body never waits | its entry | N (counts in the walk, CW_T; the body's end re-arms it, T11) |
| `on press b` | D when its body never waits: `ldh a, [hPressed]` / `and MASK` / `call nz, entry` inline at its turn; else R or T | the edge block `b_e` of T9, then the body (R/T) | 0 |
| `when c` (edge) | D when its body never waits: the edge block inline at its turn, `call` on false→true; else R or T | the edge block: evaluate `c`, compare with the frame's edge byte, store, fire on false→true (R/T) | 0 |
| `on hit K`, event handler | D when its body never waits: **not in the walk**; phase 4 or `Emit` calls its entry with no idle test. Else R or T, idle null, entered only while null | null (R/T) | 0 |
| a `par`/`race` extra branch | R or T by its own waits | null until T12 | 0 |

## 9. Phase 3: the compiled walk and the timers (Errata 2)

There is no runtime scheduler loop (06 ▸ Lowering waits ▸ Resume: a compiled walk). For each scene the backend emits phase 3 as straight-line code in 04 §3's order: the scene's trails, then the actor kinds in declaration order, single and pooled alike (a single actor is a one-slot pool), a kind's pools in the scene in declaration order, and slots in index order. Each live slot calls its kind's walk with **`DE` = the slot base**. A kind's walk is its trails' shapes at static offsets from `DE`, in declaration order, then `ret`; every slot of the kind shares it, and in edition 1 it lives in ROM0 with phase 3, since it calls resume blocks in any bank. A resumed block runs with `DE` = the owner's base and `HL` = its own address, preserves `DE` (§1), and ends with its terminator row's `ret`; its first instruction is `ld h, d` / `ld l, e` when it wants the base in `HL`. The code below is `spikes/s1/include/cw.inc`'s, frozen here with its cost. `RST_JPHL` is `rst $08`, whose vector is `jp hl` (1).

```
; D: a handler that never waits: no record, a direct call.
MACRO CW_D ; entry
    call \1                    ; 6
ENDM

; R: 2-byte record {resume hi, lo} at offset k from DE.
MACRO CW_R ; k
    ld h, d                    ; 1
    ld a, e                    ; 1
    add \1                     ; 2
    ld l, a                    ; 1
    ld a, [hl+]                ; 2  resume hi
    and a                      ; 1
    jr z, .n\@                 ; 3/2  null
    ld l, [hl]                 ; 2  resume lo
    ld h, a                    ; 1
    rst RST_JPHL               ; 4 + jp hl 1
.n\@
ENDM

; T: 4-byte record {timer lo, timer hi, resume hi, lo} at offset k from DE.
MACRO CW_T ; k
    ld h, d                    ; 1
    ld a, e                    ; 1
    add \1                     ; 2
    ld l, a                    ; 1
    ld a, [hl+]                ; 2  timer lo
    or [hl]                    ; 2  timer hi
    jr z, .rdy\@               ; 3/2  timer 0: test the resume
    dec l                      ; 1  counting: timer - 1
    ld a, [hl]                 ; 2
    sub 1                      ; 2
    ld [hl+], a                ; 2
    jr nc, .nb\@               ; 3/2
    dec [hl]                   ; 3  borrow into timer hi
    jr .n\@                    ; 3
.nb\@
    or [hl]                    ; 2  now zero?
    jr nz, .n\@                ; 3/2  not due
.rdy\@                         ; HL -> timer hi
    inc l                      ; 1
    ld a, [hl+]                ; 2  resume hi
    and a                      ; 1
    jr z, .n\@                 ; 3/2  null
    ld l, [hl]                 ; 2  resume lo
    ld h, a                    ; 1
    rst RST_JPHL               ; 4 + jp hl 1
.n\@
ENDM

; One actor slot, unrolled: the slot test, then the kind's walk.
; (Errata 4: the test was `add a` / `jr z` (free) / `jr c` (reserved), which
; ran a kill-pending slot's turn.)
MACRO CW_SLOT ; slot address, kind walk
    ld de, \1                  ; 3
    ld a, [de]                 ; 2  kind: live ids 1-63
    dec a                      ; 1  free 0 -> $FF
    cp $3F                     ; 2  reserved (bit 7), kill-pending (bit 6) >= $3F
    jr nc, .f\@                ; 3/2  free, reserved or killed this tick
    call \2                    ; 6
.f\@
ENDM

; In a kind's walk, after a trail that can kill its own slot (K4, directly or
; through a handler it enters by `emit` on its own owner): the rest of the
; slot's walk is skipped (Errata 4; rulings, Fifteenth round 1).
MACRO CW_KILL
    ld a, [de]                 ; 2
    bit 6, a                   ; 2  kill pending?
    ret nz                     ; 5/2  leave the kind's walk
ENDM

; A pool as a loop (the ROM-saving form `ldh budget` may pick).
MACRO CW_POOL ; slot0, capacity, stride, kind walk
    ld de, \1                  ; 3
    ld c, \2                   ; 2
.slot\@
    ld a, [de]                 ; 2  kind
    dec a                      ; 1
    cp $3F                     ; 2
    jr nc, .next\@             ; 3/2  free, reserved or killed this tick
    push bc                    ; 4
    call \4                    ; 6
    pop bc                     ; 3
.next\@
    ld a, e                    ; 1
    add \3                     ; 2  STRIDE
    ld e, a                    ; 1
    jr nc, .nc\@               ; 3/2
    inc d                      ; 1
.nc\@
    dec c                      ; 1
    jr nz, .slot\@             ; 3/2
ENDM

; Phase 3 of one scene, and one kind's walk.
Phase3_<scene>:
    ; (Errata 6) RAISE_CLEAR first, in a scene with a suspend site and a raise
    ld a, [wSuspend]           ; 4  CW_SUSP: only in a scene with a suspend
    and a                      ; 1
    jp nz, Phase3S_<scene>     ; 3/4  any suspension active: the second walk
    ld de, scene_rec           ; 3
    ; the scene's trails: CW_D / CW_R / CW_T, in declaration order
    ; each kind in declaration order: CW_SLOT per slot, or CW_POOL per pool
    ; (Errata 4) after a scene trail, slot or pool holding an `others` or cut
    ; site, CW_SUSP at the statement: the rest of the walk is frozen at once
    ;   ld a, [wSuspend + i] / and BITS / jp nz, .end   ; 4 + 2 + 3/4
    ; (Errata 6) `jp nz, Phase3S.<same point>` instead where a record that
    ; K8 raise can reach lies later in the walk
.end
    ret                        ; 4
<Kind>_walk:
    ; the kind's trails: CW_D / CW_R / CW_T, in declaration order
    ; CW_KILL after each trail that can kill its own slot (Errata 4)
    ; (Errata 4) after a trail holding an `others` or cut site, and its own
    ; fork records, the same guard ending in `ret nz` (5/2)
    ; (Errata 5) after a trail that reaches a site only through an `emit`,
    ; `jp nz, <Kind>_walkS.<same point>` (3/4) instead, and in phase 3
    ; `jp nz, Phase3S.<same point>`, so a later issuer's own turn still runs
    ret                        ; 4

; (Errata 5) The second walk: every trail of the first, in the same order.
Phase3S_<scene>:
    ld de, scene_rec           ; 3
    ; each run of trails, slots or pools that a suspension can freeze, under
    ; one CW_SUSP guard (SUSP_GUARD) on the bits that freeze it, tested at
    ; its turn; a run ends after any trail that can set a bit
    ;   ld a, [wSuspend + i] / and BITS / jr nz, .skip  ; 4 + 2 + 2/3
    ; (Errata 6) a run holding a record K8 raise can reach skips through
    ; RAISE_UNDO_TEST / RAISE_UNDO (its records' raises this tick taken back)
    ; an issuing script's block under a guard on the other scripts' bits only
    ; slots by CW_SLOT / CW_POOL as in the first walk, calling <Kind>_walkS
    ; where the kind's own trails differ in fate (a kind holding a site)
    ret                        ; 4
```

Costs (M-cycles; "+ body" is the resumed or called block, whose closing `ret` is its own row's, 4 for S1's stub):

| id | form | M |
|---|---|---|
| CW_D | `call entry` | 6 + body |
| CW_D, `on press b` | `ldh a, [hPressed]` / `and MASK` / `call nz, entry` | 8 not pressed; 11 + body pressed [I, instruction counts] |
| CW_R | 2-byte record | **18** resumed + body; **11** null |
| CW_T | 4-byte record | **26** counting, not due; **39** + body due this tick (the count reached 0); **26** + body resumed at timer 0; **19** null |
| CW_SLOT | one slot, unrolled | **20** live (the kind walk's `ret` included) + its shapes; **11** free, reserved or killed this tick (Errata 4: was 9 free, 11 reserved, and a kill-pending slot ran as live) [measured, reserved and kill-pending: `python3 -B -I spikes/s2/r13_cost.py WORKDIR`; free takes the same path] |
| CW_KILL | after a trail that can kill its own slot (Errata 4) | **6** alive; **9** killed, leaving the kind's walk in place of its `ret` (4) [measured: `r13_cost.py`] |
| CW_POOL | one pool, looped | 5 setup; **35** per live slot (the walk's `ret` included) + its shapes; 19 free, reserved or killed this tick (Errata 4: was 17 free, 19 reserved) [I]; − 1 at the last slot; a page crossing costs the same (`jr nc` taken 3 = not taken 2 + `inc d` 1) |
| CW_SUSP | the phase-3 suspension test | 8 not suspended; 9 to the second walk [I] |
| CW_SUSP, n bytes | the test when `wSuspend` holds more than 8 bits (Errata 3): `ld hl, wSuspend` / `ld a, [hl+]` / `or [hl]`, then per further byte `inc l` / `or [hl]`, then `jp nz` | 10 not suspended, 11 to the second walk at n = 2; + 3 per further byte [I] |
| CW_SUSP guard | `ld a, [wSuspend + i]` / `and BITS` / `jr nz, .skip` (`cw.inc`'s SUSP_GUARD) around a run of trails, slots or pools of the second walk, `i` the byte holding `BITS` (Errata 3: `+ i` added). Errata 5: the second walk carries every trail, so every run that a suspension can freeze has one, tested at its turn. (Errata 6.) Over a run holding a record that K8 raise can reach, the skip path takes back this tick's raises in that run before it goes on (04 §3: the entering tick's turn neither counts nor resumes; 04 §5: a frozen turn neither runs nor counts; so a record frozen in the tick an emit raised it waits as if that turn were not there): `cw.inc`'s RAISE_UNDO_TEST, `ld a, [wRaisedN]` / `and a` / `jr z, .skip`, then per such record RAISE_UNDO, `ld bc, timer` / `call RaiseUndo` (a pooled kind's records per slot, BC from the slot base + k), which searches the list for BC and, on a match, takes the timer down by 1 (RAISE_UNDO_ROUTINE; DE kept). A run is visited once a tick, and a record is raised only ahead of its turn, so every entry that matches is a raise its turn has not taken back | **8** run; **9** skipped [measured: `python3 -B -I spikes/s2/r19_cost.py WORKDIR`, the run at the tick the body ends, after the issuer]; Errata 6's skip path + **8** with the list empty [by count], else + 7, + 3 for its closing `jr`, and per record 9 + RaiseUndo: 10, then per entry passed 11 (low byte differs) or 15 (high byte differs), 1 less for the last, and 7 when not found, or the matching entry's 29 (31 with a borrow) [measured: three records and three raises, **187**, `r19_cost.py` on `rom/r19_freeze`] |
| CW_SUSP owner test | in the second walk, in each slot of a pooled kind holding a `suspend others` site, before that script's block (Errata 5; replaces Errata 3's **CW_SUSP owner**, which loaded the one issuing slot's base from `wSuspOwner` in place of `ld de, n`, 8, and visited no other slot): the slot is the issuer, or its site's bit is clear: `ld a, [wSuspend + i]` / `and OWN` / `jr z, .run` / `ld hl, wSuspOwner` / `ld a, [hl+]` / `cp e` / `jr nz, .skip` / `ld a, [hl]` / `cp d` / `jr nz, .skip` / `.run:`, after the CW_SUSP guard on the other scripts' bits; the slot's other trails sit under a guard on every bit, its own site's included | 9 own bit clear; 8 + 13 the issuer; 8 + 9 or 8 + 14 another slot [I] |
| CW_SUSP at the statement | in the first walk, after each scene trail, slot (CW_SLOT) or pool (CW_POOL: inside the loop, after the call) holding an `others` or cut site, and in a kind's walk after the trail holding the site and its own fork records (Errata 4; rulings ▸ Fifteenth round 2): `ld a, [wSuspend + i]` / `and BITS` / `jp nz, .end` in phase 3, `ret nz` in a kind's walk, BITS being those sites' bits. (Errata 5.) After a trail that reaches a site only through an `emit` (into a handler holding one, which K8 enters), the test jumps into the second walk at the same point instead, `jp nz, Phase3S.<point>` in phase 3 and `jp nz, <Kind>_walkS.<point>` in a kind's walk, since the issuer's own turn may lie later in the walk. (Errata 6.) Where a record that K8 raise can reach lies later in the walk than the test (in phase 3, or in the kind's walk among the slot's later trails), the test takes that jump into the second walk at the same point in place of `jp nz, .end` or `ret nz`, so such a record frozen at its turn is skipped only by a CW_SUSP guard, which takes its raise back | phase 3: **9** run, 10 to the end; kind walk: **8** run, 11 leaving it [measured: `r19_cost.py`]; phase 3 into the second walk: **9** run, **10** [measured, Errata 6: `r19_cost.py` on `rom/r19_freeze`]; kind walk into the second walk: 9 run, 10 [I] |
| scene | `ld de, scene_rec` + its shapes | 3 + shapes; S1's phase-3 dispatch (`ld hl, SceneWalkTbl` / `call CallScene`, the walk's closing `ret` included) is 29 |

The rows without [I] are `cw.inc`'s, counted per instruction and matched to the cycle by measurement (recommendation [2026-11-07-rec-scheduler-walk.md](../project/2026-11-07-rec-scheduler-walk.md) ▸ Costs and Appendix, re-measured by its breaker). `python3 spikes/s1/s1.py sched WORKDIR cw11,cw64,cw64p,cw64l` (after `mkdir WORKDIR/.gbcli`) measures `SchedBegin..SchedEnd` over 60 iterations; minus 4 M per stub body, the walk costs **239** at the platformer's 11 trails (cw11, raw 267), **1,030** at S1's 64-trail mix (cw64, raw 1,138–1,225), 1,605 when every handler of its 24-slot pool waits (cw64p, raw 1,713–1,800; over the 1,500 limit, which `ldh budget` reports), and 1,402 with the pools looped (cw64l, raw 1,510–1,597). For example cw11 = 29 + scene (3 + 18 + 2 × 11) + hero (20 + 6 + 18 + 19) + 2 walkers × (20 + 6 + 26) = 239.

**Suspension** (T16; 04 §5). In a scene with a suspend, phase 3 opens with CW_SUSP: one test of `wSuspend`, which branches to a second straight-line walk, `Phase3S_<scene>`, when any suspension is active. The second walk carries **every trail of the first, in the same order**, each run of trails, slots or pools that a suspension can freeze under a CW_SUSP guard on the bits that freeze it (Errata 5; rulings ▸ Nineteenth round 1, below). (Errata 5: was "the first with every trail that cannot run while suspended left out, known statically: for `suspend others`, only the issuing script's block; for `suspend <pools or kinds>`, every owner outside the named set", with guards only where more than one suspend set could be active; so a suspension that ended in the issuer's turn kept every later trail frozen to the end of the tick.) (Errata 2: was a per-pool test in the slot loop, stated as 7 M a pool and in fact 8: `ld a, [nn]` 4 + `and n` 2 + `jr nz` 2.)

*At the statement* (Errata 4; rulings ▸ Fifteenth round 2: `suspend others` freezes at the statement, so trails later in this tick's walk are frozen at once). The top test chooses the walk for a tick that starts suspended; a suspension set during the first walk is caught where it can be set. After each scene trail, slot or pool holding an `others` or cut site (its own, or in a task it awaits), the first walk tests that site's bits, CW_SUSP at the statement, and skips to the end of phase 3 when one is set; in the kind's walk, after the trail holding the site and its own fork records (which follow it, §8), the same test leaves the slot's walk with `ret nz`. So the issuing script finishes its turn, and every trail after it in walk order, the issuer's other handlers included (04 §5: only the suspending script keeps running), neither counts its timer nor runs this tick. The test sits only where a site can be set, which is what "per owner" costs at most; a scene with no site pays nothing. (Errata 5.) A trail can also set a bit through an `emit` into a handler that holds a site; the test then follows that trail too, but it jumps into the second walk at the same point rather than to the end, since the issuing handler's own turn may come later in the walk, where its waits are tested as 04 §3 says (a `wait until` in its body, made true later in the tick, resumes there). The emitting trail finishes its turn: a trail is frozen at its turn, never in the middle of one (rulings ▸ Twenty-second round 1, which rules it so). (Errata 6.) The test takes the same jump into the second walk wherever a record that K8 raise can reach lies later in the walk, so a record frozen in the tick an `emit` raised it is skipped by a guard, which takes the raise back (CW_SUSP guard). Phase 4, which comes after the walk, tests `wSuspend` itself (§10), as before. A `suspend <pools or kinds>` site is caught the same way, the guard then skipping only the named set's later slots, wrapped as a CW_SUSP guard.

*Bits and the union* (Errata 3). Each lowered suspend site has its own static bit; a task's site is lowered once per call site (T18), so each call site has its own. A kind's site keeps its bit in every scene, so the compiler numbers the bits so that no two sites that can run in one scene share one; up to 8 fit `wSuspend`'s one byte, and more make it n bytes in one page, tested by CW_SUSP's n-byte form. T16 sets and clears only its own bit, so the set active is the union of the sites inside their bodies (04 §5), and an inner suspension's end leaves an outer one in force. `wSuspend`, every `wSuspN_k` and `wSuspOwner` live in the scene union, so a `goto` from inside a body, which aborts the issuing trail before its clear (04 §3), leaves none set in the new scene.

*The second walk for `suspend others`* (Errata 5; Errata 3 held one block per issuing script and nothing else: "the script's trail and its fork branches' records, guarded on the bits of every `others` site in that script", its owner loaded by CW_SUSP owner for a pooled kind). Every trail is in it. A script that contains an `others` site (its own or in a task it awaits) is guarded on the bits of every other script's `others` and cut sites, and runs while it is the issuer, so sites nested in one script union as before; every other trail is guarded on every `others` and cut bit, the issuer's owner's other handlers and main script included (04 §5). The guards are tested at their turn, so the trails before the issuer stay frozen for the whole tick, and those after it run in the tick its body ends (rulings ▸ Nineteenth round 1: the end at the statement), counting their timers from that turn. A run of consecutive trails, slots or pools with the same bits shares one guard, but a run ends after any trail that can set a bit, directly or through an `emit`, so a suspension that begins later in the same walk (a later issuer, now that the first has ended) is caught at the statement as in the first walk. For a pooled kind holding a site, T16 still stores the issuing slot's base in `wSuspOwner` (one word, its two bytes in one page) before it sets the bit, and every slot of the kind visits the script's block behind the CW_SUSP owner test, which passes the issuer, or any slot while that site's bit is clear (a `kill` inside the body ends the suspension when phase 5 frees the slot, rulings ▸ Fourteenth round 4; that is §10's, below). One word serves every pooled `others` site because only one script can be running inside `suspend others` bodies at a time (below), and a nested site in that script stores the same base. For `suspend <pools or kinds>`, the named set's slots sit under a guard on that site's bits; slots outside it run. Where the second walk calls a kind's walk whose trails differ in fate (a kind holding a site), it calls a second copy, `<Kind>_walkS`, with the guards inside; any other kind's walk is shared. So the second walk's ROM grows to about the first's plus its guards, and a tick spent suspended pays a guard per run (8 run, 9 skipped) where it paid nothing for the trails left out.

*When one site nests within itself.* A site can be inside its body on two activations at once only if its code runs on two owners: the call graph is acyclic (03 ▸ Callables), so it cannot recurse; a task's call sites are separate sites; and a trail is one activation, which must leave the body (clearing the bit) before it can reach the site again, while a waiting handler fires only while its trail is null (K8). On two owners, it can happen in a kind with more than one slot: for `suspend <pools or kinds>`, slots outside the named set keep running, so two of them can be inside the same body, and the first to finish would clear a bit the second still needs. Those sites count their activations (`wSuspN_k`, T16) and clear the bit only when the count returns to 0; the count is at most the pool's capacity, which fits a byte. For `suspend others` it cannot happen once the suspension is in force, since every other slot is frozen.

*Two issuers in one tick, and a cut* (Errata 4; was *No row: two `others` issuers at once*, an open question, now ruled: rulings ▸ Fourteenth round 3, the first in walk order wins and a later issuer's suspension begins when the first ends; Fifteenth round 3, a `cut` is such an issuer, T17). With the freeze at the statement, the walk can no longer bring a second issuer to its site in the tick the first set its bit: every later trail is skipped before it runs, another slot at the same site included. (Errata 5.) In a tick where the first suspension ends, a later issuer reaches its site at its own turn and takes its suspension there, which is how it begins when the first ends. Nor can an entry: K8's freeze test enters no frozen handler (rulings ▸ Nineteenth round 2), and phase 4 is skipped while an `others` or cut bit is set (§10). So no site is reached while another script's `others` or cut bit is set, and T16's park test, which Errata 4 added for an entry by `emit` (then entered on its idle test alone), is retired. A later issuer's site is reached only at its own turn, after the first suspension has ended, when its bits are clear; a later cut likewise waits for the bit of an earlier `others`, and an `others` site for a cut's, which 04 §7 lifts at the start of tick T + 2N's phase 3. (Errata 4 said here that whether an `emit` enters a frozen owner's handler was not stated, and that the park test was needed only if it did; it was then ruled that it does not.) A `kill` of an issuer inside its body is ruled (Fourteenth round 4): phase 5 clears the bit of every site the freed slot is inside (§10), for which `wSuspOwner` and the static site-to-script map suffice.

*When a suspension's end takes effect* (Errata 5; was *No row: when a suspension's end takes effect*, an open question, now ruled: rulings ▸ Nineteenth round 1, at the statement). T16 clears a site's bit at its body's end, in the issuer's turn, and the second walk's guards, tested at each run's turn, let the trails after the issuer run in that tick: freezing is symmetric, starting and ending at the statement. A cut is not affected: 04 §7 lifts its suspension at the start of a tick's phase 3, before any guard is tested.

**Pool stride.** A slot of `S` bytes uses stride `S` when the whole pool fits in one page from its start; otherwise the stride is `S` rounded up to a power of two and the pool starts on a multiple of it, so CW_POOL's `add STRIDE` / `inc d` never lands a slot across a page. CW_SLOT names each slot's absolute address, so the stride costs it nothing. The padding is reported per pool.

**`wait N` and `every N` timers** count in their T record at the trail's own turn (CW_T), so a suspended owner's timers pause with it (04 §5): the second walk's guards skip them while they are frozen (Errata 5: was "the second walk does not visit them"). 04 §3's "count-down is in phase 2" is satisfied because the count happens before the trail's turn in the same tick and depends on nothing earlier in phase 3. A count that reaches 0 resumes in the same tick (CW_T due, 39). A record written in tick t by an `emit` from an owner earlier in the walk is counted at its turn in t too, which would resume a `wait N` at t + N − 1 and a `yield` in t; K8 raise adds the count back at the emit (Errata 4), so both resume as 04 §3 rules. (Errata 6.) When a suspension reached later in t freezes that record at its turn, CW_T does not run there and the raise would stand, ending the wait a tick late (Errata 5 had this defect: a `yield` resumed at t + 2, a `wait N` at t + N + 1, and a `wait press` first tested its edge at t + 2); the guard that skips the record takes the raise back from t's raise list instead (K8 raise, CW_SUSP guard), and the first walk's test at the statement jumps into the second walk wherever such a record lies later, so no frozen record is skipped except by a guard.

> **Retired (Errata 2).** The runtime walk frozen here under SHA-256 `79e5e674…` and lowered by S1 (`SchedWalk` with `SchedResume`, `SchedNull` and `SchedTimer`, entered per owner with `HL` at its trail table; still in `spikes/s1/include/rt.inc` for S1's pong, plat11 and syn64 ROMs), its per-pool slot loop, and the per-pool `wSuspend` test. Its costs were: resumed 35, null 13, counting 35, due 51, the sentinel 11; per live slot 36 around its walk, stated as "+1 on a page crossing" (it is 0: `jr nc` taken 3 = not taken 2 + `inc d` 1), per free slot 17, per pool 5 setup and "+7" for the suspend test (it is 8). S1 measured it at 498 M at 11 trails and 2,933 at 64 against limits of 400 and 1,500 (S1 finding; the recommendation ▸ Appendix corrects the finding's 2,929).

## 10. Runtime routines the rows call (costs measured in S1, not frozen as asm)

`__spawn`, `__divmod8s`/`u`, `__mul8u`, `__rand_*` (`Rand0`), `__range` (`Range`), `__fmt_u8`, `__strcpy`, the phase-4 collision pass (AABB per ordered pair, entering `on hit` handlers with `DE` = the owner and `hT6` = the other's slot index: a D handler by a direct call with no idle test, a waiting one only while its trail is null; Errata 2), the phase-5 lifecycle pass (pending kills freed, gen + 1; reserved spawns made live; `wNextScene` applied: the old scene's trails' `finally` blocks, the union cleared, the new scene's records initialized), the phase-6 shadow-OAM build, and the phase-1 joypad latch (`hHeld`, `hPressed`, `hReleased`). (Errata 4, what §9 asks of them: phase 4 is skipped while any `others` or cut bit is set, so a suspension set in phase 3 freezes the same tick's phase 4 (Errata 5: and one that ended in phase 3 does not); phase 5, freeing a slot, clears the bit of every suspend site the slot is inside, rulings ▸ Fourteenth round 4; the cut sequencing clears a cut's bit at the start of tick T + 2N's phase 3, T17.) (Errata 5, rulings ▸ Nineteenth round 3: phase 4 tests both slots of a pair with F1's slot test, `ld a, [slot]` / `dec a` / `cp $3F` / `jr nc, .next` (9 passing, 10 not, per slot), before each side's `on hit` entry, so a pair with a slot killed this tick, in phase 3 or by the first side's handler, fires no further side; it was a liveness test that passes a kill-pending slot.) (Errata 6, rulings ▸ Twenty-second round 2: in a scene with a suspend site, each `on hit` entry into a handler that a suspension can freeze first passes K8's freeze test, EMIT_FREEZE, on the same bits K8 would test (8 run, 9 skipped), at each entry, since an earlier `on hit` of the same pass can reach a site; so a `suspend others` reached in an `on hit` freezes that tick's later entries, the issuer's own other `on hit` handlers included. Phase 4 is still skipped whole while an `others` or cut bit is set when it begins, so, as for K8's, the compiler may leave the test out where no `on hit` the pass can enter reaches a site; S7's platformer keeps it.) Their code is in `spikes/s1/include/rt.inc`; their cycles are reported by S1 per call, and a change to them is not a change to this table.
