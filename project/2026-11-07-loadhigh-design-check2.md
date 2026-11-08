# Check 2: LoadHigh design, Revision 2 (2026-11-07)

A short second check of Revision 2, done before the spikes are detailed from it. It is a delta check of the paragraphs Revision 2 changed, not a re-review. **Design checked:** the working tree. The session's git snapshot puts HEAD at `176a87b`. Revision 2 itself is `61eeea4`, and `95cf7ba` after it records the fourth-round rulings and updates 11. I did not run git, as ruled for subagents, so I don't cite a diff between the two commits. Every line number below is from the working tree. **Checker:** Opus, `--as opus-check2`, job leaf `U33DLI`.

**Read:** the first check ([2026-11-07-loadhigh-design-check.md](2026-11-07-loadhigh-design-check.md)) in full; the [rulings](2026-11-07-rulings-design-review.md), all four rounds; the index's Revision 2 table, used only as a map; parts 03, 04, 05, 06, 10 and 11 in full; part 01's Pong block (01:22–124); and greps over 08, 09 and `scripts/ldh.lark`. **Not done:** the grammar check (`uv` is not on this machine's PATH); parts 02, 07 and 09 beyond the greps; gbcli source beyond what the first check verified.

**Markers** are as in the first check. **[V]** means the cited source says what I state. **[I]** means my own arithmetic or reasoning, shown. **SUSPECTED** means plausible but unconfirmed, with what would confirm it. Line numbers are `part:line` in `project/design/0N-*.md`.

**New hardware source**, fetched 2026-11-07 through the fetch tool, which summarizes and quotes pages. *Pan Docs ▸ Tile Maps*, Window section: "The content of the Window is not scrollable; it is always displayed starting at the top left tile of its tile map." and "The only way to adjust the Window is by modifying its position on the screen, which is done via the WX and WY registers." Every other fact below comes from the first check's source list.

## In brief

**0 blockers, 4 majors, 4 minors, 4 nits.** **Verdict: ready for spikes after the named fixes.** Each fix is a sentence or a criterion. None reopens the model, and none needs Ben.

C1–C10 are closed in the text. I redid the hardware arithmetic of every new mechanism, and it holds. The line-7 split, the cut tick table, TMA = 188, `length + E` and the protocol layout are all sound.

The four majors sit where two Revision 2 mechanisms meet:
- **K1:** a cut does not say what happens to a published frame and queued writes that are still pending.
- **K2:** S3(d)'s position bound fails by construction.
- **K3:** two writers own LCDC's map-select bit.
- **K4:** the shared `double` map puts the window's rows where the window cannot display them.

K1 and K2 block S3. K3 and K4 block S3(b)(3) and S4's blocks transcription.

## Findings, most severe first

Severity is as defined in the first check. **major:** it will mislead a spike or cost rework if not fixed before the spikes are detailed. **minor:** fix in passing. **nit:** cosmetic.

### K1 — major — A cut leaves the published frame and the queued writes undefined, so old writes land on the new picture

- [V] Step 1 of the VBlank handler runs when `wCutPending` is set. It turns the LCD off and "go[es] to step 5", which skips step 2 (consume `hFrameReady`, copy the boundary, run DMA, restore the registers) and step 3 (drain) (06:78). 05:24 says the same: "skips DMA and the drain (the body writes VRAM and OAM directly)". Nothing says what happens to entries already in the queue, or to the armed tick's publication. I grepped every part for flush, discard and stale handling near a cut and found none.
- [I] With a bare `cut { }` reached in tick T, the owners that ran earlier in tick T, and the cutting trail before its statement, queue their writes in tick T. The handler doesn't drain them, the body redraws VRAM directly, and the LCD comes back on. At the next VBlank `hFrameReady` is still set from tick T, so steps 2–3 drain tick T's entries *on top of* the body's redraw. A concrete case: Sokoban's last `settile` before `cut { draw next level }` paints an old-level tile onto the new level.
- [I] The same thing happens on every scene change. The implicit cut runs the new scene's first tick with the LCD off (04:129). The `goto` tick's old-scene writes, such as Pong's `show_scores()` before `goto Result` (01:96–97), are still queued, so they drain onto the new scene's map. The interpreter applies them before the body, in order, so the ROM's picture and the interpreter's logical framebuffer disagree.
- [V] The scene's first tick, running with the LCD off, must publish its register shadows and OAM. But "the main loop writes `wCommitEnd` only while the flag is clear" (05:22), and the flag is still set from the old scene's tick. [I] No VBlank arrives while the LCD is off, so if the main loop waits for the flag to clear, it never resumes; if it doesn't wait, the rule is broken.
- [V] S3(b)(2) and (4) put no background write in the cut's statement tick (10:50), so they pass with this open.

**Fix.** Define the cut path in 05 ▸ Cuts and 06's step 1. After the LCD goes off, the main loop first drains the whole queue up to the published boundary straight to VRAM. That is unbudgeted and legal, since the LCD is off. It then clears `hFrameReady`, and only then runs the body or the new scene's first tick. 04 §7's table then says "queued writes land before the body", which the interpreter matches. Add a `settile` in the statement tick to S3(b)(2), and a `text` in the `goto` tick to S3(b)(4).

### K2 — major — S3(d)'s position bound fails by construction for a correct split

- [V] S3(d) passes only if "the split's two writes land at `ticks_into_line` ≥ 738 on line 7 in every frame" (10:52). 738 is S3(c)'s bound, dot 80 + 289 = 369, which assumes "10 objects and the window" on the line (10:51).
- [V] On line 7, objects are off above the split (05:44; 06:86). By the design's own arithmetic, line 7's mode 3 is at most 172 + 7 + 6 = 185 dots, so it ends by dot 265 (05:44). The busy-wait stores land at most 17 M-cycles = 68 dots after mode 0 is seen (05:44).
- [I] So the writes land by dot 265 + 68 = 333, which is `ticks_into_line` ≤ 666 at 2 ticks per dot (912 per line [V `raster.rs:14–16`, via the first check]). That is below 738 in every frame. A correct implementation FAILs, and the FAIL branch would then change "the split path itself" (10:52), the wrong thing.

**Fix.** Bound line 7 by its own maximum mode-3 end: ≥ 2 × (80 + 172 + (SCX mod 8) + 6) ticks, so ≥ 530 at the worst SCX. The upper bound is < 912 + 160 (before line 8's mode 3). Keep zero jitter in the screenshots as the primary criterion.

### K3 — major — LCDC's BG-map bit has two writers, so a `double` flip is undone at the next VBlank

- [V] Every VBlank with a published frame writes LCDC from the register shadow (06:78 step 2; the shadow list is at 04:108 and 06:59). The flip is "a single LCDC bit-3 write after the group's last byte", executed by the drain in step 3 (05:22; 06:78).
- [I] The tick writes the LCDC shadow during the tick, but it can't know when the drain will reach the flip entry. That is often a VBlank or two later: a group over B "drains over two frames" (05:111). So the VBlank after a flip rewrites bit 3 from the shadow, and the flip is reverted. If the drain updates the shadow instead, it races the main loop, which writes the same byte each tick.
- [V] The split handler also stores an LCDC value "loaded into registers before the wait" (05:44; 06:80, "the entry's WX and LCDC values"). If that value is the schedule table's constant, it resets bit 3 mid-frame below the HUD in any `double` scene with a top HUD. SUSPECTED as to the source of the value, because 05:44 and 06:80 don't say whether it is a constant or read from `rLCDC`; the text would confirm it either way.
- [I] S3(b)(3) would catch the first case as a FAIL, but its FAIL branch names the catch-up or `double` itself (10:50), not register ownership.

**Fix.** Make the drain the only owner of bits 3 and 6, through an HRAM map-select byte that the flip toggles. The step-2 restore merges that byte into the shadow's other bits. The split handler stores `rLCDC | OBJ` read at entry, not a table constant. This costs 2–3 M-cycles, within the 48 M-cycle HBlank [I: 05:44's arithmetic].

### K4 — major — The shared `double` map puts the window's rows where the window cannot show them

- [V] "the compiler lays the window's rows below the background's in *both* maps" (04:112). "Its two-row HUD shares the `double` map's lower rows (… 18 + 2 ≤ 32)" (05:111). The same wording appears at 09:70.
- [V Pan Docs ▸ Tile Maps] "The content of the Window is not scrollable; it is always displayed starting at the top left tile of its tile map." So a window always shows map rows 0, 1, … and can never show rows 18–19. 05:44 already relies on this when it lays the message box's rows *after* the HUD's rows starting from row 0.
- [I] The physical layout is the reverse. The window's R rows go at rows 0..R−1, and the background goes at rows R..R+H−1 with SCY offset by 8R; the camera never scrolls into rows 0..R−1. The ≤ 32 arithmetic of D-DOUBLE-WINDOW-ROWS (03:92; 08:61) is unchanged.
- [I] Also unstated: whether the window flips with the background (LCDC bit 6 toggled with bit 3, with HUD writes then becoming twinned `double` entries) or stays on one map (HUD writes visible and budgeted, the other map's rows 0..R−1 unused). Both work, but the drain and the checker need to know which.
- Why it matters: S4 transcribes "`map well … ram double` with its two-row HUD in the shared map" as a first case (10:55), so the paper check would accept a layout the hardware can't display.

**Fix.** Rewrite 04:112, 05:111 and 09:70 as "window rows first, background below, offset by SCY". Then choose and state one rule for bit 6. Leaving it on one map is simpler, and K3's map-select byte then holds bit 3 only.

### Minor findings

**n1 — minor — S3(a)'s "2× margin" is 1× at the PASS corner.** [V] "B ≥ 112 and E ≤ 8, so that … 56 + 7 × 8 = 112 … fits with 2× margin on the bytes" (10:49). [I] At B = 112 and E = 8, the charge is 112 of 112: it fits with zero margin. The 2× is spent entirely by E. **Fix:** either PASS on B ≥ 2 × (56 + 7E) using the measured E (B ≥ 168 at E = 4), or say "fits, without margin, at the worst corner".

**n2 — minor — It is unstated when a `double` entry's physical map is decided.** [V] Entries "go to whichever of `$9800`/`$9C00` is hidden" (05:22; 04:112). [I] The tick appends entries while earlier flips are still queued, so "hidden" at append time can be wrong by the time the entry drains. **Fix:** the entry carries a logical "double, front/twin" tag, and the drain resolves the address against K3's map-select byte. Alternatively, the appender tracks the queue-side flip parity.

**n3 — minor, SUSPECTED — The queue's head pointer may be read torn by the main loop.** [V] An append into a full queue waits (05:22), so the main loop must read the head that the handler advances. [I] If the head is 16-bit, a VBlank between its two loads gives a wrong free-space figure, which is C1's torn boundary in the other direction. The design gives queue capacities above 256 ("doubled for a `double` map's share", 05:22). **Confirm** by stating the pointer width. **Fix:** a page-aligned queue of at most 256 bytes with one-byte offsets, or read the head with IME off.

**n4 — minor — The fade schedule is undefined unless N is a multiple of 4.** [V] Steps happen at "T+1, T+1+N/4, …"; the fade-in occupies T+N+1 … T+2N−1, which is N−1 ticks (04:121–123). [I] For N = 16 that gives T+17, 21, 25, 29, all within T+31, which is fine. N/4 is fractional for N = 1–3, 5, 6 and so on. **Fix:** steps at T+1+⌊kN/4⌋, or require N to be a multiple of 4 and add a diagnostic.

### Nits

| # | where | what | fix |
|---|---|---|---|
| x1 | 04:157 | "B is one measured constant for edition 1" contradicts the fourth round's B and E (rulings:69) | "B and E are measured constants" |
| x2 | 03:68 | the Revision 2 quote says the writable-actor rule is "raised for Ben"; it was ruled in the fourth round (rulings:68) | point at the ruling |
| x3 | 04:9, 05:24 | "`ticks` does not advance while the LCD is off" / "`ticks` is frozen", but a scene's first tick runs with the LCD off and advances `ticks` (04:129) | "between ticks" |
| x4 | 04:126, 10:53 | "white frames = `lcd_off` + 1 = 2" depends on how gbcli's `LcdOffLog` counts a 0.1-frame off period. SUSPECTED; confirm by reading `LcdOffLog`'s frame accounting before S3(e) is detailed | state the counting rule in S3(e) |

## C1–C10: closed?

| finding | verdict, with where in the text |
|---|---|
| C1 frame published piecemeal | **closed** on the normal path: one byte set last (04:108; 05:22), `hDrainEnd` copied with IME off (05:22; 06:78), input latched in phase 1 (04:24), a tick is phases 1–6 (04:26), register restore (06:78), S3(b) with movers, scroll and palette (10:50). The cut path is new: K1 |
| C2 Pong | **closed**: `pool paddles` (01:38), `Ball.alive` guard (01:44), `rand` hoisted (01:89), `<= -8 \|\| >= 160` (01:93), y 72 (01:85; arithmetic at 01:124 holds [I]: 136 rows, 64 + 8 + 64). I re-read the block against 03 and 04 and found no violation |
| C3 kernel parameter types | **closed**: protocols (03:38–43), the grid block (05:86–103), `talk`/`interact_target`/`flicker`/`offscreen` (05:53, :108–109), the OAM build over `Actor` (05:20), one `menu` result type (04:139), grammar (`ldh.lark:23, :42, :80–81`), the fourth-round writable actors (03:66) |
| C4 split timing | **closed** in the mechanism: LYC = 8N − 1, busy-wait, WX = 167 (05:44; 06:80, :86). HBlank ≥ 456 − 80 − 185 = 191 dots ≈ 48 M-cycles against ≤ 17 [I, redone]; line 7 starts at 1,140 + 7 × 114 = 1,938 (06:78) [I]. The spike criterion is new: K2 |
| C5 oracle counters | **closed**: `measured` not compared, `tear_unallowed` fails by tick (04:114, :147; 06:114; 10:46) |
| C6 cut timeline | **closed**: tick table (04:118–126), 2N and 1 consistent with resume at T+2N and T+1 [I]; `goto` in a body (04:128) gives N + 1 + N ticks + 1 off frame = 34 for N = 16 [I, redone], at A5's edge as stated; TMA = 188 → 4,096 ÷ 68 = 60.24 Hz, 0.85% fast [I]; one LCD-off figure. Nits n4 and x3 |
| C7 budget unit | **closed**: `length + E` in the drain, the checker and the interpreter (04:108; 05:22; 06:78, :92); 112 corrected (10:49). Minor n1 |
| C8 `double` stale | **closed** as a mechanism: twins behind the flip, both maps drawn at the cut, `wTear` for the visible map only (04:112, :114; 05:22), S3(b)(3) with two redraws (10:50). The seams are new: K3, K4, n2 |
| C9 S4 parse-only | **closed**: a second-agent type-and-effect pass with a checklist and a threshold (10:55); R13 moved to S2's event-order case (10:25, :46) |
| C10 spike criteria | **closed** item by item: S0's statement, its swap seed and its S3 dependency (10:42); the doctor criterion dropped (10:42; 11:11); S3(b)(2)'s white-frame exemption (10:50); S3(c)'s position bound (10:51); S8 deferred (10:63); S1's mix (10:44); R2 (10:14); R7 (10:19); S6 (10:59); the running order (10:40) |

## What I checked and found sound

- **The one-byte publication.** On the normal path it is consistent across 04:108, 05:20–22 and 06:78. The boundary is copied into HRAM inside the ISR with IME off, the main loop writes `wCommitEnd` only while the flag is clear, and a lag frame keeps the previous objects, background and registers while a backlog drains to the handler's own limit. Input latched in phase 1 makes "every handler sees one sample" true on the ROM.
- **The budget arithmetic.** B ≈ (1,140 − 160 − 120) ÷ 5.5 ≈ 156 and E ≈ 22 ÷ 5.5 = 4 [I]. VBlank steps 1–4 at ≈ 1,105 against 1,140 [I]. R3's 5 + 2 entries and 24 + 32 bytes match S3(a)'s 56 bytes in 7 entries. Solving b and e from two entry shapes is well-posed, and S3(a) can fail.
- **The line-7 split.** The arithmetic is above. The audio tick runs after `ei`, so the split preempts it. The busy-wait is ≤ ~66 M-cycles in practice (mode 2 + mode 3), charged at 114. Avoiding the chained mode-0 interrupt is justified by the DMG STAT-write quirk. Restoring WX, LCDC and LYC every frame closes C1's register gap.
- **The cut table.** The rows are internally consistent for N divisible by 4. The body runs between ticks with no trace record, a scene's first tick is a real tick, and the timer schedule is consistent between 04:126 and 05:24.
- **Protocols.** Field-only conformance with shared offsets is feasible for a whole-program compiler, because padding always makes a shared offset possible and the per-kind table covers the rest. `Gridded` and `Pushable` sharing `cell` resolve to one field. The exclusivity of `push`'s mover against `Pushable` iteration is stated (05:103; 03:66). `P?` takes 3 bytes against `Kind?`'s 2 (03:43). S7 lowers both layouts (10:61).
- **The proc-position rule** (03:61) is applied in Pong (01:89), the platformer (05:73) and grid (05:94). It makes expressions pure, which removes the evaluation-order question.
- **The exclusivity extensions** cover read-only arguments, actor references, protocol iteration and `inout` on `proc` only (03:66). They agree with the fourth round (rulings:68).
- **Part 10.** Every restated criterion can fail and names what a FAIL changes, except K2, which cannot pass. S3(b)'s fifth run proves the tear detector. S0's swapped-handler seed is a real lowering-class divergence.
