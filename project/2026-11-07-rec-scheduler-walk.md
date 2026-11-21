# Recommendation: how compiled code finds ready trails (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. `spikes/patterns.md` is now `project/design/patterns.md`.

Job leaf `MPA6Ll`, for S1's scheduler FAIL ([finding](2026-11-07-spike-s1-lowering.md); criteria in [10 ▸ S1](design/10-risks-spikes.md)). **Recommendation: replace the runtime walk with a walk the compiler emits per scene and per kind** (S1's own suggestion). I hand-built it in a scratch copy of S1 and measured it: **239 M-cycles at 11 trails** (limit 400) and **1,030 at 64** (limit 1,500), with phase 3's order unchanged. A per-owner bitmask can't reach the 64-trail limit, whatever its encoding.

## Why the walk costs what it costs

From the pattern table's §9 counts, the 11-trail walk is 29 dispatch + 4 owners × 47 (36 slot loop + 11 table end) + 7 resumed × 35 + 4 null × 13 − 2 = **498**. Seven of the 11 trails are `every frame` or `wait until`, so they have to run every tick. Skipping work can't help them. Only making each visit cheaper can. Every visit pays the generic path, which finds the record, tests null, sentinel and timer, saves the pointer and dispatches. Every owner pays the slot loop and the sentinel.

## Options

**0. Frozen walk** (S1, measured). Listed as the baseline.

**A. A per-owner ready bitmask** (part 10). One bit per trail, set while the trail is non-null. The walk shifts the mask and visits set bits, and an owner whose mask is 0 is skipped. It saves only on idle trails and idle owners, and S1's mixes have no idle owners. My sketch of the walk (`ld a,[hl+]`, then per bit `and a / ret z / rra / jr c`, with `push af/pop af` around each visit because bodies clobber `A`) costs about 46 per resumed trail, 13 per skipped trail and 6 at the mask's end. That works out to **≈ 520 at 11 and ≈ 2,950 at 64** (estimates). **A floor that holds for any encoding:** a generic walk still pays the slot loop (36) per live owner, and a resumed trail costs at least ~32 (load the resume address, save and restore the walk state, `rst`/`jp hl`, loop back). At 64 trails, 25 owners × 36 + 27 resumed × 32 = **1,764 > 1,500** before any timer is counted. At 11 trails, an idealized mask could just get under 400. So A fails at 64 by construction.

**B. Compiled walk per kind** (recommended). There is no runtime loop. The scene's phase 3 is straight-line code in 04 §3's order. For each single actor, then each pool's slots unrolled, it emits `ld de, slot / ld a,[de] / add a / jr z / jr c / call Kind_walk` (live slot 20 including the walk's `ret`, free slot 9). Each kind's walk tests its trails at static offsets from `DE` in declaration order. Each trail takes one of three shapes, chosen from facts the checker already computes (06 ▸ Stages 2, `waits`):

| shape | when | record | walk cost (M) |
|---|---|---|---|
| **D** | a handler that never waits | none | 6 (`call entry`). An `on hit` or event handler isn't in the walk at all: phase 4 or `emit` calls it with no idle test |
| **R** | a trail with no `wait N`/`every N` | 2 B `{hi, lo}` | 18 resumed, 11 null |
| **T** | a trail with a timer | 4 B `{tlo, thi, hi, lo}`, timer first | 26 not due, 39 due, 26 resumed at timer 0, 19 null |

**C. Cap branches per actor / `par` only in scenes** (part 10). This removes null trails, such as the hero's race branch (13 M), and nothing else. Its best case is 485 at 11, so it fails.

**D. Change the record layout** (part 10; Céu's 3 bytes, 8-bit timers). It speeds up only the counting path, and plat11 has no counting trails, so 498 stays 498. It fails.

**E. Combinations.** B with a bitmask would only shave R-null trails from 11 to about 4. Not worth it. B with an 8-bit timer and fixed-resume shape for `loop { wait N }` and `every N` brings T's not-due cost from 26 to about 18. Parked: B passes without it.

## Costs

Measured figures are walk overhead, `measure` minus 4 M per body, as S1 counts it. WRAM is trail bytes only, plus padding.

| option | 11 trails (plat11) | 64 trails (syn64 mix) | trail WRAM 11 / 64 | ROM vs S1's ROM | compiler | 04 §3 order |
|---|---|---|---|---|---|---|
| 0 frozen | **498** [V] | **2,933** min, 3,050 max [V] | 48 / 282 + 84 padding | — | records only | exact |
| A bitmask | ≈ 520 [I] | ≈ 2,950 [I], floor 1,764 | +1 B per owner | ≈ +30 B [I] | bit upkeep at every fork, end, abort and entry | exact if bits are walked in table order |
| **B compiled** | **239** [V] | **1,030** min, 1,117 max [V] | **20 / 52**, no padding | +60 B; +467 B unrolled, +257 B looped [V, .map] | one emitter: 3 shapes plus slot calls | **exact** |
| B, worst case | 350 [V]: every trail a T record | 1,605 [V]: every handler an R record | — | — | — | exact |
| B, pools looped | — | 1,402 [V] | — | +257 B | — | exact |
| C cap | ≥ 485 [I] | ≈ 2,900 [I] | −4 B per trail cut | — | a language limit | exact |

The arithmetic for B. plat11: 29 dispatch + scene (3 `ld de` + R 18 + 2 × R-null 11 = 43) + hero (20 + D 6 + R 18 + T-null 19 = 63) + 2 walkers × (20 + D 6 + T 26) = **239**. syn64: 29 + scene (3 + 12 × T 26 = 315) + ship (20 + D 6 + R 18 + R 18 = 62) + 24 slots × (20 + D 6) = **1,030**. Each measurement matches this sum to the cycle.

## What each wait kind costs under B (frozen walk in brackets)

- **`every frame`** that never waits: 6 [35]. One that waits: R or T, 18 or 26 [35].
- **`wait until c`**: R, 18 + c [35 + c]; T, 26 + c if the trail also has a `wait N`.
- **`wait N`**: T, 26 a tick while counting and 39 when due [35 / 51].
- **`on <event>`** (`on hit`, `emit`): never waits, so 0 in the walk and no idle test at entry [13 idle]. One that waits: R-null 11 or T-null 19 while idle [13]. `on press b` and `when c` keep the trigger test at their turn: inline for D, the edge block T9's `b_e` for R/T.

## Order

B emits the same order the frozen walk follows. The sequence is the scene, single actors in declaration order, pools in declaration order, slots in index order, then trails in declaration order. Each record is read at its own turn, so a fork or abort by an earlier trail is seen exactly as before. Kill-pending owners still run and reserved slots are still skipped. A D handler sits in its declaration slot. A never-waiting `on hit` or event handler is always idle, so the "ignores it while mid-wait" rule in 04 §2 never fires for it. **04 needs no edit, and the interpreter is unaffected.** It runs the typed source, and B only changes the lowering.

## Assumptions (for the breaker)

1. The platformer's facts come from `spikes/s4/platformer.ldh`: the hero's `on hit` and `every frame` and the walker's `every frame` never wait. I can't find the level scene's two extra trails in the source (06 counts "scene 3"), so I costed them as R-null.
2. The 64-trail mix's handlers never wait, as in the shmup's `Shot`, `EBullet` and `Dart`. **If every handler in a 24-slot pool waits, B measures 1,605, over 1,500.** That is the real boundary, and `ldh budget` should report it.
3. No measured figure includes suspend tests, mine or S1's. The platformer's `suspend others` adds 8 per owner group in both designs (≈ +16 to 0, ≈ +16–24 to B). §9 says "7"; `ld a,[nn]` 4 + `and n` 2 + `jr nz` 2 is 8.
4. The 29 M dispatch is unchanged. The bodies are S1's stubs, a bare `ret`.
5. Unrolled slots cost 12 B of ROM each. The looped form is the fallback when ROM0 is short (+15 M per live slot, measured above).

## The edit to 06 ▸ Lowering waits (on agreement)

Replace the **Trails**, **Resume** and **Handlers** bullets with:

> - **Trails.** Each script activation that can be suspended across a tick is a trail. Its record is **2 bytes `{ resume }`** when none of its waits is `wait N`/`every N`, else **4 bytes `{ timer, resume }`**, timer first. A resume high byte of 0 is null. **A handler whose body never waits has no record** (the `waits` fact): it is always idle. A scene has a static trail table sized to the maximum number of simultaneously live branches, computed from the nesting of `par`/`race`/handlers (a waiting handler is a trail; a `par` with k branches adds k−1). An actor kind has its own table per slot. *(trail counts unchanged)* (**Revision 3, 2026-11-07:** was "each handler is a trail" of 4 bytes, walked by one runtime routine, which S1 measured at 498 M at 11 trails and 2,933 at 64 against limits of 400 and 1,500; [recommendation](../2026-11-07-rec-scheduler-walk.md).)
> - **Resume: a compiled walk.** There is no runtime scheduler loop. For each scene the backend emits phase 3 as straight-line code in the order of 04 §3: the scene's trails, then each single actor in declaration order, then each pool in declaration order, slot by slot in index order (unrolled, or a loop when ROM is short). Each live slot calls its kind's walk with **`DE` = the slot base**. A kind's walk visits its trails in declaration order at static offsets, one shape each (patterns.md §9): **D** `call entry` for a handler that never waits; **R** null test, then `jp hl` to the resume label; **T** count the timer, resume at 0. A resumed block runs with `DE` = the owner's base and `HL` = its address, and returns with `ret`. Code after a wait is a labeled block in ROM, and `resume` is the label's address. One `jp hl` per resumed trail; no switch over states. Which shape a trail gets is target-neutral (it follows from the typed AST); the code is the backend's. Measured: 239 M-cycles at the platformer's 11 trails, 1,030 at S1's 64-trail mix.
> - **Handlers** that wait are trails whose idle `resume` is the handler's entry, or for `on press` and `when` the edge block. Their trigger is tested at their turn. Handlers that never wait test their trigger inline in the kind's walk (`every frame`: none; `on press b`: `ldh a,[hPressed]` / `and MASK` / `call nz, entry`; `every N`: a T record with a fixed resume), or are entered directly by phase 4 or `emit` (`on hit`, events) with no idle test.

Follow-ups if this is applied. patterns.md §8 and §9 get the three shapes and the slot call, so its hash changes and S0 and S7 must lower from the new one. K8's "only when its trail is idle" applies only to waiting handlers. S1's criterion `But` should be re-run from the revised table. S0's seeded divergence (ii) becomes "swap two shapes in a kind's walk". `layout.json`'s trail records change shape.

> **Superseded in part (2026-11-07):** the edit above says "each single actor in declaration order, then each pool". 04 §3 was corrected the same day to kinds in declaration order, single and pooled alike; 06 was applied with the corrected order.

## For Ben, in plain terms

Each frame, the game checks every waiting piece of script to see if it should run, and today that check is too slow. The fix is to have the compiler write out a custom check for each kind of character, instead of using one general-purpose checker that has to rediscover everything every frame. It is about twice as fast with a small game and nearly three times as fast with a crowded one, it uses less memory, and the game behaves exactly the same. **Shall we adopt it?**

## Appendix: reproducing the measurements

gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798; the binary at `/Users/ben/git/gbcli/target/release/gbcli` has mtime Nov 7 18:03, the one S1 used), RGBDS 1.0.4. I worked on a scratch copy of `spikes/s1/` and `spikes/s3/include/` (outside the repo, per the brief) with `include/cw.inc` added (below). `s1.py` was patched so that its `sched` mode takes a comma-separated ROM list as its third argument and names sessions `cw-<rom>`. Run `python3 spikes/s1/s1.py sched WORKDIR plat11,syn64,cw11,cw11p,cw64,cw64p,cw64l` (after `mkdir WORKDIR/.gbcli`). Raw `measure SchedBegin..SchedEnd`, 60 iterations: plat11 526, syn64 3,041–3,158 (both reproduce S1), cw11 267, cw11p 378, cw64 1,138–1,225, cw64p 1,713–1,800, cw64l 1,510–1,597. Bodies per tick: 7 at 11 trails and 27 at 64. **S1's finding counts syn64 as 28 resumed / 24 null with 112 M of bodies.** The ROM has 27 / 25 (the ship has one null trail and three resumed), so its overhead is 3,041 − 108 = 2,933, exactly the table's prediction, not 2,929.

The ROMs reuse S1's records with the new offsets. `cw11` and `cw64` follow assumptions 1 and 2. `cw11p` makes each of S1's 11 trails a T record. `cw64p` makes each `every frame` an R record that is resumed and each `on hit` an R record that is null. `cw64l` is cw64 with `CW_POOL` loops. The shapes:

```
MACRO CW_D ; entry                         ; 6
	call \1
ENDM
MACRO CW_R ; offset                        ; 18 resumed / 11 null
	ld h, d
	ld a, e
	add \1
	ld l, a
	ld a, [hl+]
	and a
	jr z, .n\@
	ld l, [hl]
	ld h, a
	rst RST_JPHL
.n\@
ENDM
MACRO CW_T ; offset {tlo, thi, hi, lo}     ; 26 not due / 39 due / 26 at 0 / 19 null
	ld h, d
	ld a, e
	add \1
	ld l, a
	ld a, [hl+]
	or [hl]
	jr z, .rdy\@
	dec l
	ld a, [hl]
	sub 1
	ld [hl+], a
	jr nc, .nb\@
	dec [hl]
	jr .n\@
.nb\@
	or [hl]
	jr nz, .n\@
.rdy\@
	inc l
	ld a, [hl+]
	and a
	jr z, .n\@
	ld l, [hl]
	ld h, a
	rst RST_JPHL
.n\@
ENDM
MACRO CW_SLOT ; slot, kind walk            ; 20 live (with the walk's ret) / 9 free
	ld de, \1
	ld a, [de]
	add a
	jr z, .f\@
	jr c, .f\@
	call \2
.f\@
ENDM
MACRO CW_POOL ; slot0, capacity, stride, kind walk   ; 35 per live slot
	ld de, \1
	ld c, \2
.slot\@
	ld a, [de]
	add a
	jr z, .next\@
	jr c, .next\@
	push bc
	call \4
	pop bc
.next\@
	ld a, e
	add \3
	ld e, a
	jr nc, .nc\@
	inc d
.nc\@
	dec c
	jr nz, .slot\@
ENDM
```

The cw11 scene walk: `ld de, SCN / CW_R 2 / CW_R 4 / CW_R 6 / CW_SLOT HERO0, HeroWalk / CW_SLOT WALK0, WalkerWalk / CW_SLOT WALK0+20, WalkerWalk / ret`, with `HeroWalk: CW_D StubRet / CW_R 25 / CW_T 27 / ret` and `WalkerWalk: CW_D StubRet / CW_T 16 / ret`. The cw64 scene walk: `ld de, SCN`, then `CW_T 1+4K` for K = 0..11 (each one re-arms itself to 40 + K), then `CW_SLOT SHIP0, ShipWalk` (`CW_D / CW_R 18 / CW_R 20 / ret`), then 24 × `CW_SLOT …, SlotWalk` (`CW_D StubRet / ret`) at stride 16. The scratch copy isn't in the repo. If this is adopted, its `rom/cw*/` and `cw.inc` belong in `spikes/s1/`.

## Independent break (Fable, 2026-11-07): AGREE

Briefed with the proposal's conclusion, the findings and the design, not this doc's reasoning. Its verdict, verbatim from its report file (`MPA6Ll-break.md`, session scratchpad), follows. The main thread applied the edit above with amendments 1-6 folded into 06 ▸ Lowering waits (amendment 6's `patterns.md` errata is left for the S7 lowering, as a job note on `MYJqDT`), and re-measured cw11, cw64 and cw64p from `spikes/s1/` (267, 1,138 and 1,713 M raw; 239, 1,030 and 1,605 net of bodies).

> # Break attempt: the compiled per-scene, per-kind walk (leaf MPA6Ll)
> 
> Independent critic, briefed without `project/2026-11-07-rec-scheduler-walk.md`. Read-only; no git. Measurements re-run on copies in `/private/tmp/claude-501/-Users-ben-git-loadhigh/189418f0-7053-477e-af12-bdf5a1206a2f/scratchpad/MPA6Ll-crit/work` with `python3 -I /private/tmp/claude-501/-Users-ben-git-loadhigh/189418f0-7053-477e-af12-bdf5a1206a2f/scratchpad/MPA6Ll-crit/remeasure.py <work>` (gbcli `/Users/ben/git/gbcli/target/release/gbcli`, 600 frames with `A@0 -A@5 RIGHT@100 -RIGHT@300`, `measure SchedBegin..SchedEnd --iterations 60`).
> 
> ## Verdict: AGREE, with amendments that do not change its substance
> 
> No serious problem found. The order is 04 §3's in every case I could construct, because the proposal changes only *how* the same per-trail state is visited, not which state exists or when it is written; the two places where the walk's tick-boundary behavior is ambiguous are ambiguous in the old walk too (listed under "inherited", for S2). The evidence reproduces exactly and measures the same logical trail states as S1's plat11 and syn64, reclassified by the real programs' `waits` facts.
> 
> ## 1. Evidence: confirmed
> 
> Re-measured raw cycles (min / max), minus 4 M per stub body, against the claims:
> 
> | ROM | raw min | raw max | bodies | overhead | claimed |
> |---|---|---|---|---|---|
> | plat11 (S1) | 526 | 526 | 28 | 498 | 498 |
> | syn64 (S1) | 3,041 | 3,158 | 112 | 2,929 | 2,933 |
> | cw11 | 267 | 267 | 28 (7 bodies) | **239** | 239 |
> | cw11p (every trail T) | 378 | 378 | 28 | 350 | — |
> | cw64 (variant d) | 1,138 | 1,225 | 108 (27 bodies) | **1,030** | 1,030 |
> | cw64p (every handler R) | 1,713 | 1,800 | 108 | **1,605** | 1,605 |
> | cw64l (d, pools looped) | 1,510 | 1,597 | 108 | 1,402 | — |
> 
> The macro arithmetic matches to within 4 M: cw64 = 12 × 26 (T not due) + 62 (ship) + 24 × 26 (slot 20 + D 6) + 7 + 29 dispatch = 1,034; cw11 = 43 + 63 + 2 × 52 + 4 + 29 = 243. The per-shape costs in `cw.inc` are right by instruction count (R resumed 18 / null 11; T not-due 26, null 19; `CW_SLOT` live 16 + `ret` 4). The borrow path of `CW_T` is correct ($0100 → $00FF; 1 → 0 resumes this tick, as §9's walk does).
> 
> **Same mix as S1?** Yes, state for state. plat11's 7 resumed / 4 null become, in cw11: scene R-resumed + 2 R-null; hero D + R-resumed + T-null; walkers D + T-resumed (timer 0) each. syn64's 28 resumed / 12 counting / 24 null become, in cw64: 12 T counting, ship D + 2 R-resumed, 24 × D, 25 `on hit` trails absent. The reclassification is what `spikes/s4/shmup.ldh` actually says (file:line): `Shot`/`EBullet`/`Dart`/`Turret`/`Boss` `every frame` handlers never wait (:125, :133, :152, :166, :187); every pool `on hit` never waits (:151, :164, :181 — the Boss comment at :184 says it chose a counter over a yield on purpose); the only waiting handler is the ship's `on press a` (:74–80, `wait 8`), which cw64 does not model (its ship has D + 2 R; the real one is T + D + R, about +20 M). The platformer agrees with cw11's comment: `on hit Walker` (:58) and `every frame when !dead` (:68) never wait; the walker's main reaches `wait 30` (:131) so it is T; the hero's race has `wait 90` (:90) so its branch is T. Slot sizes and strides differ from S1 (16-byte slots at page bases) but the unrolled walk uses absolute addresses, so stride never enters the count.
> 
> **The fallback claims** hold by arithmetic: a bitmask with the loop walk still pays 36 per live slot + 11 table end per owner (25 owners = 1,175) plus 35 per resumed trail (28 = 980) → ≥ 2,155 before any null/counting saving; even a halved resume path leaves > 1,500. A branch cap does not touch this mix (no branches in slots). SUSPECTED only in that I did not build these variants.
> 
> **The ROM figure is the one soft number.** "+467" is the whole-section delta cw64 − syn64 (`$04b3` − `$02e0`), which nets out −72 B of cheaper re-arm bodies (cw64's `Wait{K}` is 11 B, syn64's T6 form 17 B) and smaller images. The walk code itself (SchedSceneWalk + kind walks to section end) is 156 B vs 72 B at 11 (+84) and 696 B vs 134 B at 64 (+562), less the ~41 B shared `SchedWalk` that retires. Not a problem (cw64l is 454 B and 1,402 M), but say it that way.
> 
> ## 2. Order under 04 §3: preserved (traced case by case)
> 
> - **Spawn mid-tick.** `CW_SLOT` is the old slot test verbatim (`ld a,[de] / add a / jr z / jr c`): free and reserved (bit 7) slots are skipped; kill-pending (bit 6) reads as live until phase 5. A spawn into a lower slot during the walk is already past; into a higher one it is reserved. Identical to §9's loop.
> - **`emit`.** Synchronous entry is the emitter's code, not the walk's. A never-waiting event/`on hit` handler has no record and needs none (it can never be "mid-wait", so 04 §2's ignore rule is vacuous). A waiting one keeps its R/T record; "enter only while null" is unchanged; a wait after `emit` writes the record and the handler resumes in its declaration position because that is where its `CW_R`/`CW_T` sits.
> - **`suspend others`.** Not in any measured ROM (nor in S1's: `WALK_POOL` in `spikes/s1/include/rt.inc:340` has no `wSuspend` test either, so the comparison is fair). See amendment 2.
> - **`race`/`par`.** Branch records sit after the parent, so a fork reached this tick is followed by its branches this tick (both walks). Abort = null the resume; a later branch aborting an earlier one that already ran, or an earlier one aborting a later one before its test, both behave as before. One cost nit: amendment 3.
> - **`goto`/`finally`.** Phase 5's work on the records; a D handler can never be live at phase 5, so it has no `finally` to run. Unchanged.
> - **Protocol-typed actors.** Pools are `Kind[N]` (01-language:38, :176), so the kind per slot is static and the per-kind walk needs no dispatch on the kind byte. Protocol references don't enter the walk.
> - **`every frame` vs `on press` vs `when`.** D calls the body / the T9 edge block / the `when` edge block every tick in declaration position, which is exactly the trigger test the old walk ran; `every N` and any handler reaching `wait N` is T.
> - **Generation check.** Not the walk's; unchanged.
> - **Interpreter.** Compared state excludes resume points and timers (04 §11), so record shapes are invisible to the oracle; the interpreter's own scheduler order is untouched.
> 
> ## 3. "Never waits" is decidable, and a wrong answer cannot be silent
> 
> `waits` is already computed transitively over an acyclic call graph (03-types:62: D-PROC-WAITS, D-TASK-NEVER-WAITS, D-RECURSION), and an `asm proc` cannot wait. The proposal needs it to become two-valued (any wait → not D; a *timed* wait — `wait N`, `every N`, `cut [fade N]` — anywhere reachable, including through an `await`ed task, → T; otherwise R). Both are syntactic and the std tasks (`menu`) are LoadHigh source, so the fact exists for them too. If the fact were wrong, the lowering would have no record (D) or no timer slot (R) to emit a `WaitTicks` into; make that an internal assertion (amendment 4) and it is a compiler crash, not a divergence.
> 
> ## 4. Scale
> 
> ROM per scene ≈ 7 B + Σ scene trails (R 14 B, T ~30 B) + 12 B per unrolled slot + one walk per kind (shared). A 28-slot shmup stage ≈ 700 B; an RPG of 15 small scenes ≈ 4–5 KB total across banks; `CW_POOL` halves the slot part when ROM matters. Compile time is linear in slots. The only placement question is amendment 5.
> 
> ## 5. Better option missed? No — but there is headroom
> 
> A one-entry kind walk (every pool kind in the shmup) can be inlined at the slot site (`call Body` instead of `call KindWalk` → `call Body` → `ret` → `ret`), saving 10 M per live slot: about 790 at 64 instead of 1,030. A per-pool live list rebuilt in phase 5 saves little over the 9 M slot test. Neither changes the recommendation; the first is worth noting as the reserve if a real stage lands near 1,500.
> 
> ## Amendments
> 
> 1. Report ROM as walk-code bytes (+84 at 11, +562 at 64, −41 shared) and name `CW_POOL` as the per-pool fallback `ldh budget` can pick.
> 2. Specify suspension: a 7 M `wSuspend` test at the top of the scene walk that branches to a second straight-line walk visiting only the trails that can be suspenders (statically known), plus per-pool bits for `suspend pool`. Cheaper than §9's per-pool test; the shmup's Stage (:238) and the platformer's Level (:160) both use `suspend others`, so the shipped figures carry ~7–20 M more.
> 3. Abort of a T-shaped branch zeroes the timer as well as the resume; otherwise the walk counts a dead timer at 26 M a tick instead of 19 until it expires.
> 4. Make `waits` three-valued (none / untimed / timed), transitive through `await`, `cut` and `every N`; assert in lowering that no timed terminator lands in an R trail and no wait in a D handler.
> 5. Say where shared kind walks live when a kind is used by scenes in different banks (ROM0, or duplicated per bank).
> 6. Doc hygiene the claim "04 unchanged" should carry: 03-types:41 still says "singles in spawn order"; `spikes/patterns.md` §8–§9 are frozen under hash `79e5e674…` that S7 lowers from, so this is an errata step like D1, not a quiet edit; 06 ▸ Trails/Resume/Handlers and the "scheduler walk per trail" line in 06 ▸ Budgets change.
> 
> ## Inherited ambiguities (not the proposal's; for S2 to pin)
> 
> - An `emit` from an earlier owner enters a later owner's handler, which then `yield`s or `wait N`s; both walks then visit that record *this tick* (timer 0 → resumed; timer N → counted), so the wait is one tick shorter than when the emitter comes later in the order. 04 §3 says "resumes … in later ticks". SUSPECTED divergence from the interpreter, same under either walk.
> - 04 §3 says a slot killed mid-`for` is skipped because "its generation changed", while phase 5 is where generations bump and the slot byte's bit 6 keeps the actor live for its own turn. Both walks run a kill-pending actor's trails this tick.
