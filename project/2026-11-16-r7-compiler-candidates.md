# R7's gate closes: flat wide rows and register tracking take the platformer to 59.7% (2026-11-16)

**Two backend changes, both in ldh-gb, bring every one of the platformer's S7 scenarios under R7's gate of 10,534 M-cycles (60% of the 17,556 M frame): the worst, coin8, is now 10,486 M (59.7%, from 12,416, 70.7%), and Sokoban's worst, run600, 7,333 M (41.8%, from 7,677, 43.7%).** The first is a row change, not tracking: the wide rows (W3, C11, the shifts) copied every operand through hWide to keep the carry, which is what the r7-levers finding called "most of what is left in `touch`"; on flat operands (a constant, an absolute place, a temporary) the chain now loads, combines and stores each byte directly. That alone took 1,874 M off coin8. The second is the research's item 2 proper, a register-content tracker over the emitted code, which took 56 M more. The gate holds by 48 M on coin8, so candidates (2)–(5) were not built (the brief's stop rule): they are what the next M-cycles would come from.

> **Corrected (2026-11-16, at integration):** merged with leaf `xuQDza`'s fix (Publish's two stores with interrupts off, +2 M a tick), the combined tree measures coin8 at **10,488 M (59.7%)**, 46 M under the gate, and Sokoban's run600 at 7,335 (41.8%), by `LDH_GBCLI=../gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR [sokoban]` at 579f9cce plus this work. The table below is the branch's own, before that fix.

Job leaf `6VaFD7` (agent regtrack), child of `1n5eTd`. Rulings ▸ Ninety-second round 9 (fallback (a)); research [2026-11-15-gb-optimizations-research.md](2026-11-15-gb-optimizations-research.md); the rows are [patterns.md](../spikes/patterns.md) Errata 71.

## The figures

Gameplay worst tick in M-cycles (tick), each scenario under S7's keys and pokes, by `scripts/r7_figures.py` with every ldh-opt pass (`--passes all`, the default). Each column adds one step to the one before.

| scenario | before (9d559b30) | 1a: flat chains | 1b: one operand through HL, zero bytes | 2: tracking | % frame |
|---|---|---|---|---|---|
| plat run-jump | 11,092 (35) | 9,344 | 9,168 | 9,112 (35) | 51.9% |
| plat stand | 9,150 (293) | 7,710 | 7,546 | 7,484 (293) | 42.6% |
| plat ceiling | 11,166 (28) | 9,418 | 9,242 | 9,186 (28) | 52.3% |
| plat coin8 | 12,416 (8) | 10,718 | 10,542 | **10,486 (8)** | **59.7%** |
| plat goto | 10,621 (31) | 8,725 | 8,537 | 8,471 (31) | 48.3% |
| Sokoban run600 | 7,677 (326) | 7,589 | 7,373 | 7,333 (326) | 41.8% |
| Sokoban p-wall | 3,850 (17) | 3,850 | 3,850 | 3,824 (17) | 21.8% |
| Sokoban p-free | 6,771 (17) | 6,683 | 6,575 | 6,547 (17) | 37.3% |
| Sokoban p-shove | 7,556 (17) | 7,468 | 7,252 | 7,212 (17) | 41.1% |

Steps 1a and 1b are one candidate (the rows), measured in two builds; 1b is 1a with the chain also taken when one operand is reached through `HL` and the result is a temporary, and a constant's low zero bytes copied rather than added. Code shrinks with it: the platformer's bank 1 holds 6,714 bytes before and 5,214 after; Sokoban's 10,754 and 9,098.

On coin8's worst tick, exclusive M before and after: `touch` 2,286 → 1,744, `move_y` 1,792 → 1,130, `move_x` 1,409 → 935, the two walkers' `every frame` 1,184 → 992, `solid_at` 396 → 340, `Hero.every frame` 386 → 386. The runtime (Phase6, `ObjActor`, the queue and `MapSetTile`) is untouched.

### How to reproduce

```
cargo build -p ldh --bin ldh --example tick_costs
LDH_GBCLI=/abs/path/to/gbcli python3 -I -B scripts/r7_figures.py WORKDIR [sokoban]
```

on 9d559b30 for the first column and on this leaf's tree for the last; 1a and 1b were intermediate states of the tree, not commits. gbcli `0.1.0 (SameBoy ea667ad+patches.1637b0eb)`, debug build; Apple M1. ROM sizes are the `.map`'s SUMMARY lines beside each ROM. `cargo run -p ldh --example emit_asm -- PATH [PASSES]` (new) prints the assembly `ldh build` hands gbcli, to read beside a profile.

## Candidate 1: what changed, and why

**1a–1b, the wide rows on flat operands** (ldh-gb chain.rs, wide.rs, arith.rs). W3 copied `x`'s bytes to hWide, combined `b`'s into them there and copied the result to `dst`, because the A1 prologue that reaches a field adds, which clears the carry between bytes (project/gotchas.md, 2026-11-15). A constant, an absolute place and a temporary need no prologue, so on them the chain is `ld a, x_i` / `adc b_i` / `ld dst_i, a` per byte, with `b`'s byte loaded into `C` first when it is not a constant. The chain is refused when `dst` overlaps a source starting at another byte, since a store would then change a byte not yet read. With one source reached through `HL` (A1, A4, F1, `rarg`), its later bytes come by `inc l`, which keeps the carry; that is taken only when `dst` is a temporary, which no pointer can reach. C11, the compare of two wide values, keeps both biased high bytes in `H` and `B` on flat operands rather than copying `x` to hWide. Shifts of up to three bits are unrolled (no counter), and a two-byte flat value shifted further is shifted in `B` and `C`, 4 M a bit against the memory loop's 14. A constant's low zero bytes in `+` or `-` are copied, its first other byte starting the chain, and `and $FF`, `or 0`, `xor 0` bytes are copied, `and 0` cleared. The LIR's `touch` is mostly sums of temporaries and absolute places (specialization and absolute addressing made them so, [passes-2](2026-11-16-r7-passes-2.md)), so almost every wide row in the hero's `step` meets the flat case.

**2, register-content tracking between rows** (ldh-gb track.rs, flow.rs; the research's item 2). After the peephole, a pass over the scripts' and routines' sections follows, as value numbers, what `A`–`L` and some bytes hold along each straight line, and rewrites three things: an A1 prologue whose `H` already holds `D` and whose `L` holds `E` plus `j` becomes nothing, `inc l`, `dec l`, two of them, or `ld a, l` / `add k − j` / `ld l, a`, with `ld a, l` added only if `A` is read before it is overwritten, and only where the flags A1's `add` sets are overwritten before anything reads them; a load of `A` from a byte it already holds is dropped, or becomes `ld a, r` when another register holds it; a store of a register to a byte that already holds that value is dropped. It gains less than the rows did because the rows had already removed most repeated prologues in the hero's code (its owner is at a fixed address, so its fields are absolute), and the pooled walkers, where A1 is everywhere, are a small share of the tick.

The rules it forgets by, for a reviewer to attack:

- **Everything** at every label, `call`, `rst`, unconditional `jp`/`jr`, `ret`, `reti`, and any instruction or form it does not model (`ld sp`, `halt`, a directive other than `ASSERT`).
- **Remembered bytes** are only: work RAM at a constant address (`$C000`–`$DFFF`, written as `[$XXXX]` or through `HL` holding two known constants), `hT0 + n` and `hWide + n`, and the owner's record: `[hl]` with `H` equal to `D` as `D` was at the last label (patterns.md §1: `DE` is an owner's record in work RAM wherever a block's code runs). No interrupt handler writes any of these (the peephole's premise, peep.rs).
- **A store** to a remembered byte forgets each byte it may share an address with: an absolute byte and a record byte always may; two record bytes may unless their low bytes are known offsets of the same `E` (or both constants) that differ; two absolute bytes or two high-RAM names only if equal. A store to any other byte (`[bc]`, `[de]`, an I/O register, a named runtime word, `[hl]` through an unknown pointer) forgets every remembered byte. A read-modify-write on `[hl]` (`inc`, `sra`, `set` and the like) is a store of an unknown value.
- **Liveness** of `A` and the flags is read forward along the line: the first instruction that reads or wholly overwrites decides; `inc`, `dec`, `bit`, `scf`, `cpl` and `add hl` count as neither for the flags. An LIR block's label (`S<n>_B<m>`) or an unconditional jump to one is where both are dead (no row reads `A` or a flag before setting it); a conditional jump to one reads the flags; any other label, branch, `ret` or unmodeled instruction counts as a read.

## Tests

- crates/ldh-oracle/tests/it/gb_rows.rs: five programs, each built with every pass and compared tick by tick with the interpreter, plus the shape: sums, differences and bitwise operations of two and three bytes across their carries (variables, constants, temporaries, a result over its own operand, `+|` at the top), signed and unsigned compares of two flat values, shifts of one and two bytes by one to seven bits, and a pooled kind's fields through its base in two slots. The shape test (no hWide, no shift counter on flat operands) was red before the change; the four ROM cases were green on the old rows, as a pin: with the chain's carry broken (`add` on every byte), the compare's high byte subtracted without borrow, the register shift's `rr c` made `srl c`, an unrolled shift not stepping back, or either `inc l` of the HL-operand chain dropped, the matching cases fail.
- crates/ldh-oracle/tests/it/gb_track.rs: a shape test (three fields of one record in a row reached from one prologue by `inc l`, red before the tracker) and a ROM probe of what must be forgotten: a field read after a call that writes it, across a loop's back edge, after a store through a reference to the same record, after a `for` over the pool that writes every slot, and a temporary across a non-inlined call. The probe was green before the tracker existed (it pins, not drives).
- crates/ldh-oracle/tests/it/gb_track_rules.rs: ten tests of the tracker on hand-written code, through `ldh_gb::track_code` (hidden): the shortcut itself, a prologue whose carry is read kept, `A` set where it is read, block labels against other labels, labels and calls forgetting, a known byte neither reloaded nor stored again, a record store and an absolute store forgetting each other, unknown stores forgetting all, a record store at an unrelated low byte, and other sections untouched. **Each of eight mutations of the tracker fails at least one test** (no reset at labels; calls keep what is known; record and absolute bytes never alias; an unknown store keeps everything; A1 ignoring the flags; A1 ignoring `A`; record bytes at unknown offsets never aliasing; every label taken as a block's): before these tests existed, six of the eight passed the whole oracle suite, because no generated program reaches them.
- The oracle's warm suite (260 cases) and pre-release suite agree with every pass. `crates/ldh/tests/it/measure_display_off.rs`'s goldens moved (the rows run on `--passes none` builds too): the platformer's no-pass display-off tick 19,176 → 17,343 M, its worst of four ticks 14,613 → 12,788.

## What is left

The gate holds by 48 M on coin8, so a change that adds a few M to the hero's tick could reopen it; these are the next levers, none built:

- **The rest of the HL-operand chain**: with one source through `HL` and an absolute (not temporary) destination, W3 still copies through hWide (the walkers' `ax`, `pos.y + 8` into `solid_at`'s frame). Storing the chain into hWide and then to `dst` keeps every source read before any store and saves about 25 M a row.
- **The research's candidates (2)–(5)**: split low/high page-aligned tables, fallthrough layout with `jr` relaxation (the platformer's scripts and routines hold 205 `jp`s, by `emit_asm`, each 1 M dearer taken than a `jr`), hot variables in HRAM, `rst` for the hottest runtime calls.
- **Dead temporaries**: many rows still store a temporary no later row reads (`t0` after a cast feeds one sum); the backend has no LIR liveness, and ldh-opt's forwarding does not fuse a `Cast` that only selects bytes (`px` to `i16` is the `i16` at the next address) into its use.
- **The tracker's reach**: it forgets at every label, so a value known at the end of one block is reloaded at the start of the next even when the block has one predecessor.
