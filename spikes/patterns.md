# LoadHigh LIR → SM83 pattern table (frozen for S1, S0, S7)

> **Errata (2026-11-07).** Rows **C8, C9, C10 and C11** as first frozen (SHA-256 `826be57b2069884d66473604692a8b8b4b7f72dc4441d02fa0b9c998693b88d1`) applied `xor $80` to the high byte *between* `sbc`s; `xor` clears carry, so the borrow from the lower bytes was lost and `x < imm` was wrong whenever they borrowed. Found by S1 while lowering (finding ▸ D1); only S1 had lowered from the table. The rows now bias the high byte into `B` before the chain: C8 14 M (was 10), C9 and C10 20 M (were 14), C11 + 9 for the high byte's preparation. No other row and no §9 count changed.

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
| T6 | `WaitTicks(n, resume=b)` on trail slot `t` (§8 offsets) | A1 at `t` + `ld [hl], HIGH(b)` / A2 / `ld [hl], LOW(b)` / A2 / `ld [hl], LOW(n)` / A2 / `ld [hl], HIGH(n)` / `ret` | 5 + 3+1+3+1+3+1+3 + 4 = 24 |
| T7 | `Yield(resume=b)` | as T6 with `n` = 0, the timer stores omitted (timer is already 0 whenever the trail runs) | 5 + 7 + 4 = 16 |
| T8 | `WaitUntil(c, resume=b)` | the resume label is `c`'s pure block `b_c`; T7 with `b = b_c`, then **falls into `b_c` at once** (04 §3: a true condition costs 0 ticks); `b_c` ends with `If(c, b, ret)`: `jr cc, b` / `ret` | T7 − 4 + cond + 3 (true) or + 2 + 4 (false) |
| T9 | `WaitEdge(button, resume=b)` (`wait press x`) | T7 to `b_e`, `ret`; `b_e`: `ldh a, [hPressed]` / `and MASK` / `ret z`, fall into `b` | 16; b_e: 3+2+5/2 = 10 false, 7 true |
| T10 | end of a script (`End`) | A1 at `t` + `ld [hl], 0` / `ret` (resume hi = 0 is null) | 12 |
| T11 | end of a handler body | a body with no wait never moved its resume: `ret` (4). A body with a wait: `every frame`, `on press`, `when` trigger: A1 + `ld [hl], HIGH(idle)` / A2 / `ld [hl], LOW(idle)` / `ret` (16); `on hit`/event: as T10 (12) | 4 / 16 / 12 |
| T12 | `Fork(par/race, [b1…bk], join)` | for each branch i ≥ 2 on its own trail `t_i`: A1 + store `HIGH(b_i)`, `LOW(b_i)`, timer 0, 0 (5 + 13); `race`/`par` state byte in the frame (`par`: k − 1 outstanding); then fall into `b1` on the parent trail | 18 (k − 1) + 8 |
| T13 | race branch completes | for each other branch's trail: A1 + `ld [hl], 0` (5 + 3) and its `finally` calls in reverse nesting order; then `jp join` (the join block's waits store to the **parent** trail `t_1`, whatever trail runs it) | 8 per loser + 4 |
| T14 | par branch completes | `dec` the frame counter (A1 + `dec [hl]` = 8); `jr nz` → T10 on this trail; at 0: `jp join` | 8 + 2/3 + … |
| T15 | `GotoScene(s)` | `ld a, s` / `ld [wNextScene], a` / T10 on the issuing trail (04 §3: the trail stops at once) | 6 + 12 |
| T16 | `Suspend(set, body, resume)` | set `wSuspend` to the owner set's bit (scene: `others` = all owners but the issuing trail's; S6), `jp body`; at body end clear it and `jp resume` | 6 + 6 |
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
| K8 | `Emit(e)` | `call e_dispatch` (the compiler's list of `(owner, handler entry)` pairs in order; each entered with DE set and only when its trail is idle) | 6 + per handler 20 |
| K9 | `Text(fmt, at)` | each piece into `wTextBuf` (literal: `ld hl, str` / `call __strcpy`; `u8` piece: `call __fmt_u8` decimal, no padding), then `ld de, $9800 + 32y + x` / `ld hl, wTextBuf` / `ld c, len` / `call QAppendCopy` (S3's API; `push de`/`pop de` around it) | pieces + 22 + queue |
| K10 | `QueueWrite` (settile etc.) | S3's `QAppendCopy`/`QAppendDouble` with `DE` saved | 7 + 9 + queue |
| K11 | `Play(sfx)` | `ld a, id` / `ld [wSfxReq], a` | 6 |
| K12 | `Rand(stream, lo, hi)` | `call __rand_<stream>` (16-bit Galois LFSR, taps $B400, one step per call; 04 §6 names the generator, S2 copies it) → A; range `lo..hi` by `__range`: `(r * (hi−lo+1)) >> 8 + lo` | 6 + 38 + 30 |
| K13 | `Asm(id)` | the block verbatim | as written |
| K14 | `held.x` / `pressed.x` (bool) | `ldh a, [hHeld]` / `and MASK` (Z = false) | 5 |

## 8. The AoS slot layout and the trail record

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
| T | 4 × n + 1 | the trail table: n trail records, then one sentinel byte `$FF` |
| F | Σ | the frame: locals live across a wait (06 ▸ Frames: sequential union, `par` struct, nested task frames), then `when`-edge bits, one byte each |

**Trail record** (06 ▸ Trails, 4 bytes, in this byte order so the null test is the first load): `+0 resume hi`, `+1 resume lo`, `+2 timer lo`, `+3 timer hi`. Resume hi = 0 is the **null** trail (an idle `on hit`/event handler, or an ended script); resume hi = `$FF` is the table's sentinel; every resume label is in ROM, `$0100–$7FFF`. Trails are ordered as 04 §3 walks them: handlers in declaration order, then the main script, then the main script's extra `par`/`race` branch trails in textual order (a `par` of k adds k − 1 records after its parent; nested forks recursively).

**Scene owner record**: the same shape without the 14-byte actor base: `+0` scene id, then the scene's fields, trail table and frame, ≤ 256 bytes and page-safe. The scene's pools follow it in the scene union.

**Pool**: `capacity` slots of the kind's record size `S`, consecutive; a slot that would cross a page boundary starts at the next page instead (the padding is reported). A page-aligned ROM table `pool_addr_tbl` gives each slot's address. A reference `Kind?` is `(slot index, gen)`, 2 bytes.

**Idle trail values** (what a trail holds when its owner starts and between triggers):

| trail of | idle resume | idle timer |
|---|---|---|
| main script | its entry block | 0 |
| `every frame [when g]` | its entry block (the guard is the body's first `If`; false → T11's bare `ret`, 4) | 0 |
| `every N` | its entry | N (counts down in the walk) |
| `on press b` | the edge block `b_e` of T9, then the body | 0 |
| `when c` (edge) | the edge block: evaluate `c`, compare with the frame's edge byte, store, fire on false→true | 0 |
| `on hit K`, event handler | null (entered by phase 4 / `Emit`, never by the walk, and only while null) | 0 |
| a `par`/`race` extra branch | null until T12 | 0 |

## 9. The scheduler walk (phase 3) and the timers

The walk is the runtime's, not a per-op pattern, but its code is frozen here with its cost. 04 §3: the scene, then actors (each pool in declaration order, slots in index order), each owner's trails in table order. A suspended owner is skipped (`wSuspend`).

```
; the scene owner: ld de, scene_rec (3) / ld hl, scene_rec + T (3) / call SchedWalk (6)
; per pool (generated per scene, pools in declaration order):
    ld a, [wSuspend]           ; 4  (only in a scene with a suspend:
    and POOLBIT                ; 2   7 per pool when not suspended)
    jr nz, .pool_done          ; 2/3
    ld de, pool_slot0          ; 3
    ld c, capacity             ; 2
.slot
    ld a, [de]                 ; 2  kind
    add a                      ; 1
    jr z, .next                ; 3/2  free
    jr c, .next                ; 3/2  reserved (spawned this tick)
    push bc                    ; 4
    ld h, d                    ; 1
    ld a, e                    ; 1
    add T                      ; 2  trail table offset
    ld l, a                    ; 1
    call SchedWalk             ; 6
    pop bc                     ; 3
.next
    ld a, e                    ; 1
    add STRIDE                 ; 2
    ld e, a                    ; 1
    jr nc, .nc                 ; 3/2
    inc d                      ; 1
.nc
    dec c                      ; 1
    jr nz, .slot               ; 3/2
.pool_done

; the walk: HL -> first trail record (H = D), DE = owner base
SchedWalk::
    ld a, [hl+]                ; 2  resume hi
    ld b, a                    ; 1
    add a                      ; 1
    jr z, SchedNull            ; 3/2  null
    ret c                      ; 5/2  sentinel ($FF): end of this owner's table
    ld c, [hl]                 ; 2  resume lo
    inc l                      ; 1
    ld a, [hl+]                ; 2  timer lo
    or [hl]                    ; 2  timer hi
    jr nz, SchedTimer          ; 3/2
SchedResume:
    inc l                      ; 1  -> next record
    push hl                    ; 4
    ld h, b                    ; 1
    ld l, c                    ; 1
    rst RST_JPHL               ; 4  (rst $08: jp hl, 1)
    pop hl                     ; 3
    jr SchedWalk               ; 3
SchedNull:
    inc l                      ; 1
    inc l                      ; 1
    inc l                      ; 1
    jr SchedWalk               ; 3
SchedTimer:                    ; HL -> timer hi; nonzero timer: count down
    dec l                      ; 1
    ld a, [hl]                 ; 2
    sub 1                      ; 2
    ld [hl+], a                ; 2
    jr c, .borrow              ; 3/2
    or [hl]                    ; 2   now zero?
    jr z, SchedResume          ; 3/2  reached 0: resume this tick
    inc l                      ; 1
    jr SchedWalk               ; 3
.borrow
    dec [hl]                   ; 3
    inc l                      ; 1
    jr SchedWalk               ; 3
```

Per-trail costs [I, from the counts above]: **resumed** (timer 0) 2+1+1+2+2+2+1+2+2+2 + 1+4+1+1+5+3+3 = **35** plus the body (whose closing `ret` is the body's row); **null** 2+1+1+3 + 3+3 = **13**; **counting, not due** 2+1+1+2+2+2+1+2+2+3 + 1+2+2+2+2+2+2+1+3 = **35**; counting and due this tick: 2+1+1+2+2+2+1+2+2+3 + 1+2+2+2+2+2+3 + 17 = **51** plus the body; table end (sentinel) 2+1+1+2+5 = **11**. Per live slot, around its walk: 2+1+2+2+4+1+1+2+1+6+3 + 1+2+1+3+1+3 = **36** (+1 on a page crossing) plus the sentinel's 11; per free slot 2+1+3 + 11 = **17**; per pool 5 setup, +7 in a scene with a suspend; the scene owner 12 + its walk + 11.

**Pool stride.** A slot of `S` bytes uses stride `S` when the whole pool fits in one page from its start; otherwise the stride is `S` rounded up to a power of two and the pool starts on a multiple of it, so `add STRIDE` / `inc d` never lands a slot across a page. The padding is reported per pool.

**`every N` timers** count in the walk (above), so a suspended owner's `every` pauses with it (04 §5); 04 §3's "count-down is in phase 2" is satisfied because the count happens before the handler's turn in the same tick and depends on nothing earlier in phase 3.

## 10. Runtime routines the rows call (costs measured in S1, not frozen as asm)

`__spawn`, `__divmod8s`/`u`, `__mul8u`, `__rand_*`, `__range`, `__fmt_u8`, `__strcpy`, the phase-4 collision pass (AABB per ordered pair, entering `on hit` trails that are null with `DE` = the owner and `hT6` = the other's slot index), the phase-5 lifecycle pass (pending kills freed, gen + 1; reserved spawns made live; `wNextScene` applied: the old scene's trails' `finally` blocks, the union cleared, the new scene's records initialized), the phase-6 shadow-OAM build, and the phase-1 joypad latch (`hHeld`, `hPressed`, `hReleased`). Their code is in `spikes/s1/include/rt.inc`; their cycles are reported by S1 per call, and a change to them is not a change to this table.
