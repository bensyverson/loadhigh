# Portability audit: keeping an NES target possible

2026-11-07, job leaf `eyPDLd`. Asked for by the [eighth-round ruling](2026-11-07-rulings-design-review.md) ▸ Eighth round: edition 1 must not close the door on an NES target. **Nothing is being ported.** This doc does two things. It audits design parts 1–4 and 8 for every place a Game Boy fact has leaked into a word of the language. It also names the seams in the toolchain (parts 6, 7, 9) where a second target would plug in. Everything here is a recommendation. Reclassifying a language word is Ben's call, and the questions for him are at the end.

**Classes.** **(a)** means the same on the NES; nothing to do. **(b)** restate in target-neutral terms in 04 (or wherever the word is defined) and put the Game Boy realization in 05/06. **(c)** move out of the language into a target library, `std.hw.gb`, that a program reaches only by `use`.

**Sources.** NES facts come from the NESdev wiki, fetched 2026-11-07 and cited by page as [V nesdev ▸ Page]. Facts I could not confirm on a fetched page are marked [R] (from memory, unverified). Game Boy facts are the design's own, with its markers.

## Summary

Counts: **(a) 12, (b) 20, (c) 2**, 34 items in all. Fifteen of the twenty (b) items only move prose, rename a trace field or turn a constant into a per-target constant. Five change a word of the language, and so do both (c) items. Those seven, plus one batch question for the prose moves, are the rulings Ben is asked for (§ For Ben). "Cost" means cost to edition 1, which is on paper today.

| # | Game Boy fact | where | class | recommendation | cost to edition 1 |
|---|---|---|---|---|---|
| A1 | the model: scripts that wait, `fn`/`proc`/`task`, scenes, pools, events, the oracle, determinism | 01–04 | a | none | none |
| A2 | one tick = one frame (59.73 Hz) | 04 §1 | a | note that NES NTSC is 60.10 Hz and PAL 50.01 Hz: a tick-counted game is ~17% slower in real time on PAL | none |
| A3 | the eight buttons `a b start select up down left right` | 02, 04 §3 | a | none: the NES pad has the same eight; a second pad would be additive | none |
| A4 | no hardware multiply or divide | 03 ▸ machine table | a | none: the 6502 has none either | none |
| A5 | art is 2-bit shade indexes 0–3 | 09, 03 | a | none: NES tiles are 2 bits per pixel too; only the encoding differs (seam T5) | none |
| A6 | the 8×8 font; text is tile writes | 01 ▸ absent, 05 | a | none | none |
| A7 | commit groups, tears, `ram`/`edits` maps (video memory can't be written while the screen draws) | 04 §7 | a | none: the NES has the same rule | none |
| A8 | sprite flip, no background flip, metasprites, one global 8×16 object mode | 05, 09 | a | none: the NES's 8×16 mode is global too (PPUCTRL bit 5) | none |
| A9 | a pool slot never crosses a 256-byte page | 03, 06 | a | none (S1: carries over to 6502 indexing) | none |
| A10 | `saved` vars and `game { sram: 8k }` | 01, 05 | a | none: NES carts put 8 KB of battery RAM at `$6000` | none |
| A11 | `cut` as a construct: display off, unbudgeted writes, no tick | 04 §7 | a | none for the meaning; the frames it shows are B2 | none |
| A12 | the OAM order rule and the flicker kernel | 04 §7, 05 | a | none; the per-line limit is B11 | none |
| B1 | Goal 1 says a program "fits the Game Boy's memory"; the non-goals say "nothing past the GBC" | 01 ▸ Goals, Non-goals | b | "fits **its target's** memory"; add "an NES target is kept possible (eighth round)" to the non-goal | prose |
| B2 | `cut` shows **white** frames; `lcd_off`; the LCD may be turned off only in VBlank; audio is paced by the timer (TMA = 188) while it is off | 04 §7 | b | 04 promises "**blank** frames, `display_off` + 1"; the GB facts (white, TMA, LCDC) move to 05 ▸ Cuts | prose; one renamed trace field (B18) |
| B3 | a fade "steps through 4 shades to white" via BGP | 04 §7, 05 | b | 04: "four palette steps to the blank color"; the GB register in 05 | prose |
| B4 | `hud` is the GB window (WY/WX, the LYC split, objects off above it) | 04 §7, 05 | b | 04 defines `hud` as "N rows that do not scroll and that sprites do not cover"; the window and split go to 05. NES: a sprite-0 or mapper-IRQ split | prose |
| B5 | `text … on win`, `clear(win)`: the layer is named for the GB window | 02 ▸ `layer`, 04 §7 | b | define `win` as "the scene's fixed layer (its `hud` and `messages` rows)"; renaming is optional (**ruling R4**) | prose, or a one-token rename |
| B6 | `double` is "the second BG map", plus D-DOUBLE-WINDOW-ROWS's 32-row rule | 03 ▸ machine table, 04 §7, 08 | b | 04 defines `double` as "a back-buffered map: lag, not tear"; the 32-row arithmetic and the window sharing go to 05; the code's message reads from the target profile | prose |
| B7 | `raster scx { … }` names a GB register as the band's target; the IDENT is used two ways (S4 writes `raster road` and `raster scy`); `line` runs 0..144 | 01, 02 ▸ `raster`, 04 §7 | b | give the band a neutral target, `scroll.x`/`scroll.y`, apart from the schedule's name (**ruling R3**); `line` runs over the target's screen | grammar: one optional target phrase |
| B8 | B and E are derived from VBlank's 1,140 M-cycles; D-WRITES-EXCEED-BUDGET | 04 §7, 08 | b | 04 already calls them measured constants: state them as **per target and region**, with the arithmetic in 06 | prose |
| B9 | how a frame is published (`hFrameReady`, the LCDC/SCX/BGP/WX shadows) is in 04's normative text | 04 §7 | b | 04 keeps "one publication per tick; a lag frame shows the previous frame whole"; the bytes and registers go to 05 | prose |
| B10 | the screen is 20×18 tiles / 160×144 (`text at` range check, `picture 160x144`) | 03 ▸ machine table, 09 | b | the checks read the target's screen (NES 32×30 tiles, 256×240) | constant table |
| B11 | OAM holds 40, 10 per line (W-OAM-OVERSUBSCRIBED, `expect oam.max_per_line <= 10`, flicker "exceeds 10") | 03, 05, 07 | b | per-target constants (NES 64, 8 per line) | constant table |
| B12 | WRAM is 8 KB (D-WRAM-OVERFLOW's "8,192 available") | 03, 08 | b | per-target RAM regions (NES 2 KB plus an optional 8 KB on the cart) | constant table |
| B13 | ROM banks are 16 KB; `map … bank 3` pins a numbered bank | 02 ▸ `map_opt`, 03, 06 | b | a numbered bank does not survive a different bank size: make the pin a named group (**ruling R5**) | grammar: INT → IDENT; S4 corpus uses `bank 2`/`3` |
| B14 | palettes: 4 colors, `#rrggbb` rounded to RGB555; `tilepal` per tile kind; 1+2 (DMG) / 8+8 (CGB) | 01, 09 | b | 04/09 define a palette as four entries with entry 0 special; each target rounds to its own colors; `tilepal` granularity is a per-target check | prose; a check later |
| B15 | `sprite … dmg "file"`: a target name hard-coded as a keyword | 02 ▸ `sprite`, 09 | b | the override slot takes any target name (**ruling R6**) | grammar: `"dmg"` → a target name |
| B16 | `target()` and the manifest's `target: dmg` know only DMG/GBC | 01, 04 ▸ draft gaps | b | a `Target` enum; the manifest feeds `--target` (seam §) | none |
| B17 | phase 1 "reads the hardware register" | 04 §3 | b | 04: "the tick samples the pad once"; the GB register in 05. NES: a serial read with a DPCM re-read | prose |
| B18 | the trace field `measured.lcd_off` | 04 §7, §11; 06 ▸ Trace | b | rename it `display_off` | one field name |
| B19 | the absent-features table explains itself with the SM83 ("no unwinding on an SM83", "8 KB WRAM") | 01 ▸ absent | b | "on the target CPU", "the target's RAM" | prose |
| B20 | `asm` items: the body is RGBDS SM83 text and `in REG` names SM83 registers (`hl de bc a …`) | 02 ▸ `asm_item`, 06 ▸ asm | b | tag the body with its target (`gb """…"""`); the `model` stays shared (**ruling R2**) | grammar: one tag token |
| C1 | `reg.scx` etc. as `u8` lvalues; W-RAW-REGISTER | 01 ▸ absent, 02, 05 | c | move into `std.hw.gb.reg`, reached by `use`; the warning stays (**ruling R1**) | a `use` line in the corpus where used (none in edition 1's games) |
| C2 | link: one serial byte per exchange (`link`, D-LINK-TWICE, L-LINK-NOT-FIRST) | 03, 04 §10, 08 | c | when it is un-parked, it is `std.hw.gb.link`, a target capability, not a statement (**ruling R7**) | none (backlog) |

## The (a) items, briefly

The core of LoadHigh is target-neutral, as the eighth round's *why* claimed. Waiting scripts, the three callables, scenes, pools, events, the oracle and the number rules all hold up. The NES facts that make A2–A12 true:

- **Frame rate** (A2): NTSC 60.0988 Hz, PAL 50.0070 Hz [V nesdev ▸ Cycle reference chart]. A tick is a frame on both, so the semantics hold. Real-time durations do not: `wait 60` lasts 1.00 s on a Game Boy, 1.00 s on NTSC and 1.20 s on PAL. Region therefore belongs in the target profile (seam §).
- **Buttons** (A3): A, B, Select, Start, Up, Down, Left, Right, read serially from `$4016`, with a second pad on `$4017` [V nesdev ▸ Standard controller]. A second pad (`held2` or `pad(1)`) would be an additive edition-2 feature that closes nothing.
- **Tiles** (A5, A8): 2-bit pixels. Up to 64 sprites. One global 8×16 mode on PPUCTRL bit 5, in which bit 0 of the tile number picks the pattern table. H and V flip on sprites [V nesdev ▸ PPU OAM, PPU registers]. Background tiles do not flip [R], as on the DMG.
- **Video memory is CPU-writable only in vblank or with rendering off** (A7, A11): "The CPU can load graphics data into the PPU only during this rest period"; with rendering disabled, drawing is safe at any time [V nesdev ▸ The frame and NMIs]. So commit groups, tears, `cut` and the `ram`/`edits` storage rule all mean the same. The vblank NMI keeps firing with rendering off [V nesdev ▸ NMI], so a cut needs no timer to pace audio. That detail is the realization in B2, not the meaning.
- **Save RAM** (A10): cartridge RAM at `$6000–$7FFF`, 8 KB, "usually battery-backed save or work RAM" [V nesdev ▸ CPU memory map].
- **Page rule** (A9): S1 ▸ NES 2 KB check found that it carries over.

## The (b) items, in detail

### Display words: `cut`, fades, `hud`, `win`, `double`, `raster` (B2–B7, B9)

Part 4 §7 is the one place the language's meaning and the Game Boy's mechanism are fused. The review asked for the physics, and §7 holds it, which was right: without it the promises were unfounded. The fix is not to delete the physics but to split each paragraph in two. The first half is the promise, written against an abstract display with a background layer, a fixed layer, objects, a commit budget and a blank state. The second half is the Game Boy realization, moved to 05 ▸ the matching service, with a link.

- **B2 `cut`.** The promise is "the display is blanked, the body writes unbudgeted, the screen shows **blank frames = `display_off` + 1**". On the Game Boy blank is white, and the timer paces audio. On the NES, forced blank draws **the backdrop color** at `$3F00`, or the color the VRAM address points at if it points into palette RAM [V nesdev ▸ PPU palettes]. So a NES cut is the game's backdrop color, often black, and the NMI keeps pacing audio. Changing rendering mid-screen corrupts OAM and should be done only in vblank [V nesdev ▸ PPU registers], which matches the Game Boy's "LCD off only in VBlank". The +1 frame is Game Boy-specific (LCDC: "the screen will stay blank during the first frame"). A NES realization would state its own count.
- **B3 fades.** "Four steps to the blank color." On the NES a fade rewrites palette entries, which hold 6-bit indexes into a 64-color master palette [V nesdev ▸ PPU palettes]. Steps there are rows of brightness, not shades.
- **B4 `hud`.** The NES has no window layer. A fixed status bar is a mid-frame scroll split, timed by the sprite-0 hit flag (PPUSTATUS bit 6, set when sprite 0's opaque pixel meets an opaque background pixel; "only the first sprite 0 hit in a frame can be detected" [V nesdev ▸ PPU OAM]) or by a mapper's scanline IRQ (MMC3's counter, clocked by PPU A12 [V nesdev ▸ MMC3]). The *word* `hud top 1` means the same: N rows that do not scroll. Two consequences for a later NES target, neither a problem for edition 1. First, sprite-0 gives one split a frame, so a HUD plus a second segment (04 §7) or plus raster bands needs a scanline-IRQ mapper. Second, "objects off above the split" means toggling PPUMASK mid-frame, which NESdev warns against [V nesdev ▸ PPU registers], so a NES HUD would hide sprites another way (priority, or by placement) [I].
- **B5 `win`.** Today `win` is a GB noun. Defined as "the fixed layer", it works on any machine. A rename (`fixed`) costs one token now and a fix-it later. I recommend keeping `win` and defining it, because it reads well and "window" is also a generic UI word. This is ruling R4.
- **B6 `double`.** The NES has 2 KB of nametable RAM, "enough for two physical nametables", and four logical ones mapped onto them by the cartridge's mirroring [V nesdev ▸ PPU nametables]. PPUCTRL bits 0–1 pick the base nametable [V nesdev ▸ PPU registers], so a flip is one register write, as on the Game Boy. **The difference the brief's framing misses:** a NES nametable is 32×30 tiles [V nesdev ▸ PPU nametables], exactly one screen. A Game Boy map (32×32) is larger than its 20×18 screen, so a `double` map can still scroll within each map. On the NES the two nametables are also what scrolling uses, so a `double` map cannot scroll on a two-nametable cart [I]. A NES target would need a target-specific check (D-DOUBLE-SCROLLS, say) or a four-screen board. The language word keeps its meaning (lag, not tear). Only the constraint differs, which is why D-DOUBLE-WINDOW-ROWS's 32-row arithmetic belongs to the target and not to 03's type rules.
- **B7 `raster`.** Two separate findings. **(i) The grammar's `raster IDENT` means two things:** 01 writes `raster scx { … }`, where the IDENT is the register the bands drive, and S4 wrote `raster road { … }` and `raster water { … }`, where it is the schedule's name selected by `use_raster(road)` (S4 G51), and also `raster scy`. Nothing in 04 says which is meant. This needs fixing whatever happens to the NES. **(ii) The target is a GB register name.** I recommend `raster road scroll.x { … }`, with `scroll.x`/`scroll.y` as neutral targets, mapped to SCX/SCY on the Game Boy and to a mid-frame `$2005`/`$2006` write on the NES [R for the register pair; the scroll registers are on nesdev ▸ PPU registers]. Per-line bands (`road[line]`) rely on the Game Boy's HBlank interrupt. The stock NES has none, so per-line bands there need a scanline-IRQ mapper or cycle-timed code. That would be a target capability check (D-BAND-PER-LINE-UNSUPPORTED), not a language change. This is ruling R3.
- **B9 publication.** 04 keeps "one publication per tick; a lag frame keeps the previous frame whole". `hFrameReady` and the shadow list move to 05 ▸ Background. The NES equivalent is the standard NMI-handler pattern: copy a ready flag's frame to OAM by DMA (513 CPU cycles, +1 on odd cycles [V nesdev ▸ PPU OAM]), then the nametable queue, then the PPUMASK and scroll shadows [V nesdev ▸ PPU registers: "copying a variable to PPUMASK in the NMI handler"].

### Budgets and limits (B8, B10–B12)

The checker already treats B and E as measured constants. The remaining leak is that 04 §7 gives their derivation from VBlank cycles inline, and that the limits in 03's "What the types enforce about the machine" table are Game Boy literals. Recommendation: **turn that table into the target profile** (seam §) and keep it in 03 as "the `dmg` profile", with a sentence saying every check reads its limits from the profile. The NES figures, for scale:

| limit | `dmg` (the design's) | NES | source |
|---|---|---|---|
| per-frame video writes, B | 170 bytes (S3, measured), E = 5 | NTSC: "count on being able to copy 160 bytes", plus the 256-byte OAM list; vblank ≈ 2,273 CPU cycles. PAL: vblank ≈ 7,459 cycles, so B is about three times larger | [V nesdev ▸ The frame and NMIs; Cycle reference chart] |
| objects, per line | 40, 10 | 64, 8 (secondary OAM holds 8) | [V nesdev ▸ PPU OAM] |
| RAM | 8 KB WRAM + 127 HRAM | 2 KB internal (`$0000–$07FF`, stack at `$0100–$01FF`), plus 8 KB on many carts at `$6000` | [V nesdev ▸ CPU memory map] |
| screen | 20×18 tiles | 32×30 tiles, 256 wide, 240 tall (scroll ranges 0–255, 0–239); TVs crop some rows [R] | [V nesdev ▸ PPU nametables, PPU registers] |
| background tiles addressable | 256 | 256 per pattern table, two tables | [R] |

The B figures differ by region, not just by machine, so the profile is keyed by **target and region**. That is a refinement of the brief's "per-target constants".

**RAM, against S1's paper figure.** S1 ▸ NES 2 KB check put Pong at ≈ 1,000 and the platformer level at ≈ 1,370 of 2,048 bytes, with two conditions: the write queue must shrink to ≤ 256 bytes, and a full-screen `ram` map shadow (960 bytes on the NES) would not fit. Both are runtime sizing, not language. One correction to the framing: 2 KB is the floor, not the ceiling. A cart with 8 KB of RAM at `$6000` [V nesdev ▸ CPU memory map; MMC3: "an optional 8 KiB PRG RAM bank" [V nesdev ▸ MMC3]] holds the `ram` shadows and the scene union's large arms. That RAM is slower to reach than zero page but ordinary to index [I]. **No language change is needed for RAM.** D-WRAM-OVERFLOW's message should name the target's regions.

### Banking (B13)

MBC5 switches 16 KB banks. MMC3 switches 8 KB PRG banks, with two fixed windows, and graphics (CHR) in 1 and 2 KB banks [V nesdev ▸ MMC3]. Bank assignment is already automatic (06 ▸ Banking), so most of this is backend. The one leak is `map … bank 3` (02 ▸ `map_opt`, used by the S4 scroller), a numbered bank whose size and count differ per target. I recommend that the pin become a **named group**, `bank level_data`, meaning "keep these together in one switchable bank". Each target maps the group to its own banks, and the existing `bank auto` stays the default. This is ruling R5.

Graphics are a second banking question with no Game Boy counterpart. NES tiles live either in CHR-ROM, fixed and bank-switched, or in CHR-RAM, uploaded by the CPU through PPUDATA [V nesdev ▸ CHR ROM vs. CHR RAM]. A **CHR-RAM board keeps the Game Boy's model**, where tile data is uploaded per scene. That is the cheapest NES realization, and it is a backend and asset choice, not a language one. Uploads are slow (about 10 tiles a vblank [V nesdev ▸ CHR ROM vs. CHR RAM]), so tile loads stay inside cuts, as they already do.

### Palettes (B14)

Both machines have four-entry palettes with entry 0 special. The NES has 4 background and 4 sprite palettes of 4 entries each, as 6-bit indexes into a 64-color master palette. `$3F00` is the shared backdrop, and entry 0 is shared between background and sprite palettes [V nesdev ▸ PPU palettes]. So the `palette` word holds on both. Two things are target facts:

1. **Color rounding.** 09 rounds `#rrggbb` to RGB555 "the same way gbcli does". The definition should say "rounded to the target's color space", and RGB555 is the `gbc` profile's.
2. **`tilepal` granularity.** The NES picks a background palette per 16×16-pixel area (2×2 tiles), through a 64-byte attribute table per nametable [V nesdev ▸ PPU attribute tables]. GBC picks per 8×8 tile. A `tilepal` that gives neighboring 8×8 kinds different palettes is legal on GBC and impossible on the NES unless the map is `cell 16`. That is a future target check (D-TILEPAL-GRANULARITY), not an edition-1 change. Edition 1 builds DMG and ignores palettes anyway.

### Smaller word leaks (B1, B15–B20)

- **B15 `sprite … dmg "file"`.** The grammar hard-codes `"dmg"` as the override keyword. Let the slot take a target name (`dmg`, later `nes`), checked against the `Target` enum. This is ruling R6.
- **B16 `target()`.** It becomes the `Target` enum's value. The manifest's `target: dmg` is already the right shape and is what `--target` defaults to.
- **B18 `lcd_off`.** Rename it `display_off` in the trace and in 04 §11, while nothing reads it.
- **B20 `asm`.** An `asm` item is legitimately target-specific, and that is its job. What has to change is that the item cannot say *which* target. Recommendation: a target tag before the raw body, `asm proc present_road(tbl: u16 in hl) … { model { … } gb """ … """ }`. The `in REG` binding is an SM83 fact, so it belongs to the tagged body in a later edition. In edition 1 it can stay where it is, provided 02 notes that `REG` is the `gb` target's register set. A later target adds a second tagged body beside the first. The `model` is shared, which is exactly what lets the oracle check both. A program built for a target with no body for some `asm` item gets D-ASM-NO-BODY-FOR-TARGET. Cost now: one token in `asm_item`, and the corpus has no `asm` items (S4: 0). This is ruling R2.
- **S4 test observables, not yet in the design.** S4 G49 proposes `scx_on_line(120)` and `stat.mode3_writes` as test observables. If adopted, they are `std.hw.gb` test helpers (class c), not test statements.

## The (c) items

- **C1 `reg.*`.** Raw register lvalues are the one place the language names Game Boy hardware outright. 01 ▸ absent already calls them "the declared exceptions". Moving them to `std.hw.gb.reg` makes the exception visible at the top of the file (`use std.hw.gb { reg }`). It also makes a NES build fail cleanly, with D-TARGET-ONLY: "`reg` is in std.hw.gb; this build targets nes". W-RAW-REGISTER keeps its meaning. The design's one use, `writes [reg.scx]` in 06's `asm` example, is fine under a `use`, and no edition-1 game uses `reg`. This is ruling R1.
- **C2 link.** Already backlog. The NES has no link port. When link is un-parked, it should arrive as a `std.hw.gb` capability, not as a statement in the language. Then D-LINK-TWICE and L-LINK-NOT-FIRST are that library's checks. This is ruling R7.

## The target seam (parts 6, 7, 9)

The brief named three seams: the backend, the asset pipeline and the oracle's harness. Reading 05–07 shows three more that a second target would hit first. One is **the target profile**, the constants every check and budget reads. Another is **the `std.hw` Rust model** (05: "the only part written twice"), which is per target. The third is **the interpreter's display model**: 07 hard-codes a 160×144 framebuffer, and the interpreter counts objects per line for flicker.

| seam | crate today | what is per-target | edition-1 cost |
|---|---|---|---|
| T1 target profile | none (literals in 03, 04, 08, 09) | screen, RAM regions, OAM count and per line, bank size, B, E, palettes, frame rate, region | one table, which the checker needs anyway |
| T2 backend | `ldh-gb`, plus the pattern table and bank first-fit inside `ldh-lower` | assembler dialect (RGBDS vs ca65), CPU pattern table, banking, interrupt plan, ROM header, `std.hw` asm | move the pattern table and bank fitting to the backend side of the line |
| T3 `std.hw` model | inside `ldh-interp` | the hardware layer's Rust model | keep it in one module |
| T4 display model | `ldh-interp` framebuffer | screen size, layers (window vs none), per-line limits | read from the profile |
| T5 assets | `ldh-assets` → gbcli `rgbgfx` | tile encoding (GB interleaves each row's bit planes, NES stores two 8-byte planes per tile [R]), dedup and flip rules, palette checks, audio formats | gbcli calls in one module |
| T6 harness | `ldh-oracle` → `gbcli serve` | build, run to tick N, read state, shoot, power cycle | split comparison (neutral) from driving (gbcli) |

Two cross-cutting choices make the seams cheap:

- **The compiler emits its own layout map.** S1 already wrote `spikes/s1/layout.json`, mapping field paths to addresses and types. If the oracle reads state through that map instead of parsing RGBDS's `.sym`, it never learns an assembler's symbol format. A NES backend would emit the same map, and ld65's debug output would never reach the oracle [R: ld65's `--dbgfile`].
- **The key language stays gbcli's for now.** 07 parses `--keys` with gbcli's `parse_keys` into its `KeyEvent`, so the key grammar cannot fork. A NES harness would still depend on gbcli's `protocol` crate for that one type, or the type would move to a crate both depend on. That is acceptable, and it is a decision for the day a second harness exists, not now.

On the NES side, Mesen is the obvious harness. Its documentation lists a Lua API with "Emulation", "Input" and "Memory Access" sections [V mesen.ca ▸ docs index]. Whether it runs headless with a test runner and a frame budget is **unverified** [R: Mesen 2 has a `--testrunner` mode]. Checking that is the first task of any NES harness work.

**No traits now.** House rule: just enough abstraction. Edition 1 builds the `Target` enum, the one `dmg` profile, `--target`, and the module boundaries above. A `Backend`, `Harness` or `AssetConverter` trait is written when a second target exists, because a trait with one implementation guesses at the second one's shape.

### Proposed insertions (verbatim; for the integrator)

**06-compilation.md**, a new section between `## Stages` and `## LIR: the compiler's intermediate representation`:

> ## The target seam
>
> Edition 1 has one target, `dmg`; an NES target is kept possible (rulings ▸ Eighth round; [portability audit](../2026-11-07-portability-audit.md)). Everything above LIR is target-neutral: parsing, checking, the typed AST, the interpreter's scheduler and memory model, `ldh-tables`, the trace types, and LIR itself, which already carries `target`. A target supplies four things:
>
> | seam | edition 1 (`dmg`) | a second target adds |
> |---|---|---|
> | **profile** (`ldh-target`) | the Game Boy's constants: screen 20×18 tiles, OAM 40 and 10 per line, WRAM 8 KB and HRAM, 16 KB ROM banks, palette counts, B = 170 and E = 5, 59.73 Hz | its own profile, keyed by target and region (NES NTSC and PAL differ in frame rate and in B) |
> | **backend** (`ldh-gb`) | LIR → RGBDS asm, the SM83 pattern table, MBC5 bank fitting, the interrupt plan below, the `std.hw` asm, the ROM header | a sibling crate, e.g. LIR → ca65 asm with a 6502 pattern table, a mapper's banking, an NMI/IRQ plan |
> | **hardware model** | the Rust model of the Game Boy's `std.hw` ([05-runtime-kernels.md](05-runtime-kernels.md)) | its own model |
> | **display model** | the interpreter's 160×144 framebuffer with background, window and objects | its own layers and limits, read from its profile |
>
> Three rules keep the line in place. **`ldh-lower` reads machine facts only from the profile** (page size, RAM regions, bank size, split and band limits), never from a literal. **It emits a target-neutral display plan** (a split at line L, per-line bands, map flips, cuts) that the backend realizes: LYC and HBlank interrupts here, sprite-0 or a mapper IRQ on another machine. **It emits a layout map** (`layout.json`: field path → address and type, as S1's `spikes/s1/layout.json`) beside the `.sym`, and the oracle reads state through the map, so nothing above the backend parses an assembler's symbol format. The per-op pattern table and bank fitting are therefore the backend's, not `ldh-lower`'s. No trait is written for these seams until a second target exists; edition 1 builds the `Target` enum, the `dmg` profile and the module boundaries.

**07-toolchain-cli.md**, three insertions:

1. Under `## Rust workspace`, a row in the crate block after `ldh-tables`:

> ```
>     ldh-target     the Target enum and each target's profile (screen, RAM regions, OAM limits, banks, B and E, palettes, frame rate); the one source for check, budget and the interpreter   core
> ```

and a bullet after **Portability (the `core` column)**:

> - **The target seam** ([06-compilation.md](06-compilation.md) ▸ The target seam). `ldh-gb` is the only crate that knows the SM83 or RGBDS; `ldh-assets` keeps its gbcli conversion calls in one module; `ldh-oracle` keeps comparison (target-neutral, over the trace types in `ldh-ir`) apart from driving gbcli (its harness). A second target adds a backend crate, a converter module and a harness module beside these, and a profile in `ldh-target`; no other crate changes. The interpreter's framebuffer size comes from the profile, not from 160×144.

2. Under `## Verbs`, a paragraph after the exit-codes paragraph:

> **`--target T`** is accepted from edition 1 by every verb whose result depends on the machine: `check`, `lint`, `budget`, `ir`, `run`, `test`, `build`, `trace`, `oracle`, `measure`, `assets show` and `fix`, since diagnostics depend on the target's limits. `fmt` does not take it. It defaults to the manifest's `target:`; a `--target` the manifest does not declare, or a value that is not a target this `ldh` builds, is usage error 2 listing the valid ones. Edition 1 builds exactly one, `dmg`, so `--target nes` is exit 2, never a stub (the deferred-features rule above). `ldh new` writes `target: dmg` into the manifest. `--json` results carry `target` beside `rev`.

3. Under `## How ldh talks to gbcli`, a closing paragraph:

> gbcli is the `dmg` target's **harness**: the oracle's other side and `test --on rom`'s runner. What the oracle needs from any harness is small and fixed: build a ROM, run it with a key script to tick N, read state through the layout map, take a screenshot, power-cycle, checkpoint and restore. A second target's harness (for the NES, an emulator with scripted input and memory reads, such as Mesen) supplies the same operations. Exit 5 reads "the target's harness is missing" and names it. The key grammar stays gbcli's `parse_keys` until a second harness exists; then `KeyEvent` moves to a crate both depend on, so the key language still cannot fork.

**09-assets.md**, under `## The pipeline and the gbcli boundary`, after the paragraph **Shared types across the seam**:

> **The target seam for assets** ([06-compilation.md](06-compilation.md) ▸ The target seam). What `ldh-assets` owns is target-neutral: names, frame lists, animations, metasprite layout from the declared size, `tileprops`, palettes as four entries with entry 0 special, and art as shade indexes 0–3, which is 2 bits per pixel on the Game Boy and on the NES alike. What the converter owns is the target's: the tile encoding, the dedup and flip rules, the palette rounding (RGB555 here) and granularity checks (per 8×8 tile on GBC; per 16×16 area on the NES), and the audio formats (hUGETracker and `.sfx` register steps for the Game Boy's four channels). gbcli is the `dmg` target's converter; a second target names its own, and its checks reach `ldh` through that converter's types as gbcli's do. Every limit in the budget table below comes from the target profile; the figures shown are the `dmg` profile's.

## What edition 1 pays

If every recommendation is taken, edition 1 pays:

- **prose moves in 04 §7 and 05**, which is the largest item: each §7 paragraph splits into promise and realization;
- **one constant table**, the profile, that the checker needed anyway;
- **four small grammar changes**: an optional band target (R3), a named bank group (R5), a target-name override slot on `sprite` (R6) and a tag on `asm` bodies (R2), plus `reg` behind a `use` (R1). Each needs a grammar-check rerun (`uv run --no-cache scripts/ldh_grammar_check.py`). The S4 corpus would need edits for R3 (three `raster` items) and R5 (`bank 2`/`bank 3`);
- **one renamed trace field** (`display_off`);
- **`--target`** on the verbs, with one accepted value.

There is no change to edition 1's scope, its three games or its spikes. None of this is NES code.

## For Ben

The word changes, each as a yes/no question. A "yes" on all of them is the recommendation, except R4, where the recommendation is "keep `win`".

- **R0 (batch).** Should the design describe screen size, sprite limits, memory, write budget, the blank color and the HUD as "the target's", with the Game Boy's figures and mechanisms moved into the hardware parts (05, 06)? (Covers B1–B3, B6, B8–B12, B14, B17, B19. It changes no word.)
- **R1.** Should the raw hardware registers (`reg.scx` and the rest) move out of the language into a Game Boy-only library, so a program that pokes Game Boy hardware says so with a `use` line?
- **R2.** Should each `asm` item label its assembly text with the machine it is written for (`gb """…"""`), so another machine's version can sit beside it later?
- **R3.** Should a raster band say what it moves in machine-neutral words (`scroll.x`) separately from the band's own name (`raster road scroll.x { … }`)? This also settles a separate ambiguity: today's grammar uses the one name both ways.
- **R4.** Should the fixed text layer keep the name `win`, defined as "the rows that don't scroll", rather than being renamed (to `fixed`, say)?
- **R5.** Should `map … bank 3`, a numbered ROM bank whose size differs per machine, become a named group (`bank level_data`) that each machine places in its own banks?
- **R6.** Should the special-art override on `sprite`, now spelled only `dmg "file"`, accept any machine's name?
- **R7.** When the link cable comes back from the backlog, should it be a Game Boy-only library rather than a statement in the language?

Criterion `ZQt` on `eyPDLd` ("Ben has ruled on the recommended reclassifications") stays open until he answers.
