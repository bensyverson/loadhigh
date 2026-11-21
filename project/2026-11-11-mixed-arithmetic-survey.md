# The hard line on mixed-type arithmetic: a survey and a plan (question 384)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. The S4 games moved: Pong, the platformer, Sokoban and the scroller to `examples/<game>/<game>.ldh`, the other eight to `fixtures/parse/s4/` only.

2026-11-11, leaf `3uMXtv`, for rulings ▸ Fifty-first round 8 and [question 384](design/11-open-questions.md). No language change. Ben has ruled the direction: both operands of an arithmetic operator are one type and the result is that type; mixing two types is an error whose remedy shows the cast; a bare number still adapts to the other side. That replaces 04 §6's widening rows (`u8 + i8` is `i16`, `u8 - u8` is `i16`, `u8 * u8` is `u16`, and the silent integer-to-`fx`/`px` conversions). This finding counts what the corpus does today, shows the lines each of question 384's eight choices changes, and lists what the change touches. A recommendation per sub-question is at the end, one letter each.

**Reproduce every count here** with `python3 -I scripts/mixed_arith_survey.py` (the tables), `… --list ROW` (the sites of one row), `… --tsv` (every site) and `… --vectors` (the S2 vectors). The script runs `crates/ldh-check/examples/mixed_arith.rs`, which checks each program alone as `ldh check` does and prints each site's operand types from ldh-check's `expr_types`. It reads four sources:

- **corpus**: `spikes/s4/*.ldh` and `fixtures/programs/*.ldh` (what `scripts/corpus_survey.sh` covers), 31 files;
- **std**: `crates/ldh-std/std/*.ldh`, 3 files;
- **help**: every ```` ```ldh ```` and ```` ```ldh fixed ```` block under `crates/ldh-help/text`, 76 blocks (a failing block is wrong on purpose, so it is left out);
- **design**: every ```` ```ldh ```` block in `project/design/*.md`, 47 blocks. 34 of them are fragments that do not resolve alone, so many of their sites are untyped. A block identical to an earlier input is counted once (1 was).

A **site** is a binary `+ - * / %`, `+| -|`, `& | ^` or comparison, a call of `min`, `max`, `clamp` or `rand`, or a compound assignment. A **literal operand** is an integer or fixed-point literal, or literals folded together. It adapts to the other side, so its site is unaffected unless a widening row types it (below). A **typed operand** is anything else, including a literal-only local (`var k = 1` is a `u8`) and a typed top-level constant.

## The counts

There are 2,070 sites: 804 binary, 792 comparisons, 137 calls and 337 compound assignments. "typed / literal" splits each row by whether an operand is a literal:

| 04 §6 row the site meets today | binary | comparison | call | compound | total |
|---|---|---|---|---|---|
| one type (or a literal taking the other side's) | 184 / 342 | 159 / 340 | 16 / 63 | 50 / 186 | 409 / 931 |
| integers of one signedness, two widths | 10 / 0 | 0 | 0 | 1 / 0 | **11** |
| integers of mixed signedness | 10 / 0 | 0 | 0 | 0 | **10** |
| an integer with `fx` or `px` | 14 / 0 | 0 | 0 | 11 / 0 | **25** |
| `fx` with `px` (or `v2` with `vel2`) | 3 / 0 | 0 | 0 | 16 / 0 | **19** |
| an integer literal beside `fx`/`px` (`pos.y + 4`) | 0 / 76 | 0 / 96 | 0 / 19 | 0 / 35 | 0 / 226 |
| a fixed-point literal beside an integer (`sign(dx) * 0.5`) | 0 / 2 | 0 | 0 | 0 | 0 / 2 |
| two literals | 11 | 0 | 17 | 0 | 28 |
| not numbers (`==` on enums, bools) | 0 | 38 | 0 | 0 | 38 |
| untyped (a side ldh-check gives no type) | 152 | 159 | 22 | 38 | 371 |

Of the one-type rows, **55 sites meet a widening row**: 25 an unsigned `-` (`u8 - u8` is `i16`) and 30 a `*` (`u8 * u8` is `u16`). 30 of the 55 have a literal operand (`j - 1`, `k * 3`): **a literal does not escape the widening rows**, since it takes the other side's type first and the row applies after. So the hard line changes literal sites too, though only these 30.

By source, the sites the hard line changes ("affected": a typed mixed row or a widening row):

| source | sites | signedness | width | int with fixed | `fx` with `px` | unsigned `-` | `*` | affected |
|---|---|---|---|---|---|---|---|---|
| corpus | 849 | 4 | 5 | 6 | 13 | 15 | 12 | 52 |
| std | 335 | 6 | 0 | 4 | 2 | 1 | 3 | 16 |
| help | 107 | 0 | 1 | 6 | 2 | 4 | 3 | 16 |
| design | 779 | 0 | 5 | 9 | 2 | 5 | 12 | 33 |
| all | 2,070 | 10 | 11 | 25 | 19 | 25 | 30 | 117 |

(A widening site whose operands also mix is counted in both columns; "affected" counts each site once.)

> **Correction (2026-11-12, leaf `hkDsJK`): these counts are the corpus before the hard line was built; the rows they name are gone.** "Today" above means 2026-11-11, under 04 §6's old rows. The hard line is now built (04 §6 Revisions 83, 85 and 86: ldh-check refuses two numeric types with D-MIXED-TYPES, ldh-interp stops an integer overflow with a debug check), and the corpus, std, help and design blocks were rewritten to it (commit `a1a85d5`). Re-run with `python3 -I scripts/mixed_arith_survey.py` on 2026-11-12 (31 corpus files, 3 std, 78 help blocks, 47 design blocks; 2,058 sites): **no typed site mixes two types except `fx` with `px`**, which the hard line keeps (rulings ▸ Fifty-second round 3). Signedness, width and integer-with-fixed are 0 in every source; `fx` with `px` is still 19 (13 corpus, 2 std, 2 help, 2 design), all legal. One-type sites are 465 typed and 919 literal; untyped sites are 354. The script's "unsigned `-`" and "`*`" columns now read 10 and 28: they count one-type `-` and `*` sites that the old rows would have widened, which under the hard line keep their type and are checked for overflow, so they are no longer sites the change affects; "affected" (57) is therefore the 19 `fx`-with-`px` sites plus those, not sites still to rewrite. The 55 widening sites the first paragraph counts were rewritten where a widened result was meant (`max(0, hp - d) as u8` became `hp -| d`, and so on); the help pages' prose followed in leaf `hkDsJK`.

Further findings:

- **No comparison mixes two typed numbers**, in 792 comparisons. Neither does any `min`, `max`, `clamp` or `rand` call (137), any bitwise operator, or any `+|`/`-|`.
- **13 of the 21 signedness and width sites exist only because an operand is a widened `-` or `*` result.** Under a hard line that keeps `-` and `*` in their operands' type, they become one-type sites. Examples: `(k as u8) * 3 + seen[k]` (`u16 + u8` because `* 3` widened) and `atk * 2 - def + r` (`u16 - u8`, then `i32 + u8`). The 8 real mixes are 6 sites in `std.platformer`'s `box_*` functions (`(pos.x as i16) + k.box_x`, `i16 + u8`), `05-kernel-racer.md:358` (`u16 + u8`) and the help page `D-TASK-NEVER-WAITS.md:13` (`total += n`, `u16 += u8`).
- **Where the 55 widened results go**: 17 are cast straight back (`max(0, hp - d) as u8` 6 times, `(n - 1) as u8`, `(a - b) as! u8` …), 25 feed further arithmetic, 7 index an array, 4 go to an untyped `let` and 2 to a tuple's components (`--tsv`, column 10). None is stored into a narrower place uncast, since D-NARROWING refuses that.
- **Typed top-level constants** stand as an operand at 28 sites: 27 beside a value of their own type, and the 28th beside a widened difference (`round3-blocks.ldh:60`). **No corpus, std, help or design program has an untyped numeric top-level `let`.** The corpus and std have 55 top-level `let`s with a written type. The only untyped ones are 4 `HERO_BODY` records (`grep -nE "^let [A-Za-z_0-9]+ *=" spikes/s4/*.ldh fixtures/programs/*.ldh crates/ldh-std/std/*.ldh`).
- **No literal falls outside its partner's type** (today `w + 256` with a `u8` `w` is `i16`; under the hard line it would be D-LITERAL-RANGE): 0 sites.
- **The untyped 371** are 296 in design fragments, 46 beside a literal, and 15 with both sides untyped. 14 have one typed side. The only one that may hide a mix is `events.md:52`'s `score += points`, a `u16` place and an untyped payload.
- **S2's vectors** (`fixtures/traces/numeric/vectors.jsonl`, `--vectors`): of 249 `arith` vectors, 170 keep one type in and out, 16 widen a single type (`u8 - u8` to `i16`, `u8 * u8` to `u16`, …), and 63 mix two types (19 `fx` with `px`, 28 an integer with fixed point, 12 signedness, 4 width). The 5 `mixed-width` vectors are D-MIXED-WIDTH today.

  > **Correction (2026-11-11, leaf `NzKhv0`):** "63 mix two types" counts every vector whose `ta` differs from `tb`, which overstates what the hard line refuses. Of the 63, 23 are `as` conversions (`asint`, `cast`), whose types differ by construction; 19 are `fx` with `px`, legal under rulings ▸ Fifty-second round 3; 3 are integer comparisons, legal by exact value (round 4 (5)). Only 18 are refused. The re-frozen vectors hold those 18 and the 5 old `mixed-width` pairs as 23 `mixed-types` vectors, and 231 `arith` vectors, all agreeing with gbcli (`GBCLI=../gbcli/target/debug/gbcli python3 -I -B spikes/s2/num.py WORKDIR`).

Not counted: a range's bounds (`for i in a..b`, whose binder takes the bounds' common type by these rows; 03 ▸ Arrays), and an index whose type is an `arr.Index` (counted as its integer).

## Each sub-question on the corpus's own lines

### (1) Same type, `-` and `*`

Today `u8 - u8` is `i16` and `u8 * u8` is `u16` (55 sites). The options:

- **(a)** The hard line read literally: the result is the operands' type, and it wraps (ruling 3).
- **(b)** Keep these two rows as the one exception.
- **(c)** The result is the operands' type, and an integer `+`, `-` or `*` that overflows is an interpreter debug check, as `as` is. The ROM wraps. A wrap meant on purpose is written `+%`, `-%`, `*%`: Zig's spelling, which already gives the language `+|`. This is new: it reverses ruling 3 ("everything else wraps") for those three operators, and the interpreter stops on an overflow the way it stops on division by zero (04 §6 ▸ Rounding).

**Under (a), these lines still check, and now give a wrong value with no diagnostic** (17 sites on 14 lines, by my reading of each line's ranges):

| line | today | (a) | (c) |
|---|---|---|---|
| `hp = max(0, hp - d) as u8`: `rpg.ldh:160`, `round3-battle.ldh:78`, `01-language.md:175`, help `numbers.md:50`, `types.md:67`, `D-NARROWING.md:13` | `i16`, so `max` clamps at 0 | 3 − 9 wraps to 250 and `max` does nothing | stops at 3 − 9; the line becomes `hp = hp -\| d` under every option |
| `max(1, atk * 2 - def + r) as u8`: `rpg.ldh:418`, `:464`, `round3-battle.ldh:97` | `atk * 2` is `u16`, `- def` is `i32` | `atk * 2` wraps from atk 128; `- def` wraps when def > 2·atk | stops; `max(1, (atk as i16) * 2 - (def as i16) + (r as i16)) as u8` |
| `return a + ((gap * f) >> 8)`: `std/sound.ldh:53`, `05-kernel-sequencer.md:455` | `u16` product, at most 113 × 255 | the product wraps at 256, so the pitch is wrong | stops; `(gap as u16) * (f as u16)` |
| `b.pos = (112 + (c.x as i8) * 8, …)`: `blocks.ldh:261` (its comment: "u8 * 8 is u16, which px refuses") | `i16` | `112 + 24` wraps to −120 in `i8` | stops; `(c.x as i16) * 8` |
| `(-bend * far * far / 512) as i8`: `05-kernel-racer.md:379`; `(k as i16) * far * far`: `:412` | `i32` | 8 · 71 · 71 = 40,328 wraps `i16`, so the table is wrong | stops at compile-time evaluation; `(bend as i32)` |

**These lines get simpler under (a) or (c)** (the cast existed only for the widening):

| line | today | (a) | (c) |
|---|---|---|---|
| `rand(0, (n - 1) as u8)`: `rpg.ldh:460` (comment: "u8 - 1 is i16 (04 §6), so as u8") | cast needed | `rand(0, n - 1)` | same |
| `(angle_of(…) - angle_of(v)) as! u8`: `shmup.ldh:233`, `:234`, `:214`; `(0 - length) as! u8`: `sound.ldh:89` | wrap by `as!` | `angle_of(…) - angle_of(v)`, a `u8` | `angle_of(…) -% angle_of(v)` |
| `order[j - 1]` with `j > 0`: `rpg.ldh:206`, `:207`, `:503`, `round3-battle.ldh:135`, `:136` | an `i16` index | a `u8` index, same values | same |
| `(das - DAS_FIRST) % DAS_REPEAT` with `das > DAS_FIRST`: `round3-blocks.ldh:60` | `i16 % u8`, mixed signedness | `u8` throughout | same |

Under **(b)** none of these lines changes for (1) itself, but the 13 mixed sites downstream of a widening stay mixed. With (2) and mixed signedness refused, `rpg.ldh:418` then needs two casts (its `u16 - u8`, then its `i32 + u8`), and `shapes[(k as u8) * 4 + rot]` (`blocks.ldh:63`) needs `+ (rot as u16)`. (b) also keeps the hidden 16-bit multiply Ben named (`56 * age`).

The cost of (c) that this survey cannot count is the wraps meant on purpose: counters that run past 255, hashes, byte angles. Four are visible (the `as!` lines above). The rest would show up as the interpreter runs the programs, and it cannot run most corpus programs yet.

### (2) Same signedness, different width (`u8 + u16`)

- **(a)** An error whose remedy widens the narrower side: `a + (b as u16)`, which loses nothing and needs no check.
- **(b)** The wider type, as today.

11 sites, 9 of them downstream of a widening `*` or `-` (they vanish under (1a) or (1c)). What remains: `05-kernel-racer.md:358` `LINE[(((… << 6) as u16)) + row]` becomes `+ (row as u16)`, and help `D-TASK-NEVER-WAITS.md:13` `total += n` (a compound assignment, so it is (7)'s).

### (3) An integer with `fx` or `px`

- **(a)** Every mix is an error, with the remedy `(vx as px)`.
- **(b)** Keep today's exact conversions: `i8` with `fx`; `u8`, `i8` or `i16` with `px`.
- **(c)** `+`, `-` and comparisons refuse the mix, but `*` and `/` may scale a fixed-point value by an integer of those same types. The conversion is exact either way, and a `px` times a `u8` is a 24×8-bit product where `px × px` is 24×24 (04's `px × px` row: "rare; `ldh budget` reports its cost"). That cost is argued from widths, not measured.

25 typed sites:

| line | (a) | (c) |
|---|---|---|
| `pos.x = ceil(pos.x) - (edge - cell_start(c) + 1)`, `px - i16`: `std/platformer.ldh:88`, `:95`, `:111`, `:119`, and their copies in `05-runtime-kernels.md` | `- ((edge - cell_start(c) + 1) as px)` | same |
| `pos.y + (held.down as i8 - held.up as i8) * 2`: help `recipes/pong.md:7` | cast the step `as px` | same |
| `pos.x += speed * dir`, `fx * i8`: `shmup.ldh:200` | `speed * (dir as fx)` | unchanged |
| `(u.x as px) * radius`, `px * u8`: `05-kernel-shmup.md:258` (2) | `* (radius as px)`, a `px × px` product | unchanged |
| `amp * sin(i as u8, 32)`, `i8 * fx`: `05-kernel-racer.md:408` | `(amp as fx) * …` | unchanged |
| `sign(dx) * 0.5`: `scroller.ldh:185` (a fixed-point literal, which cannot become an `i8`) | `(sign(dx) as fx) * 0.5` | unchanged |
| `pos.x += vx`, `px += i8`: 11 compound sites (`pong.ldh:49`, `:50`, help `input.md`, `pong.md`, `scroll.md`, `01-language.md:72`) | (7)'s | (7)'s |

`h.pos + d` (`topdown.ldh:119`, `v2 + Dir`) is untyped today. `Dir` is a unit `v2` in arithmetic (03 ▸ Enums), so it belongs to the `Dir` rule, not this row ([question 368](design/11-open-questions.md)'s survey).

### (4) `fx` with `px`

- **(a)** Kept: `px`, and `v2` with `vel2` is a `v2`, named in the rule as the one fixed-point pair. They have the same 8 fractional bits and `px` is wider, so the conversion is exact.
- **(b)** An error.

19 sites, 16 of them compound (`pos += vel` 5 times, `pos.x += vel.x` 11 times), plus `pos.x + dx` (`shmup.ldh:88`, `:89`) and `x0 + sin(age, 120) * 24` (`shmup.ldh:155`). (b) would change all 19, the commonest line in a game.

### (5) Comparisons across types (`u8 < i8`)

- **(a)** An error, as for arithmetic.
- **(b)** Compared by value, exactly.

There are **0 typed mixed comparisons** in 792, so neither option changes a line. A literal still adapts, and `w < 256` with a `u8` `w` stays D-LITERAL-RANGE.

### (6) `min`, `max`, `clamp`, `rand`

- **(a)** One type for every argument; literals adapt.
- **(b)** The arguments' common type by value.

There are **0 typed mixed calls** in 137; 82 have a literal argument (`clamp(pos.y, 8, 120)`). What changes is the meaning of `max(0, hp - d)` under (1a) or (1c), above.

### (7) Compound assignment

Today the right side converts to the place's type, interpreter-checked.

- **(a)** Unchanged.
- **(b)** `x op= e` is exactly `x = x op e`: legal when `x op e` is legal and has `x`'s type, so it follows (2) to (4). The checked conversion goes away.

Of 337 compound sites, 186 have a literal right side and 50 a typed one of the place's type, so neither option changes them. 28 mix:

- 16 are `fx` with `px` (kept by (4a));
- 11 are `px += i8` (`pos.x += vx`): under (b) with (3a) or (3c), `pos.x += vx as px`;
- 1 is `u16 += u8` (`total += n`): under (b) with (2a), `total += n as u16`.

### (8) Question 380, an untyped top-level `let`

Nothing in the four sources declares one with a number, and typed constants already sit beside their own type (27 of 28 sites), so the hard line costs typed constants nothing. 380's option (a), where each use of `let SPEED = 2` is its literal and adapts, gains weight under the hard line. A named number can then serve an `i8` and a `u8` alike, while writing a type (`let SPEED: u8 = 2`) is how an author pins one. 380's (b) would make every such constant a `u8` that needs a cast beside any other type.

## What the change touches

**`crates/ldh-tables`** owns the rows for both executors and the checker:

- `src/arith.rs`: in `common`, the widening `-` and `*` arms, the mixed-signedness arm and the `fits` table for fixed point; `capped` (rulings ▸ Forty-eighth round 24) is obsolete once nothing widens; the comment on `saturating_common`; `extreme` (`min`/`max`); `compound`'s `checked_as` under (7b); the unit tests.
- `src/lib.rs`: the `MixedWidth` docs.
- `tests/it/vectors.rs` and `tests/it/review_90d_probes.rs`.

**`crates/ldh-check`**:

- `src/ty.rs` (`arith`; `literal_beside`, whose fallback to `i16`/`i32` becomes D-LITERAL-RANGE; `capped`; `ArithError::MixedWidth` generalized to any two types);
- `src/table_types.rs` (`typed`);
- `src/binary.rs` (`mixed` and its D-MIXED-WIDTH; `compared_operands`; `integer_operands`);
- `src/builtins.rs` (`min`, `max`, `clamp`, `rand`);
- `src/write.rs` (`assign`'s compound branch, for (7));
- `src/loop_binders.rs` (a range's binder);
- `src/literal_locals.rs`, `src/literal_widen.rs`, `src/widen_warning.rs`: a literal-only local's steps (`var k = 0; k = k - 1` is an `i8` today only because `u8 - 1` widens; under (1a)/(1c) it stays a `u8`), the D-ANNOTATION-NEEDED "widens at every width" case, and W-WIDENED-LOCAL's step cause;
- `src/mismatch.rs` (its note that numbers among themselves are D-NARROWING's and D-MIXED-WIDTH's);
- `src/constant_ops.rs` (folding a literal step against a place);
- tests that name the rows: `tests/it/gaps5.rs`, `round49_vectors.rs`, `rules.rs`, `rv20_fixes.rs`, `rv20_probes.rs`, `rv24_tables.rs`, `rv28_probes.rs`, and every test asserting a widened result type.

**Diagnostics** (`crates/ldh-diag/src/catalog.rs`, 08):

- D-MIXED-WIDTH becomes the one code for two types meeting (a new name, such as D-MIXED-TYPES, is a choice). Its remedy writes today's row out, casting both sides to the type that holds both (`(hp as i16) - (d as i16)` for `u8` with `i8`; `a + (b as u16)` for `u8` with `u16`; `(vx as px)`), so an author who wants today's result gets it by following the remedy.
- W-MIXED-U32 is catalogued and was never built (no use in `crates/ldh-check/src`). The hard line retires it.
- D-NARROWING's example message, `assigning i16 (hp - d) to u8 field hp`, needs another example under (1a) or (1c).
- A help code page for the mixed-types code (none exists for D-MIXED-WIDTH), listed in `crates/ldh-help/src/code_page.rs` ▸ `EXAMPLES` and counted in `tests/it/examples_check.rs`; `tests/golden/codes.txt` changes with the catalog.

**`crates/ldh-interp`**:

- `src/arith.rs` and `src/builtins.rs:83–85` follow ldh-tables;
- `src/stmts.rs:271–273` handles compound assignment (7);
- `src/lifecycle.rs:175` gives a range's bounds `common(Add, …)`;
- under (1c), a new `DebugCheck` for overflow in `arith.rs` and the compound path, and the oracle treats it as it treats a division by zero.

**Fixtures**: `fixtures/traces/numeric/vectors.jsonl` (63 mixed and 16 widened vectors of 249) comes from `spikes/s2/num.py`, whose interpreter has the rows too. Re-freezing it means changing that spike and re-running `rom/num` on gbcli (`fixtures/README.md` ▸ traces/numeric). The mixed vectors become a refused kind, as `mixed-width` is. `fixtures/parse/s4/*.ldh` copies the corpus byte for byte, and `fixtures/MANIFEST.json` changes with it.

**Programs and blocks to edit**: the corpus lines above (`spikes/s4/rpg.ldh`, `round3-battle.ldh`, `round3-blocks.ldh`, `blocks.ldh`, `shmup.ldh`, `scroller.ldh`, `pong.ldh`; `fixtures/programs/pong.ldh`); `crates/ldh-std/std/platformer.ldh` (`box_*`, the four snaps) and `std/sound.ldh:53`, `:89`, which `crates/ldh-std/tests/it/design_blocks.rs` ties to their design blocks byte for byte; then `fixtures/parse/design` is re-frozen (project/gotchas.md).

**Design parts**:

- **04 §6**: the result table; the `min`/`max`/`clamp`, `rand`, bitwise and `+|` paragraphs; compound assignment; "Changed from the draft", whose reasons were the review's `hp - d` and `56 * age`; the byte-angle paragraph's `(angle_of(b) - angle_of(a)) as! u8`.
- **03**: line 18's "three rules an author meets first"; ▸ Inference (literal-only local steps); ▸ Arrays (a range's binder).
- **01-language.md:175–181**: `hurt` and its prose, the review's F3.
- **08**: the D-MIXED-WIDTH, W-MIXED-U32 and D-NARROWING rows.
- **05-runtime-kernels.md**, **05-kernel-racer.md** (`sway_at`, `bow_at`, `roll_at`, `line_of`), **05-kernel-sequencer.md:455**, **05-kernel-shmup.md:258**, `:317`.

**Help**: `topics/numbers.md:5–10` (the rows as a table), `topics/types.md:67`, `codes/D-NARROWING.md`, `recipes/aim.md:20`, `recipes/pong.md:7`, `:13`, `recipes/scroll.md:16`, `topics/input.md:41–42`, `codes/D-TASK-NEVER-WAITS.md:13`.

A plausible order once ruled: ldh-tables with its tests and the S2 re-freeze; then ldh-check, the catalog and one help page; then the interpreter's overflow check if (1c); then the programs, std and design blocks in one leaf (they are tied); then 03, 04, 08, 01 and the help topics.

## Recommendations, letter by letter

1. **(c)**: one type in and out, overflow an interpreter check, `+% -% *%` for a wrap meant on purpose. It is the only option under which the 17 sites above neither keep a hidden 16-bit operation nor wrap silently, and it matches how the language already treats `as` and division by zero. It reverses ruling 3 for `+ - *`. If ruling 3 stays, then **(b)** over (a), because (a) turns 17 correct sites into silently wrong ones.
2. **(a)**, an error with the remedy `a + (b as u16)`. It costs 1 to 2 lines once (1) is settled, and it makes every 16-bit operation visible.
3. **(c)**: `+`, `-` and comparisons refuse an integer beside fixed point, while `*` and `/` may scale fixed point by an integer of today's exact types. 9 `+`/`-` lines change; the 4 scaling lines (6 sites) stay.
4. **(a)**: `fx` with `px` stays `px`, said in the rule.
5. **(a)**: an error, as for arithmetic. It costs nothing in the corpus.
6. **(a)**: one type for every argument, literals adapting. It costs nothing in the corpus.
7. **(b)**: `x op= e` is `x = x op e`. 12 sites on 11 lines change (11 of the sites become `pos.x += vx as px`), and the compound assignment's hidden checked conversion goes away.
8. **Question 380 (a)**: an untyped numeric top-level `let` is its literal at each use. Nothing in the corpus changes.
