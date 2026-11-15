# Game Boy optimizations: research for stage 4 (2026-11-15)

Web research requested by Ben on 2026-11-11 (job `5lqJZQ`, first note): Game Boy-specific tricks and optimizations to use as inspiration for stage 4's LIR passes, lowering patterns, hardware layer and data layout. Read against design part 06 (▸ Optimization passes over LIR, ▸ Interrupts, ▸ Data layout), `spikes/patterns.md`, and S3's hardware layer (`spikes/s3/include/hwlayer.inc`, findings `project/2026-11-07-spike-s3ab-vblank.md` and `-s3cd-stat.md`).

**How to read the numbers.** Cycle figures are in M-cycles (M; 1 M = 4 dots at normal speed). **[S: n]** means the figure is in source *n* of the sources list. **[D: n]** means it is derived (summed) from per-instruction costs in source *n*, normally the gbdev opcode table [1], which the pret wiki [3] agrees with everywhere I checked. **[U]** means unsourced: my own reading or recollection, not checked against a source, to verify before relying on it. The frame is 70,224 dots = 17,556 M [S: 2]; R7's budget is 60% of that, **10,534 M** a tick. VBlank is 10 lines × 456 dots = 4,560 dots = **1,140 M** [S: 2].

## Summary: the ten that pay most

Ranked by expected payoff against R7's main-thread budget (10,534 M a tick), then against the VBlank budget B. "New" means not already in 06 or the pattern table; "confirms" means the research supports something already planned.

1. **Inlining and specialization (confirms 06 passes 1 and 2).** A `call` + `ret` costs 6 + 4 = 10 M and 4 bytes before any argument traffic [S: 1, 3]; GBDK's own guidance is to keep argument counts small, inline short functions and avoid deep call chains [S: 6]. S7's 50 to 180 M per call already says this is the biggest lever; nothing found contradicts the order.
2. **Register-content tracking across pattern rows (new; backend peephole).** The pattern table charges each operand its prologue (A1: `ld h,d / ld a,e / add k / ld l,a`, 5 M) every time. Knowing what HL, A and the flags already hold lets consecutive accesses to one record reach the next field by `inc l` (1 M) or `ld a,l / add d / ld l,a` (3 M), and skips reloading a value just stored. This is the cheap end of what SDCC does with its optimal allocator [S: 8, 9]. Applies in the backend's instruction selection, after the pattern table; target-specific, so not one of 06's target-neutral passes.
3. **Absolute addressing for owners at a static address (new; lowering patterns and pass 2).** A field of a singleton owner (the scene record, a kind that is not pooled) has a link-time address, so a read is `ld a,[nn]` (4 M, 3 B) or, in HRAM, `ldh a,[n]` (3 M, 2 B), against A1 + `ld a,[hl]` = 7 M [D: 1]. A pooled slot's address is a run-time value, so the DE convention stays for pooled code paths; item 2 is what cuts their cost.
4. **An SM83 peephole pass (new; backend).** The well-known rewrites, each 1 to 6 M and 1 to 2 bytes: `xor a` for `ld a,0`; `or a` for `cp 0`; `jp f` for `call f / ret` (saves 6 M); `ret cc` for a branch around `ret`; `reti` for `ei / ret`; `dec a / jr z` chains for `cp 1 / cp 2 …`; `sbc a / and / add` to select a constant by carry; `rlca / jr c` for a sign test; `ld [hl],n` for `ld a,n / ld [hl],a`; `inc [hl]` for load-inc-store (saves 2 M); `swap a / and $0F` for `>> 4` [S: 3]. Each is small; across a tick of a few thousand instructions they add up to an estimated 5 to 10% [U].
5. **Fallthrough block layout and `jr` relaxation (new; backend).** `jr` is 3 M taken and 2 M not taken, 2 bytes; `jp` is 4 M (3 not taken), 3 bytes [S: 1]. Ordering blocks so the likely branch falls through, and choosing `jr` whenever the target is within −128..+127 bytes, saves 1 M per branch plus the removed unconditional jumps [S: 3]. RGBDS does not relax `jp` to `jr` for us, so the emitter must know addresses [U].
6. **Hot `var`s in HRAM (extends the pattern table's `tmp` class).** `ldh` is 3 M and 2 B against `ld [nn]`'s 4 M and 3 B [S: 1, 3]; `ldh [c],a` is 2 M, 1 B [S: 1]. HRAM has 127 bytes [S: 2], of which the DMA routine, the latches and `hT0..hT7` take some. A build-time placement by static access count (or by `ldh measure` profile) moves the most-touched globals there.
7. **Data stored in the order the copy wants (confirms the Moertel lesson; the build).** The VBlank queue already uses pop records and a threaded `ret` dispatch (S3). Further: (a) **ROM-indirect entries** for data that is constant at build time (tile graphics, `animtiles` frames, font glyphs), where the entry holds a source pointer and the drain pops straight from ROM, as pokered's `VBlankCopy` does [S: 10, 11], saving the main thread's append copy (about 5 M a byte [D: 1]); (b) **a stride-32 column copier** for the streamer's map columns (`pop bc / ld [hl],c / add hl,de / ld [hl],b / add hl,de`, 11 M per 2 tiles = 5.5 M a tile [D: 1]) so a column is one entry, not 18; (c) **fill entries** (`ld [hl+],a`, 2 M a byte [S: 1]) for clears and runs.
8. **OAM: tail clear and a page-aligned shadow build (confirms 06 lever (c)).** Shadow OAM in WRAM at a page boundary, written with `ld [hl+],a` or `inc l` (no 16-bit increments, so no OAM-bug exposure even by accident), clearing only the entries past the last one drawn, and hiding an entry by its Y byte alone (1 write instead of 4) [U for the gain]. DMA itself is a fixed 160 M [S: 4].
9. **Page-aligned tables, split into low and high byte tables (new; the build).** A 256-entry table aligned to a page is indexed with `ld h,HIGH(t) / ld l,a` (3 M) and needs no 16-bit add; a word table split into `t_lo` and `t_hi` on consecutive pages reads entry `a` as `ld l,a / ld h,HIGH(t_lo) / ld e,[hl] / inc h / ld d,[hl]` (8 M, 256 entries) against a word table's `add a / ld l,a / ld h,HIGH(t) / ld a,[hl+] / ld h,[hl] / ld l,a` (9 M, 128 entries) [D: 1]. The pattern table already page-aligns `pool_addr_tbl` (K5); the same rule fits jump tables, sine tables, period tables and `tileprops`.
10. **`rst` for the most frequent runtime calls (new; backend and runtime).** `rst` is 4 M and 1 byte against `call`'s 6 M and 3 bytes [S: 1]; pokecrystal spends its eight vectors on FarCall, Bankswitch and JumpTable [S: 12]. Candidates by call count in a tick: the reference resolver (K5), the bank trampoline, `__spawn`, and a field-address helper if one exists. The VBlank vector at $40 and STAT at $48 take two of the eight slots; $00 to $38 are free [S: 5].

Ranked lower, with reasons in the detail: bool packing (a RAM lever, slightly slower per access), compiled-tile push slides (3.5 M a byte but double ROM and a banked call inside the VBlank handler), HBlank draining (06's noted lever; costly in CPU and conflicts with the STAT schedule), moving OAM DMA under a sprite-free HUD (speculative, unverified), self-modifying code (small gains, hard to test).

## The Moertel note, checked

The job note of 2026-11-11 summarizes Tom Moertel's 2013 article and reads it for the SM83. Checked against the article on 2026-11-15 [S: 15]:

- **Correct:** a Motorola 6809; `PULS` from the source tile through S and `PSHU` to the screen through U; 7 bytes a pair (D, X, Y, DP); source stored pre-mangled; interrupts pushing onto S corrupted the source tiles; the fix swapped S and U, so the hardware stack was the destination, and drew from high addresses to low, so each next tile overwrote the damage.
- **To correct:** "2893 to 1689 cycles per tile **against unrolled code**" is loose. The article's chain is: naive loop 157 cycles a row; fully unrolled 120; a friend's unrolled version with offset addressing 98 a row and **2,893 a tile**; the stack version 66 a row with 6-byte pairs, 56 with 7-byte pairs, and **1,689 a tile** with four rows a pass. The baseline was the best unrolled version, not plain unrolling.
- **The SM83 reading holds, with three refinements.**
  1. **The pop slide is real and is already built.** pokered's `TransferBgRows` is commented "unrolled loop and using pop for speed": `pop de / ld [hl],e / inc l / ld [hl],d / inc l`, 9 M per 2 bytes = **4.5 M a byte** [S: 10; D: 1]. ISSOtm's VBlank sample does the same through A (`pop de / ld a,e / ld [hli],a / ld a,d / ld [hli],a`, also 9 M) and caps a pass at 14 tiles [S: 13]. S3's `CopyEvenTop`/`CopyOddTop` in `hwlayer.inc` are this loop, with records dispatched by `ret` through their first word (threaded code). So the note's "unverified against our drain's measured cost; check before building" is settled: S3 built it, and the drain's charge model (E = 5, B = 170) was measured on it.
  2. **The SM83 analog of the article's fix is a push slide, and the Game Boy does not need the fix.** With SP as the *destination* and data held in registers or as immediates (`ld bc,nn / push bc`, 3 + 4 = 7 M per 2 bytes = 3.5 M a byte [D: 1]), an interrupt would push below SP, onto bytes not yet written, exactly Moertel's self-repairing order. But the Game Boy has no non-maskable interrupt: nothing is serviced unless IME is set [S: 5], and dispatch clears IME [S: 5], so the VBlank handler's steps 1 to 4 (IME off, 06 ▸ Interrupts) can borrow SP with no corruption at all. The rule for LoadHigh is "SP is borrowed only with IME off", not a drawing order.
  3. **A hazard the article does not have: popping from ROM.** If an interrupt ever fired while SP pointed into ROM, its pushes would be writes to $0000 to $7FFF, which are MBC registers: a RAM enable, a bank switch [S: 14]. pokered pops tiles straight from ROM, safely only because the handler runs with IME off [S: 10, 11]. Any ROM-indirect entry (summary item 7a) inherits that rule.

## Detail

### 1. SM83 idioms and costs

All figures from the gbdev opcode table [S: 1] unless marked; the pret pokecrystal wiki [S: 3] gives the same numbers and is the best single list of rewrites.

| idiom | instead of | M | bytes | notes |
|---|---|---|---|---|
| `xor a` | `ld a,0` (2 M, 2 B) | 1 | 1 | clobbers flags (Z = 1, C = 0) [S: 3] |
| `or a` / `and a` | `cp 0` (2, 2) | 1 | 1 | [S: 3] |
| `ld a,[hl+]`, `ld [hl+],a` | `ld a,[hl] / inc hl` (4, 2) | 2 | 1 | only through A; OAM bug if HL is in $FE00–$FEFF in mode 2 on DMG [S: 7] |
| `inc l` | `inc hl` (2 M) | 1 | 1 | only when the low byte cannot overflow: page-aligned or page-safe data [S: 3]; the pattern table already relies on this for record fields (§1 Widths, A2) |
| `jr` | `jp` (4 M; 3 not taken; 3 B) | 3 taken, 2 not | 2 | range −128..+127 [S: 1, 3] |
| `jp hl` | — | 1 | 1 | dispatch through a computed address [S: 1] |
| `rst n` | `call` (6 M, 3 B) | 4 | 1 | 8 vectors at $00–$38 [S: 1, 12] |
| `ret cc` | `jr cc / ret` | 5 taken, 2 not | 1 | [S: 1, 3] |
| `call cc` | `jr cc / call` | 6 taken, 3 not | 3 | [S: 1, 3] |
| `jp f` (tail call) | `call f / ret` (10 M, 4 B) | 4 | 3 | saves 6 M [S: 3] |
| `reti` | `ei / ret` (5 M) | 4 | 1 | [S: 3] |
| `ldh [n],a` / `ldh a,[n]` | `ld [nn],a` (4 M, 3 B) | 3 | 2 | HRAM and I/O, $FF00–$FFFF [S: 1, 3] |
| `ldh [c],a` / `ldh a,[c]` | `ldh [n],a` | 2 | 1 | C holds the low byte [S: 1] |
| `ld [hl],n` | `ld a,n / ld [hl],a` (4 M, 3 B) | 3 | 2 | [S: 3] |
| `inc [hl]` / `dec [hl]` | load, `inc a`, store (5 M, 3 B) | 3 | 1 | [S: 3] |
| `bit n,[hl]` | `ld a,[hl] / and m` (4 M) | 3 | 2 | [S: 1] |
| `set n,[hl]` / `res n,[hl]` | `ld [hl],1` (3 M) | 4 | 2 | a packed write costs 1 M more than a byte store [S: 1] |
| `add hl,rr` | 8-bit pair add (6 M) | 2 | 1 | the only 16-bit add; sets C, not Z [S: 1, 3] |
| `add a` | `sla a` (2 M) | 1 | 1 | [S: 3] |
| `swap a / and $0F` | four `srl a` (8 M) | 4 | 4 | `x >> 4` [S: 3] |
| `rlca / sbc a` | compare and branch | 2 | 2 | sign-extend A into a byte of 0/$FF [S: 3] |
| `pop rr` | two `ld a,[hl+]` + moves | 3 | 1 | 1.5 M a byte read [S: 1] |
| `push rr` | two stores | 4 | 1 | 2 M a byte written [S: 1] |
| `ld sp,hl` | — | 2 | 1 | SP load for a slide [S: 1] |
| `ld sp,nn / pop hl / ld sp,hl` | four loads + `ld sp,hl` (12 M) | 8 | 5 | restore a saved SP [S: 3] |

**8-bit against 16-bit.** The SM83 has 16-bit `inc`, `dec`, `add hl,rr`, `ld rr,nn`, `push` and `pop`, and nothing else: no 16-bit compare, subtract, or add other than into HL [S: 1]. A 16-bit compare is a `ld a,l / sub e / ld a,h / sbc d` chain, 4 M against an 8-bit `cp`'s 1 to 2 [D: 1]. This is what 06's pass 3 (8-bit loop-test narrowing) exploits, and GBDK's guidance is the same: "Use 8-bit values as much as possible" and prefer unsigned, "generally more efficient, especially when comparing two values" [S: 6].

**Loop unrolling.** A counted loop's overhead is `dec c / jr nz` = 1 + 3 = 4 M an iteration [D: 1]; for a byte copy (`ld a,[hl+] / ld [de],a / inc de`, 6 M) that is 40% overhead. Unrolling by N divides it by N at N times the code. Jumping into the middle of an unrolled block (Duff's device), as S3's copiers do ("an entry jumps in 5 bytes of code per pair above the end"), gives any length with no loop at all.

**Self-modifying code.** Code in WRAM or HRAM can be patched: an immediate operand rewritten (`ld a,n` at 2 M against `ldh a,[n]` at 3 M), or a jump target rewritten to make a dispatch free [U]. The gains are 1 M per use, and the code must be copied to RAM at boot; the only place SMC clearly pays on the Game Boy is the OAM DMA routine, which must run from HRAM anyway [S: 4]. Not recommended for edition 1: it is hard to reason about in the oracle, and the layout map would have to describe code addresses.

### 2. VRAM copy techniques and how much fits a VBlank

VRAM is blocked to the CPU only in mode 3; OAM in modes 2 and 3 [S: 2]. Mode 2 is 80 dots, mode 3 172 to 289, mode 0 (HBlank) 87 to 204, a line 456 [S: 2].

| technique | M a byte | conditions | sourced |
|---|---|---|---|
| byte loop `ld a,[hl+] / ld [de],a / inc de / dec c / jr nz` | 10 | any | [D: 1] |
| unrolled `ld a,[hl+] / ld [de],a / inc e` | 5 | destination page-safe | [D: 1] |
| **pop slide** `pop bc / ld [hl],c / inc l / ld [hl],b / inc l` | **4.5** | IME off, SP saved; destination page-safe | [D: 1; S: 10, 13] |
| immediate stores `ld [hl],n / inc l`, or `ld a,n / ld [hl+],a` | 4 | data known at build time; 2 to 3 ROM bytes a data byte | [D: 1] |
| **push slide** `ld bc,nn / push bc` (SP at the destination's end) | **3.5** | IME off; data known at build time; 2 ROM bytes a data byte; writes high to low | [D: 1] |
| fill `ld [hl+],a` | 2 | one repeated value | [S: 1] |
| push of a preloaded pair | 2 | two repeated values | [D: 1] |
| stride-32 column `pop bc / ld [hl],c / add hl,de / ld [hl],b / add hl,de` | 5.5 | map column; DE = 32 | [D: 1] |
| OAM DMA | 1 (160 M for 160 B) | OAM only; CPU in HRAM | [S: 4] |
| HBlank copy, halt-synced to mode 0 | 8 bytes a line | mode 0 + next mode 2 is at least 165 dots; an 8-byte copy is 144 dots | [S: 16] |
| GBC HDMA (reference only) | 0.5 (8 M per 16 B) | CGB only; not guaranteed on MBC1–3 | [S: 17] |

**What a VBlank holds.** S3 measured the drain starting 322 to 351 M into VBlank (after dispatch, DMA and the register restore) and ending by 1,153 M at B = 170 [S3 findings]. At 4.5 M a byte, roughly 800 M of copying is about 180 bytes or 11 tiles of pure data; with per-entry costs, B = 170 charged bytes. ISSOtm's sample caps one pass at 14 tiles (224 bytes) [S: 13]; pokered splits tile loads into 8 tiles a frame (`CopyVideoData`: "This takes c/8 frames") and a BG map transfer into thirds (6 rows of 20 tiles a frame) [S: 10, 11]; the Glitch City wiki notes that even with pop, copying the whole 360-tile map in one VBlank is infeasible [S: 18]. LoadHigh's B = 170 is in line with what commercial code achieved.

**Levers on B, in order of payoff.**

- **Per-entry overhead before per-byte speed.** E = 5 byte-equivalents is about 22 M an entry [I: 5 × 4.5]. For single-tile `settile` writes and text, the entry overhead is five times the data. Grouping adjacent writes (one entry for a run of tiles in one row, which the shaping function may already do) and the stride-32 column copier for streaming (one entry, 18 tiles at 5.5 M each = 99 M, against 18 entries of 1 + E charge = 108 charged bytes ≈ 486 M) are the large wins [D: 1; U for how the streamer queues today: 05 ▸ Camera and streaming says "18–32 bytes, inside B" a column, which suggests one entry; verify].
- **ROM-indirect entries.** Constant tile data need not be copied into the queue by main code (about 5 M a byte in the append, [D: 1]) and then out again; an entry can hold `(bank, source, destination, length)` and the drain pops from ROM, as pokered does [S: 10, 11]. Cost: the drain switches banks, which 06 ▸ Bank-switch protocol allows only for the audio tick; it would need the same `wCurBank` discipline. Payoff: on the main thread, not on B.
- **Shrinking the pre-drain overhead.** Each 4.5 M cut before the drain is one more byte of B. The register restore can use `ldh [c],a` from HRAM shadows (`ldh a,[hShX] / ldh [rX],a` is 6 M a register, against 4 + 3 = 7 M from WRAM) [D: 1]; nine registers save about 9 M, 2 bytes of B. Small.
- **Push slide for compiled tiles.** 3.5 M against 4.5 M a byte is 22% more data a VBlank for build-time data, at twice the ROM and with the code in a ROMX bank. Worth it only if `animtiles` or seamless streaming measure as the binding constraint.
- **HBlank draining.** 06 notes it as the lever "if B measures too small". Pan Docs' figure is 8 bytes a line, halt-synced [S: 16]. Each line costs an interrupt (5 M dispatch [S: 5]) plus the handler's save and restore, and enabling the mode 0 source alongside LYC runs into STAT blocking: the sources are ORed and only a rising edge interrupts, so an LYC on a line whose mode 0 already holds the line high is lost [S: 19]. Low payoff for the complexity; keep it parked.
- **OAM DMA under a sprite-free HUD (speculative).** 06 disables objects above a top HUD's split. Pan Docs says DMA during modes 2 and 3 only hides or garbles objects on the lines it overlaps [S: 4]; if objects are off on those lines, DMA could move out of VBlank into the HUD's first two lines and give the drain 160 M more (about 35 bytes of B). The CPU still waits in HRAM, so the frame's total cost does not change. **Unverified**: needs a gbcli test and a hardware check.

### 3. OAM DMA and shadow OAM

DMA copies $XX00–$XX9F to OAM in 160 M; on DMG the CPU can reach only HRAM meanwhile, so the routine and its wait live in HRAM: `ld a,HIGH(src) / ldh [$FF46],a / ld a,40 / .wait: dec a / jr nz,.wait / ret`, the loop 40 × 4 = 160 M [S: 4]. Pan Docs advises disabling interrupts or running it in the VBlank handler, and starting it in mode 1 [S: 4]. 06 step 2 and S3's `hOAMDMA` (8 bytes) match this exactly; the research confirms the design.

Whether I/O registers ($FF00–$FF7F) are reachable during DMA, which would let the register restore or the sound step overlap the 160 M wait, is **not stated** in Pan Docs' DMA page (it says HRAM only) [S: 4]. Treat as no until tested.

The shadow OAM build (phase 6) is main-thread cost per visible object. Keeping the shadow page-aligned (DMA requires $XX00 anyway [S: 4]) means every write can use `ld [hl+],a` or `inc l` with no carry. 06's lever (c), the tail clear, fits common practice: clear only `old_count − new_count` entries, writing Y = 0 (an object with Y = 0 is off-screen [U: Pan Docs OAM page, not fetched]) rather than all four bytes.

### 4. STAT and LY interrupts, raster effects, latency

- **Dispatch** is 5 M (2 wait, 2 push PC, 1 set PC); IME is cleared on dispatch; `ei` takes effect after the next instruction [S: 5]. The current instruction finishes first, so the worst case adds the longest instruction (6 M for `call`) [D: 1]; plus a `halt` exit if the CPU was halted [U]. ISSOtm's raster gist gives "between 5 and 12 cycles" for an LYC dispatch [S: 20].
- **Where the write must land.** Mode 3 can last up to 289 dots, 72 M [S: 2]. A split handler entered at the start of the line must wait out mode 2 and mode 3 before writing WX or LCDC; ISSOtm budgets "at least 72 − 16 = 52 cycles" of wait after a 16-cycle entry and warns that effects on consecutive lines can end late after a busy line (up to about 25 M of slip) [S: 20]. 06's split entry at line 8N − 1, with its busy-wait, is this pattern.
- **STAT blocking.** Several STAT sources are ORed into one line and only a rising edge requests an interrupt; two consecutive modes enabled together give no second interrupt [S: 19]. Hazard for any design that mixes LYC with mode 0 interrupts (HBlank draining).
- **DMG STAT write bug.** Writing STAT on DMG can raise a spurious STAT interrupt (acts as $FF for one M-cycle) [S: 21]. The hardware layer should write STAT with the STAT bit of IE clear, or clear IF's STAT bit after the write [U for the remedy].
- **Main-thread `di` sections delay a split.** 06 keeps the long IME-off work inside VBlank, which is what makes the line-7 split land; the backend must keep every main-code IME-off region short (the pattern table has none today that I found) [U].
- **Commercial practice.** Link's Awakening's main loop computes register values into RAM and the VBlank handler applies them and loads tiles; the main loop `halt`s and polls a flag set by the VBlank handler, and defers tile loads to the next frame rather than overrun [S: 22]. That is 06's `hFrameReady` and tick-ready flags.

### 5. Hazards

| hazard | condition | consequence | LoadHigh exposure |
|---|---|---|---|
| **SP borrowed with IME set** | any slide | an interrupt pushes PC into the source or destination | none while slides run in VBlank steps 1–4 (IME off) [S: 5]; a rule for the backend: no slide in main code without `di` |
| **Popping from ROM** | SP in $0000–$7FFF with an interrupt | pushes become MBC register writes | ROM-indirect entries; same IME-off rule [S: 14] |
| **OAM corruption bug** | DMG (not CGB/AGB); mode 2; `inc rr`/`dec rr`, `ld [hl±]`, `push`/`pop`/`call`/`ret`/`rst` with the 16-bit register's value in $FE00–$FEFF, *whether or not memory is accessed* [S: 7] | OAM rows corrupted until the next DMA | any 16-bit counter or pointer in BC/DE/HL whose value passes through $FE00–$FEFF (as `i16`, −512 to −257) while stepped by `inc rr`; the stack must never sit there. The next frame's DMA repairs OAM, so the effect is a one-frame glitch, longer on a lag frame. Lowering rule: step `i16` values by 8-bit `add`/`adc`, not `inc rr`, or accept the glitch [U for frequency] |
| **HALT bug** | `halt` with IME = 0 and `IE & IF ≠ 0` | the next byte is read twice; with `ei` just before, the interrupt returns to the `halt` [S: 23] | the main loop's wait and the LCD-off path; emit `halt` only with IME = 1, or follow it with `nop` [U for RGBDS's current default on inserting `nop`] |
| **VRAM/OAM lockout** | VRAM in mode 3, OAM in modes 2 and 3 [S: 2] | writes dropped, reads $FF | every write goes through the queue or the LCD-off flush, by design |
| **DMA** | CPU outside HRAM during DMA on DMG [S: 4] | reads garbage | the HRAM routine, as built |
| **STAT write bug, STAT blocking** | above | spurious or lost interrupts | the STAT schedule [S: 19, 21] |
| **MBC1 bank quirks** | writing 0 to $2000 gives bank 1; banks $20/$40/$60 read as $21/$41/$61 [S: 14] | wrong bank | if the build targets MBC1, the bank fitter must skip those banks; MBC5 has a 9-bit bank number split over $2000–$2FFF and $3000–$3FFF and bank 0 is selectable [S: 24] |

### 6. Banking and trampolines

MBC5 selects a bank with one write to $2000–$2FFF (the 9th bit at $3000 only for more than 256 banks) [S: 24]; MBC1 with one write to $2000–$3FFF for banks below $20 [S: 14]. A write is `ld [$2000],a`, 4 M [S: 1]. A far call through a ROM0 trampoline costs: save the current bank (`ldh a,[hCurBank] / push af`, 7 M), write the new bank to the shadow then the MBC (06's order; about 7 M), `call` (6), and on return `pop af` and the two writes again (about 10 M): roughly **30 M per far call** plus the call itself [D: 1]. pokecrystal puts `Bankswitch` and `FarCall` on `rst` vectors to shave the call [S: 12]; GBDK's banked calls go through a ROM0 trampoline that saves and restores the bank and pass every argument on the stack [S: 6].

For R7, this argues for **placing every tick's code in ROM0 plus one bank per scene** (fill ROM0 with the runtime, the walk and the hottest procs; put a scene's procs together), so that no far call happens inside a tick. This belongs to the backend's bank fitter (06 says bank fitting is the backend's). `wCurBank` first, MBC second, as 06 already rules, is the standard discipline.

### 7. Data layout

- **Page alignment.** Already used: record fields never straddle a page (§1), pool strides chosen so `inc d`/`add` never lands a slot across a page (§9 Pool stride), `pool_addr_tbl` page-aligned (K5). Extend to every ROM lookup table of ≤ 256 entries (summary item 9) [D: 1; S: 3].
- **Split 16-bit tables into low and high tables** on consecutive pages: 256 entries, `inc h` between halves (1 M), no `add a` doubling (summary item 9) [D: 1].
- **Struct of arrays for pools (considered, not recommended now).** The 6502 habit (field arrays indexed by slot) fits the SM83 only when each field array is page-aligned, which costs a page per field and does not fit 8 KB of WRAM for more than a few fields [U]. The pattern table's AoS records with `DE` as the base and page-safe fields are the better SM83 fit; keep them.
- **Packing bools** (Ben's note of 2026-11-11). Costs, from [S: 1]: a packed read through HL is `bit n,[hl]` (3 M, 2 B), the same as `ld a,[hl] / and a` (3 M, 2 B); a packed write is `set`/`res n,[hl]` (4 M) against `ld [hl],0/1` (3 M); a packed `var` read is `ld a,[nn] / and m` (6 M) against `ld a,[nn] / and a` (5 M). So packing is **a RAM lever that costs about 1 M per write and per absolute read**, with two exceptions that gain: testing or clearing several flags of one owner together (one `and m` or one store for all of them), and pool records that shrink under a page boundary or a power-of-two stride, making CW_POOL's stride smaller. Recommendation: pack only when RAM pressure or the stride rule asks for it; measure bool fields per pool on the corpus first, as the note says.
- **Bool as 0/1 is right for the SM83.** `rrca` moves bit 0 into carry (1 M) and `dec a` sets Z on true (1 M), so a 0/1 bool is as cheap to test as any encoding [D: 1].
- **Pre-mangled data.** Store build-time data in the order and form the drain's copier wants: little-endian pairs for a pop slide; high byte first for a push slide (push writes SP−1, then SP−2) [U]; 2bpp tiles already in VRAM order. The build owns this, not the drain.

### 8. What compilers for 8-bit machines learned

- **Static frames for non-recursive code.** cc65's `--static-locals` places locals in static storage "since the stack is emulated in software, this gives shorter and usually faster code", at the cost of reentrancy [S: 25]; llvm-mos automatically finds non-reentrant functions and gives their frames static storage, and overlaps the zero-page areas of functions that can never be active together [S: 26]; GBDK: "global and static local variables are generally more efficient than non-static locals" [S: 6]. LoadHigh already does this: a script's frame is inside its owner record (patterns §1, `loc`), and LIR has no stack. **Confirms.** The one idea to borrow is llvm-mos's **overlap of frames that cannot be live together** (procs never on the same call path share one static area), which saves RAM, not cycles.
- **Register calling conventions.** SDCC moved its Z80 and SM83 ports from stack arguments to register arguments (`__sdcccall(1)`, default since SDCC 4.2 / GBDK-2020 4.1.0) after Krause's evaluation of thousands of conventions found gains large enough to break the ABI [S: 6, 27]. **Confirms 06 pass 4.** (The exact SM83 register assignment, which I recall as A or DE for the first argument and A/BC for the return, is **[U]**: the manual's section 4.5.1.1 could not be read here.)
- **Register allocation.** SDCC's Z80-family ports use Krause's optimal polynomial-time allocator on tree decompositions, bounded by `--max-allocs-per-node` (GBDK recommends 50,000 for user code; the gain over `--opt-code-speed` is "much" larger) [S: 6, 8, 9]. LoadHigh's LIR has no registers and the pattern table chooses per op; summary item 2 (register-content tracking) gets part of the benefit without an allocator. A real allocator over a block's ops is the next step if item 2 is not enough.
- **Avoid multiply and divide.** No SM83 instruction; GBDK: "Minimize use of multiplication, modulo with non-powers of 2, and division with non-powers of 2", with powers of two strength-reduced to shifts and masks [S: 6]. A strength-reduction rule belongs in 06's constant folding (pass 5) or the peephole: `* 2^k` as `add a` chains, `/ 2^k` unsigned as `srl` or `swap / and`, `% 2^k` as `and` [S: 3, 6].
- **Pointer walking over arrays of records** ("use an advancing pointer … to loop through arrays of structs") [S: 6]: the compiled walk's `add STRIDE / inc d` already does this.

### 9. Where each technique lands in LoadHigh

| technique | LIR pass (target-neutral) | backend selection / peephole | hardware layer | build / data layout |
|---|---|---|---|---|
| inlining, specialization, folding, narrowing, register args | 06 passes 1–5 (planned) | | | |
| register-content tracking, HL reuse | | new | | |
| absolute addressing for static owners | specialization (pass 2) marks the owner static | new pattern rows | | link-time addresses |
| SM83 peephole list, fallthrough, `jr` relaxation | | new | | |
| hot vars in HRAM | | | | new placement step |
| `rst` for hot runtime calls | | new | vectors | |
| strength reduction of `*`, `/`, `%` by powers of two | pass 5 or new | or peephole | | |
| pop slide, threaded `ret` dispatch | | | built (S3) | |
| ROM-indirect entries, column copier, fill entries | | | new copiers | queue shaping (profile) |
| push-slide compiled tiles | | | new | ROM code generation |
| OAM tail clear, page-aligned shadow | | | 06 lever (c) | |
| page-aligned and split tables | | | | new rule |
| bool packing | | | | layout (ldh-ir), measured first |
| banking: hot code in ROM0, scene code together | | | trampoline | bank fitter |
| HBlank drain, DMA under HUD | | | parked / speculative | |

## Sources

Fetched 2026-11-15 unless noted.

1. gbdev, *gb-opcodes* `Opcodes.json` (bytes and T-cycles per instruction; divided by 4 here): https://raw.githubusercontent.com/gbdev/gb-opcodes/master/Opcodes.json (table view: https://gbdev.io/gb-opcodes/optables/). Also RGBDS's gbz80(7): https://raw.githubusercontent.com/gbdev/rgbds/master/man/gbz80.7
2. Pan Docs, *Rendering overview* (mode lengths, 456 dots a line, 154 lines, 70,224 dots a frame, VRAM/OAM access by mode): https://gbdev.io/pandocs/Rendering.html
3. pret/pokecrystal wiki, *Optimizing assembly code*: https://github.com/pret/pokecrystal/wiki/Optimizing-assembly-code
4. Pan Docs, *OAM DMA Transfer*: https://gbdev.io/pandocs/OAM_DMA_Transfer.html
5. Pan Docs, *Interrupts* (dispatch 5 M, IME, `ei` delay, vectors): https://gbdev.io/pandocs/Interrupts.html
6. GBDK-2020 docs, *Coding Guidelines*: https://gbdk.org/docs/api/docs_coding_guidelines.html
7. Pan Docs, *OAM Corruption Bug*: https://gbdev.io/pandocs/OAM_Corruption_Bug.html
8. P. K. Krause, "Optimal Register Allocation in Polynomial Time", CC 2013, LNCS 7791: https://link.springer.com/content/pdf/10.1007/978-3-642-37051-9_1.pdf
9. Krause on comp.compilers, "Modern compilers for ye olde architectures" (SDCC's allocator, `--max-allocs-per-node`): https://compilers.iecc.com/comparch/article/21-10-034
10. pret/pokered `home/vcopy.asm` (`AutoBgMapTransfer`, `TransferBgRows`, `VBlankCopy`, `VBlankCopyDouble`): https://raw.githubusercontent.com/pret/pokered/master/home/vcopy.asm
11. pret/pokered `home/copy2.asm` (`CopyVideoData`, 8 tiles a frame): https://raw.githubusercontent.com/pret/pokered/master/home/copy2.asm
12. pret/pokecrystal `home/header.asm` (rst vectors: FarCall, Bankswitch, JumpTable): https://raw.githubusercontent.com/pret/pokecrystal/master/home/header.asm
13. ISSOtm, "Sample from a VBlank handler to transfer tiles using popslide" (gist): https://gist.github.com/ISSOtm/794d28f3f59645e7966b7dc8bc2afc14
14. Pan Docs, *MBC1*: https://gbdev.io/pandocs/MBC1.html
15. T. Moertel, "A great old-timey game-programming hack" (2013): https://blog.moertel.com/posts/2013-12-14-great-old-timey-game-programming-hack.html
16. Pan Docs, *Accessing VRAM and OAM* (STAT wait loop; halt-synced 8-byte HBlank copy): https://gbdev.io/pandocs/Accessing_VRAM_and_OAM.html
17. Pan Docs, *CGB Registers* (HDMA, 8 M per 16 bytes): https://gbdev.io/pandocs/CGB_Registers.html
18. Glitch City wiki, *AutoBgMapTransfer*: https://glitchcity.wiki/AutoBgMapTransfer
19. Pan Docs, *Interrupt Sources* (STAT line, rising edge, blocking): https://gbdev.io/pandocs/Interrupt_Sources.html
20. ISSOtm, raster handler timing gist (LYC dispatch 5 to 12 cycles, mode 3 up to 72): https://gist.github.com/ISSOtm/c99b525019454d21a769d67c691f8fa4 (its first line says its timings need re-verification)
21. Pan Docs, *LCD Status Registers* (STAT, DMG STAT write bug): https://gbdev.io/pandocs/STAT.html
22. zladx, "Link's Awakening render loop": https://zladx.github.io/posts/links-awakening-render-loop
23. Pan Docs, *halt*: https://gbdev.io/pandocs/halt.html
24. Pan Docs, *MBC5*: https://gbdev.io/pandocs/MBC5.html
25. cc65 manual, `--static-locals`: https://git.applefritter.com/6502/cc65/src/branch/master/doc/cc65.sgml
26. llvm-mos SDK release notes (static stack; zero-page allocation and overlap): https://github.com/llvm-mos/llvm-mos-sdk/releases?page=7
27. P. K. Krause, "Efficient Calling Conventions for Irregular Architectures", arXiv:2112.01397: https://arxiv.org/abs/2112.01397v1 ; SDCC feature request #732 (new convention default for gbz80): https://sourceforge.net/p/sdcc/feature-requests/732/?page=2

**Searched for and not found:** a technical write-up of Snorpung's demos *Is That a Demo in Your Pocket?* (2015) and *Oh!* (2018); the scene.org archive holds only the ROM, a readme and a screenshot, and the readme says only that *Oh!* "relies on real hardware" [https://files.scene.org/view/demos/groups/snorpung/oh_2.zip]. No *20Y* write-up was found either. The demoscene items in this doc therefore rest on Pan Docs, pret and ISSOtm, not on demo write-ups. Not read: SDCC manual §4.5.1.1 (the PDF could not be rendered here); Link's Awakening's VBlank handler source (only the zladx article).
