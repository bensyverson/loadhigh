# A cheaper text and `settile` path: the queue's work before the drain

**Leaf `tsDkvT` (R7 fallback lever (d), 06 ▸ Optimization passes).** 2026-11-16.
Measured on the worktree `wt/r7cd`, based on `main` at `15eef56f`.

## What this is

06 ▸ Optimization passes lists (d) as "a cheaper text and `settile` path,
digits written as tiles rather than built as strings through `__strcpy` and
`__fmt_u8`", the last runtime lever R7 has before `asm` with a `model` (e).
The work is the *main thread's* cost of getting a write into the write queue:
the shaping, the record, the copies. Nothing after the drain changed.

The queue's own figures and shape are untouched (04 §7 ▸ Commit groups):
an entry is charged `length + E`, a group header `H = 8`, an entry is split
at a 256-byte page, the record is 04 §7's `dw EntryCheck; db charge,
padlen; dw dest; dw copier; data, padded to even`, the order is the
program's writes, and `display.backlog.visible` and `tear` are what they
were. Every case in `crates/ldh-oracle/tests/it` compares them with the
interpreter, warm and `pre-release`.

## Reproducing the figures

```
cargo build -q -p ldh --bin ldh --example tick_costs
LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli \
  python3 -I -B scripts/r7_figures.py <abs WORKDIR> [sokoban]
```

All passes on (the default), gameplay worst tick gated as the verb gates it.
`coin8` is the platformer's worst tick and the one this lever aims at; the
other four of S7's scenarios write nothing to the queue on their worst tick.

## Each change, and its measured gain

The platformer, `coin8`'s gameplay worst tick (tick 8), each figure a full
`r7_figures.py` run at that step:

| # | change | coin8 M | % of 17,556 | gain |
|---|---|---|---|---|
| — | `main` at `15eef56f` | 14,640 | 83.4% | — |
| 1 | `AppendHeader` no longer repeats `QReserve`'s `QFits` | 14,553 | 82.9% | −87 |
| 2 | `QAppendTile`: a one-byte entry's own append path | 14,259 | 81.2% | −294 |
| 3 | `TextU8`: each digit in a fixed number of steps | 14,178 | 80.8% | −81 |
| 4 | `QTickBegin` → `hRoom`, and `QReserve`'s fast path | 13,908 | 79.2% | −270 |
| 5 | the charge inlined where it is a constant, the copy loop paired, `TextU8.put` without `push hl` | 13,807 | 78.6% | −101 |
| 6 | `MapSetTile`: one lookup, not `MapCell`'s and then its own | 13,675 | 77.9% | −132 |

The other four scenarios (they write nothing on their worst tick, so they see
only the tick's own `hRoom` store, change 4's fixed cost): run-jump 12,346 →
12,351 (70.4%), stand 10,404 → 10,409 (59.3%), ceiling 12,420 → 12,425
(70.8%), goto 11,875 → 11,880 (67.7%). `stand` was the one to watch, 130 M
under the gate before this work and 125 M under it after.

Sokoban, level 3: run600 9,056 (51.6%) → 8,862 (50.5%), p-shove and
undo-shove 8,935 (50.9%) → 8,741 (49.8%), all −194. Its worst tick queues a
`text` with a `u16` hole and reads maps, but no `settile`, so changes 2 and
6 reach it in no way (neither routine is called on the tick). The rest:

| # | change | Sokoban, run600's tick 326 (measured) |
|---|---|---|
| 1 | `AppendHeader`'s second `QFits` | −76 (its own call; `QFits` 152 for 2 calls → 76 for 1) |
| 3 | `TextU8` | +2 (its value there is one digit, where the fixed-step search is slightly dearer than a subtraction a count: 91 → 93 M) |
| 4 | `hRoom` and `QReserve`'s fast path | −177 (`QReserve` 292 → 115 M inclusive, and its `QFits` call) |
| 5 | the charge inlined, the copy loop paired | −34 (`AppendHeader` 169 → 59 M, `QAppendEntry` 604 → 403 M) |
| | `TickScene` | 5,317 → 5,118 M (−199, the total) |

Provenance: the platformer's rows are six separate `r7_figures.py` runs (one
per step, kept at `target/r7cd-{base,c1..c6}/report.md` in the building
worktree, which is not committed). The Sokoban rows are the routine figures
of two measured runs, `main` (`target/r7cd-s0`) and this branch
(`target/r7cd-s2`), on the same tick; the per-step Sokoban runs were not
taken, so those rows are an attribution of two measurements rather than one
run a step. Both runs reproduce the brief's verified 9,056 / 8,935 exactly.

## Where the block stood, and where it stands

Exclusive M-cycles of the queue and text routines on `coin8`'s tick, the
profile `r7_figures.py` prints:

| routine | `main` | now |
|---|---|---|
| `MapSetTile` (+`MapCell`, `MapDesc`) | 336 + 240 + 102 | 489 + 0 + 0 |
| `QAppendEntry` (+`QAppendTile`) | 764 | 235 + 240 |
| `QReserve` | 140 | 176 |
| `QFits` | 380 | 0 |
| `AppendHeader` | 72 | (in `QReserve` and `QAppendTile`) |
| `AddCharge` | 105 | 0 |
| `TextU8` | 239 | 158 |
| `TextLit` | 156 | 156 |
| `TextQueue` | 49 | 49 |
| **total** | **2,583** | **1,503** |

That is 42% of the block, and 965 M-cycles (5.5 points of the frame) of the
tick.

## Why the 60% gate is still 3,141 M away, and what would close it

60% of 17,556 is 10,534. `coin8` now measures 13,675, so the gate needs
3,141 more, and lever (d) has at most 1,503 of its own left: even a queue
that cost nothing would leave `coin8` at 12,172 (69.3%). The rest has to come
from (b) S7's Lever 2 and (c) the OAM tail clear: `Phase6`'s own exclusive
work is 1,709 M on this tick, `platformer.touch` 2,286, `move_y` 1,792 and
`move_x` 1,409.

What is left in the block, in order of size: `MapSetTile` 489 (the row
lookup and the ×32 picture address), `QAppendTile` 240 (ten record bytes and
the tail), `QAppendEntry` 235 (a text's entry: the copier arithmetic and the
copy), `QReserve` 176 (four appends), `TextU8` 158, `TextLit` 156 (its
`hTextPtr` round trip is 27 M of each call), `TextQueue` 49. The two changes
that would take another 300 M and that this leaf did not make:

- **Text built into the queue, not into `wTextBuf`.** The text is written
  twice today: `TextStart`/`TextLit`/`TextU8` build it in `wTextBuf`, then
  `TextQueue` copies it into the record (about 80 M a text). A pass that
  counts the digits first (a `u8`'s count is two compares) would know the
  length before reserving, so the pieces could write straight into the
  record. It changes the split-at-a-page path: a text that splits has its
  glyphs in two records, so a writer would have to move between two data
  areas mid-text. Worth 100 to 150 M, and it is the lever's own wording.
- **`TextU16`'s digits from a table or a fixed-step search** as `TextU8`'s
  now do. It is `O(value)` a digit through `TextU16.digit`, 309 M inclusive
  plus 104 M in `.digit` on Sokoban's worst tick, and nothing on the
  platformer's (it shows `u8` holes only).

## Two costs and one constant this leaves behind

- **`hRoom` costs every tick of a program with a queue 5 M-cycles**: the
  store at `QTickBegin` that starts a tick's room at "all of it". It is why
  `stand`, `run-jump`, `ceiling` and `goto` each measure 5 M more than they
  did; 0.03% of the frame, and `stand` still clears the gate.

  > **Correction (2026-11-16, review rv141):** 5 M holds only for a tick
  > that starts with the queue empty. A tick that starts with a backlog
  > runs `QTickBegin`'s `.room` computation instead, which costs a few
  > dozen M-cycles; not measured per tick here.
- **`TextU8` costs 2 M more for a one-digit value than the subtraction loop
  did**, since it takes the same four steps whatever the value. The two
  `TextU8` calls on `coin8`'s tick are 99 and 8 and gain 81 M together.
- **The pad byte of a one-byte entry is now the entry's own byte**, not the
  byte after its source in HRAM (`hMapH`). The drain's odd copier pops it and
  stores one byte, so nothing reads it, and the record's layout is the same
  ten bytes in the same order.

No design part needed a change: 04 §7's charges, the record's layout and the
split are as they were, so this is the backend's business alone (06 ▸ Memory
layout, Revision 205 describes the layer this edits without naming these
routines).
