# LoadHigh LIR → SM83 pattern table (frozen for S1, S0, S7)

> **Errata 1 (2026-11-07).** Rows **C8, C9, C10 and C11** as first frozen (SHA-256 `826be57b2069884d66473604692a8b8b4b7f72dc4441d02fa0b9c998693b88d1`) applied `xor $80` to the high byte *between* `sbc`s; `xor` clears carry, so the borrow from the lower bytes was lost and `x < imm` was wrong whenever they borrowed. Found by S1 while lowering (finding ▸ D1); only S1 had lowered from the table. The rows now bias the high byte into `B` before the chain: C8 14 M (was 10), C9 and C10 20 M (were 14), C11 + 9 for the high byte's preparation. No other row and no §9 count changed.

> **Errata 2 (2026-11-07): the compiled walk and `rand`.** As frozen under SHA-256 `79e5e674ed578912a3382ca6af22437fd2de7505bf25716010366b5af92057c0`, §8 and §9 held a runtime walk (`SchedWalk`) over one 4-byte trail record per trail, resume first, ended by a `$FF` sentinel. S1 measured it at 498 M-cycles at 11 trails and 2,933 at 64, against limits of 400 and 1,500. 06 ▸ Lowering waits (Trails, Resume and Handlers, Revision 3; [recommendation](../project/2026-11-07-rec-scheduler-walk.md), agreed by an independent breaker) replaces it with a walk the compiler emits per scene and per kind. Changed: **§8** the slot layout's `T` row (R 2 bytes, T 4 bytes, D none; no sentinel), the trail record (three shapes D, R, T; T's timer first), the scene owner record's wording, and the idle-trail table (a shape column); **§9** rewritten as the shapes **CW_D**, **CW_R** and **CW_T**, the slot forms **CW_SLOT** (unrolled) and **CW_POOL** (looped), the suspension test **CW_SUSP** with its second walk and guard, all with `spikes/s1/include/cw.inc`'s measured costs; **retired** with a marked note at §9's end: `SchedWalk` and its per-trail costs, its per-pool slot loop (whose "+1 on a page crossing" is 0), and the per-pool `wSuspend` test (stated as 7 M; it is 8). Rows: **T6** (the timer is stored first, at `t`; T records only), **T7** and **T10** (the store goes to the resume's offset, `t + 2` in a T record; T10 in a D handler is `ret`), **T11** (D handlers; `every N` re-arms its timer), **T12** (12 per extra branch, was 18: a null T record's timer is 0), **T13** (a T loser zeroes its timer too, 12), **K8** (the idle test is only for waiting handlers), and §10's phase-4 entry. **K12**: the frozen row named a Galois LFSR (taps $B400) with a multiply-shift range at 6 + 38 + 30; that was S1's lowering bug (S1 finding ▸ Erratum after S2's Pong comparison), and the cost never held. It is now 04 §6's xorshift16 (7, 9, 8), seed 1, `lo + next() mod count`, as in `spikes/s1/include/rt.inc`'s `Rand0` and `Range`, at the measured 116 + 236 = 352 M. No other row changed.

> **Errata 3 (2026-11-08): suspension.** As frozen under SHA-256 `ce0e0b694e3abd69a2f844d9a4c5ada04b3d302ed1f297e9f31308cec4f22fa4`, **T16** set `wSuspend` to the set's bit and cleared it at the body's end, so an inner suspension's end lifted an outer one, where 04 §5 unions nested suspensions; and §9 ▸ Suspension gave a pooled actor's `suspend others` no row, since its slot is not static (found by the fourth session's errata agent; 2026-11-07 handoff ▸ Open in the pattern table). Changed: **T16** (each suspend site has its own static bit, OR'd in and cleared alone, 7 + 7, was 6 + 6; a pooled `others` site records its owner in `wSuspOwner`, + 8; a site that can be active on several owners at once counts its activations, 13 + 9 or 15), and **§9** ▸ Suspension (the bit allocation, the second walk's block per issuing script, `wSuspOwner`, and the case where one site nests within itself) with two cost rows, **CW_SUSP owner** and **CW_SUSP**'s multi-byte form, and the **CW_SUSP guard** row's byte offset `+ i` (its cost unchanged). Every new figure is [I], counted per instruction from the SM83 timings as the other rows are; none is measured. The frozen 6 + 6 was row S6's store (`ld a, n` / `ld [nn], a`) each way, jumps not counted; the new 7 + 7 likewise leaves out T1. S7 lowered the frozen T16 (its Sokoban, `spikes/s7/include/soko.inc`, and platformer, `spikes/s7/rom/plat/main.asm`, each have one scene-level `suspend others`): one site cannot nest, so the union changes nothing it observes, and the new form costs 1 M more each way, outside the per-tick walk. Still without a row, and reported as an open design question, not a table defect: two owners whose `suspend others` are active at once (§9 ▸ Suspension). No other row changed.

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
| T7 | `Yield(resume=b)` | A1 at the record's resume hi (`t` for R, `t + 2` for T) + `ld [hl], HIGH(b)` / A2 / `ld [hl], LOW(b)` / `ret`; a T record's timer is already 0 whenever its trail runs (Errata 2: was "as T6 with the timer stores omitted") | 5 + 7 + 4 = 16 |
| T8 | `WaitUntil(c, resume=b)` | the resume label is `c`'s pure block `b_c`; T7 with `b = b_c`, then **falls into `b_c` at once** (04 §3: a true condition costs 0 ticks); `b_c` ends with `If(c, b, ret)`: `jr cc, b` / `ret` | T7 − 4 + cond + 3 (true) or + 2 + 4 (false) |
| T9 | `WaitEdge(button, resume=b)` (`wait press x`) | T7 to `b_e`, `ret`; `b_e`: `ldh a, [hPressed]` / `and MASK` / `ret z`, fall into `b` | 16; b_e: 3+2+5/2 = 10 false, 7 true |
| T10 | end of a script (`End`) | A1 at the record's resume hi (`t` for R, `t + 2` for T) + `ld [hl], 0` / `ret` (resume hi = 0 is null; a T record's timer is already 0). In a D handler, which has no record: `ret` (Errata 2) | 12; D 4 |
| T11 | end of a handler body (Errata 2: D handlers and `every N` added) | a D handler (its body never waits; no record): `ret` (4). A waiting `every frame`, `on press`, `when` trigger: A1 at the resume hi + `ld [hl], HIGH(idle)` / A2 / `ld [hl], LOW(idle)` / `ret` (16); a waiting `on hit`/event: as T10 (12). `every N` (a T record, §8) re-arms its timer: a body that never waits, A1 at `t` + `ld [hl], LOW(N)` / A2 / `ld [hl], HIGH(N)` / `ret` (16, the resume stays its entry); a body that waits, T6 with (N, entry) (24) | 4 / 16 / 12; `every N` 16 / 24 |
| T12 | `Fork(par/race, [b1…bk], join)` | for each branch i ≥ 2 on its own record `t_i`, R or T by its own waits: A1 at its resume hi + `ld [hl], HIGH(b_i)` / A2 / `ld [hl], LOW(b_i)` (5 + 7); a null T record's timer is already 0 (§8), so it is not stored (Errata 2: was 5 + 13 with the timer stored); `race`/`par` state byte in the frame (`par`: k − 1 outstanding); then fall into `b1` on the parent trail | 12 (k − 1) + 8 |
| T13 | race branch completes | for each other branch's record: an R loser, A1 + `ld [hl], 0` (5 + 3); a T loser zeroes its timer as well as its resume (06 ▸ Trails; Errata 2), A1 at `t` + `xor a` / `ld [hl+], a` / `ld [hl+], a` / `ld [hl], a` (5 + 7); and its `finally` calls in reverse nesting order; then `jp join` (the join block's waits store to the **parent** trail `t_1`, whatever trail runs it) | 8 per R loser, 12 per T loser, + 4 |
| T14 | par branch completes | `dec` the frame counter (A1 + `dec [hl]` = 8); `jr nz` → T10 on this trail; at 0: `jp join` | 8 + 2/3 + … |
| T15 | `GotoScene(s)` | `ld a, s` / `ld [wNextScene], a` / T10 on the issuing trail (04 §3: the trail stops at once) | 6 + 12 |
| T16 | `Suspend(set, body, resume)` (scene: `others` = all owners but the issuing script's; §9 ▸ Suspension. Errata 3: was "set `wSuspend` to the owner set's bit, `jp body`; at body end clear it and `jp resume`", 6 + 6, which overwrote an outer suspension) | the site's own static bit `b` (§9 ▸ Suspension) is OR'd in: `ld hl, wSuspend` / `set b, [hl]` (3 + 4), then T1 into `body`; at body end only that bit is cleared: `ld hl, wSuspend` / `res b, [hl]` (3 + 4), then T1 to `resume`. A `suspend others` in a pooled kind first records its owner: `ld hl, wSuspOwner` / `ld [hl], e` / `inc l` / `ld [hl], d` (3 + 2 + 1 + 2). A `suspend <pools or kinds>` in a kind with more than one slot in the scene counts its activations in its own byte `wSuspN_k`: entry `ld hl, wSuspN_k` / `inc [hl]` (3 + 3) before the bit is set; end `ld hl, wSuspN_k` / `dec [hl]` / `jr nz, .keep` (3 + 3 + 3/2) around the bit's clear | 7 + 7 (+ T1 each way); pooled `others` 15 + 7; counted 13 + 9 (another activation still in its body) or 15 (the last) |
| T17 | `Cut(fade, body, resume)` | `ld a, fade` / `ld [wCutReq], a` / store `body` in `wCutBody` (6 + 8) / T7 to `resume`; the main loop runs the cut (S3's flush) | 14 + 16 |
| T18 | `AwaitTask(task, args, resume)` | args to the callee frame (Store rows); `call task_entry` (the task's first segment runs in the caller's trail, so its waits store to the **caller's** trail `t`, and its resume blocks carry the caller-specific continuation: a task is lowered once per call site, 06 ▸ Frames) | args + 6 |

## 7. Calls, effects and services

| id | op | code | M |
|---|---|---|---|
| K1 | `Call(proc\|fn)` on the current owner | args stored into the callee's frame slots (Store rows; callee frames are nested static slots, 06 ▸ Frames); `call label` | args + 6 + callee |
| K2 | call with an actor/`inout` argument | the argument's address in a `loc` of the callee (S7 to a 2-byte `loc`); the callee reaches it by `rarg` | 10 + K1 |
| K3 | `Spawn(kind, pool, args)` | `ld hl, pool_desc` / `call __spawn` → `HL` = slot base or `HL` = 0 (full), `A` = slot index; then each argument by `ref.f` Store rows; a `let r = spawn` stores `(index, gen)` to `r` (2-byte `loc`) | 3 + 6 + __spawn + args |
| K4 | `Kill` self | `ld a, [de]` / `or $40` / `ld [de], a` (pending kill, applied in phase 5) / then T10 on the issuing trail | 5 + 12 |
| K5 | resolve a reference `r` (`loc`: index in C, gen in B) to `HL` = the slot base, or to `none` | L7 to BC / `ld hl, pool_addr_tbl` (page-aligned ROM table) / `ld a, c` / `add a` / `add l` / `ld l, a` / `ld a, [hl+]` / `ld h, [hl]` / `ld l, a` / `inc l` / `ld a, [hl-]` / `cp b` / `jr nz, none` (generation check) | 28 (29 to `none`) |
| K6 | `Kind.alive` (a kind with one slot) | `ld a, [slot0]` / `add a` / `jr z, false` / `jr c, false` (free, or reserved and not yet live; kill-pending is still alive) | 9 alive / 8 or 10 not |
| K7 | `Kind.f` on a singleton (`Ball.pos.y`) | `ld hl, slot0 + k` then `ref.f` byte reads (`ld a, [hl]`, A2) | 3 + 2 per byte |
| K8 | `Emit(e)` | `call e_dispatch` (the compiler's list of `(owner, handler entry)` pairs in order; each entered with DE set; a handler that waits (an R or T record) only while its trail is null; a D handler, which never waits and has no record, always, with no idle test. Errata 2: "only when its trail is idle" applied to every handler) | 6 + per handler 20 |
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
| **T** | a trail that can reach `wait N`, or an `every N` | 4 bytes `{ timer, resume }`, timer first | `+0 timer lo`, `+1 timer hi`, `+2 resume hi`, `+3 resume lo` |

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
MACRO CW_SLOT ; slot address, kind walk
    ld de, \1                  ; 3
    ld a, [de]                 ; 2  kind
    add a                      ; 1
    jr z, .f\@                 ; 3/2  free
    jr c, .f\@                 ; 3/2  reserved (spawned this tick)
    call \2                    ; 6
.f\@
ENDM

; A pool as a loop (the ROM-saving form `ldh budget` may pick).
MACRO CW_POOL ; slot0, capacity, stride, kind walk
    ld de, \1                  ; 3
    ld c, \2                   ; 2
.slot\@
    ld a, [de]                 ; 2  kind
    add a                      ; 1
    jr z, .next\@              ; 3/2  free
    jr c, .next\@              ; 3/2  reserved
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
    ld a, [wSuspend]           ; 4  CW_SUSP: only in a scene with a suspend
    and a                      ; 1
    jp nz, Phase3S_<scene>     ; 3/4  any suspension active: the second walk
    ld de, scene_rec           ; 3
    ; the scene's trails: CW_D / CW_R / CW_T, in declaration order
    ; each kind in declaration order: CW_SLOT per slot, or CW_POOL per pool
    ret                        ; 4
<Kind>_walk:
    ; the kind's trails: CW_D / CW_R / CW_T, in declaration order
    ret                        ; 4
```

Costs (M-cycles; "+ body" is the resumed or called block, whose closing `ret` is its own row's, 4 for S1's stub):

| id | form | M |
|---|---|---|
| CW_D | `call entry` | 6 + body |
| CW_D, `on press b` | `ldh a, [hPressed]` / `and MASK` / `call nz, entry` | 8 not pressed; 11 + body pressed [I, instruction counts] |
| CW_R | 2-byte record | **18** resumed + body; **11** null |
| CW_T | 4-byte record | **26** counting, not due; **39** + body due this tick (the count reached 0); **26** + body resumed at timer 0; **19** null |
| CW_SLOT | one slot, unrolled | **20** live (the kind walk's `ret` included) + its shapes; **9** free; 11 reserved [I] |
| CW_POOL | one pool, looped | 5 setup; **35** per live slot (the walk's `ret` included) + its shapes; 17 free, 19 reserved [I]; − 1 at the last slot; a page crossing costs the same (`jr nc` taken 3 = not taken 2 + `inc d` 1) |
| CW_SUSP | the phase-3 suspension test | 8 not suspended; 9 to the second walk [I] |
| CW_SUSP, n bytes | the test when `wSuspend` holds more than 8 bits (Errata 3): `ld hl, wSuspend` / `ld a, [hl+]` / `or [hl]`, then per further byte `inc l` / `or [hl]`, then `jp nz` | 10 not suspended, 11 to the second walk at n = 2; + 3 per further byte [I] |
| CW_SUSP guard | `ld a, [wSuspend + i]` / `and BITS` / `jr nz, .skip` around a trail or slot group of the second walk, `i` the byte holding `BITS` (Errata 3: `+ i` added) | 8 run; 9 skipped [I] |
| CW_SUSP owner | in the second walk, a pooled `suspend others` issuer's base from `wSuspOwner` (Errata 3): `ld hl, wSuspOwner` / `ld a, [hl+]` / `ld e, a` / `ld d, [hl]`, in place of `ld de, n` (3); no slot test | 8 + the script's shapes [I] |
| scene | `ld de, scene_rec` + its shapes | 3 + shapes; S1's phase-3 dispatch (`ld hl, SceneWalkTbl` / `call CallScene`, the walk's closing `ret` included) is 29 |

The rows without [I] are `cw.inc`'s, counted per instruction and matched to the cycle by measurement (recommendation [2026-11-07-rec-scheduler-walk.md](../project/2026-11-07-rec-scheduler-walk.md) ▸ Costs and Appendix, re-measured by its breaker). `python3 spikes/s1/s1.py sched WORKDIR cw11,cw64,cw64p,cw64l` (after `mkdir WORKDIR/.gbcli`) measures `SchedBegin..SchedEnd` over 60 iterations; minus 4 M per stub body, the walk costs **239** at the platformer's 11 trails (cw11, raw 267), **1,030** at S1's 64-trail mix (cw64, raw 1,138–1,225), 1,605 when every handler of its 24-slot pool waits (cw64p, raw 1,713–1,800; over the 1,500 limit, which `ldh budget` reports), and 1,402 with the pools looped (cw64l, raw 1,510–1,597). For example cw11 = 29 + scene (3 + 18 + 2 × 11) + hero (20 + 6 + 18 + 19) + 2 walkers × (20 + 6 + 26) = 239.

**Suspension** (T16; 04 §5). In a scene with a suspend, phase 3 opens with CW_SUSP: one test of `wSuspend`, which branches to a second straight-line walk, `Phase3S_<scene>`, when any suspension is active. The second walk is the first with every trail that cannot run while suspended left out, known statically: for `suspend others`, only the issuing script's block (below); for `suspend <pools or kinds>`, every owner outside the named set. Where more than one suspend set can be active (nested suspensions union, 04 §5), each trail or slot group whose fate differs between them is wrapped in a CW_SUSP guard on its bits. (Errata 2: was a per-pool test in the slot loop, stated as 7 M a pool and in fact 8: `ld a, [nn]` 4 + `and n` 2 + `jr nz` 2.)

*Bits and the union* (Errata 3). Each lowered suspend site has its own static bit; a task's site is lowered once per call site (T18), so each call site has its own. A kind's site keeps its bit in every scene, so the compiler numbers the bits so that no two sites that can run in one scene share one; up to 8 fit `wSuspend`'s one byte, and more make it n bytes in one page, tested by CW_SUSP's n-byte form. T16 sets and clears only its own bit, so the set active is the union of the sites inside their bodies (04 §5), and an inner suspension's end leaves an outer one in force. `wSuspend`, every `wSuspN_k` and `wSuspOwner` live in the scene union, so a `goto` from inside a body, which aborts the issuing trail before its clear (04 §3), leaves none set in the new scene.

*The second walk for `suspend others`* (Errata 3: was "only the issuing trail and its fork branches' records", and a pooled actor's `suspend others` had no row: its slot is not static, a table defect). The walk holds one block per script that contains an `others` site (its own or in a task it awaits): the script's trail and its fork branches' records, guarded on the bits of every `others` site in that script, so sites nested in one script visit its records once. The block's owner is static (`ld de, n`, 3) for the scene or a single actor. For a pooled kind it is the slot that issued: T16 stores the slot base in `wSuspOwner` (one word, its two bytes in one page) before it sets the bit, and the block loads it with CW_SUSP owner (8) and needs no slot test, since the issuer is live while its body runs (a `kill` inside the body is open, below). One word serves every pooled `others` site because only one script can be running inside `suspend others` bodies at a time (below), and a nested site in that script stores the same base.

*When one site nests within itself.* A site can be inside its body on two activations at once only if its code runs on two owners: the call graph is acyclic (03 ▸ Callables), so it cannot recurse; a task's call sites are separate sites; and a trail is one activation, which must leave the body (clearing the bit) before it can reach the site again, while a waiting handler fires only while its trail is null (K8). On two owners, it can happen in a kind with more than one slot: for `suspend <pools or kinds>`, slots outside the named set keep running, so two of them can be inside the same body, and the first to finish would clear a bit the second still needs. Those sites count their activations (`wSuspN_k`, T16) and clear the bit only when the count returns to 0; the count is at most the pool's capacity, which fits a byte. For `suspend others` it cannot happen once the suspension is in force, since every other slot is frozen.

*No row: two `others` issuers at once* (Errata 3; an open design question, reported, not a table defect). The second walk is chosen by CW_SUSP at the top of phase 3, so a suspension takes effect from the next tick's phase 3 (as in S2's interpreter, `spikes/s2/interp.py`, which reads its suspender once per tick), and an owner later in the walk can reach its own `suspend others` in the same tick, including a second slot reaching the same site. 04 §5's union of the two freezes then freezes both issuers, which no game means; S2's interpreter instead overwrites the earlier issuer with the later, so the earlier stays frozen until the later's body ends and then runs on inside its own body unsuspended. 04 §5 does not say which holds, nor whether 04 §7's cut table's "suspended from here" means the rest of the tick; until it does, a lowering cannot be chosen. Likewise open: a `kill` of the issuing actor inside its body ends its trail before T16's clear, and 04 does not say whether a kill runs `finally` or ends the suspension, so the bit (and in S2's interpreter, its suspender) stays set.

**Pool stride.** A slot of `S` bytes uses stride `S` when the whole pool fits in one page from its start; otherwise the stride is `S` rounded up to a power of two and the pool starts on a multiple of it, so CW_POOL's `add STRIDE` / `inc d` never lands a slot across a page. CW_SLOT names each slot's absolute address, so the stride costs it nothing. The padding is reported per pool.

**`wait N` and `every N` timers** count in their T record at the trail's own turn (CW_T), so a suspended owner's timers pause with it (04 §5): the second walk does not visit them. 04 §3's "count-down is in phase 2" is satisfied because the count happens before the trail's turn in the same tick and depends on nothing earlier in phase 3. A count that reaches 0 resumes in the same tick (CW_T due, 39).

> **Retired (Errata 2).** The runtime walk frozen here under SHA-256 `79e5e674…` and lowered by S1 (`SchedWalk` with `SchedResume`, `SchedNull` and `SchedTimer`, entered per owner with `HL` at its trail table; still in `spikes/s1/include/rt.inc` for S1's pong, plat11 and syn64 ROMs), its per-pool slot loop, and the per-pool `wSuspend` test. Its costs were: resumed 35, null 13, counting 35, due 51, the sentinel 11; per live slot 36 around its walk, stated as "+1 on a page crossing" (it is 0: `jr nc` taken 3 = not taken 2 + `inc d` 1), per free slot 17, per pool 5 setup and "+7" for the suspend test (it is 8). S1 measured it at 498 M at 11 trails and 2,933 at 64 against limits of 400 and 1,500 (S1 finding; the recommendation ▸ Appendix corrects the finding's 2,929).

## 10. Runtime routines the rows call (costs measured in S1, not frozen as asm)

`__spawn`, `__divmod8s`/`u`, `__mul8u`, `__rand_*` (`Rand0`), `__range` (`Range`), `__fmt_u8`, `__strcpy`, the phase-4 collision pass (AABB per ordered pair, entering `on hit` handlers with `DE` = the owner and `hT6` = the other's slot index: a D handler by a direct call with no idle test, a waiting one only while its trail is null; Errata 2), the phase-5 lifecycle pass (pending kills freed, gen + 1; reserved spawns made live; `wNextScene` applied: the old scene's trails' `finally` blocks, the union cleared, the new scene's records initialized), the phase-6 shadow-OAM build, and the phase-1 joypad latch (`hHeld`, `hPressed`, `hReleased`). Their code is in `spikes/s1/include/rt.inc`; their cycles are reported by S1 per call, and a change to them is not a change to this table.
