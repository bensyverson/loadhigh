; The fixed layer's window segments (04 §7; 06 ▸ Interrupts ▸ Window and
; sprites at a split; patterns.md Errata 21, 112, 229): the window shows
; the fixed layer's map ($9C00) over the rows each scene declares, a top
; HUD's and its overlay's, a bottom HUD's, the `messages` box's. Each
; scene has a table (hud.rs): WY, the frame's LCDC, the first split's
; line, then per split its WX, the LCDC bits it turns on and the next
; split's line ($FF for none). A split at line 8A - 1 brings WX back to
; 7, so the window shows again from line 8A; one at line 8B - 1 hides it
; with WX = 167 (LCDC's window bit untouched); the window's line counter
; runs only while it shows, so each segment's rows follow the previous
; one's in the window map. Objects are off above a top HUD's split, which
; turns them on as `rLCDC | OBJ` read before the wait. Each VBlank
; restores WY, WX = 7, LCDC and the first split's LYC from the showing
; scene's table. A scene with no fixed layer keeps the window off and LYC
; past the last line. HRAM is scarce (the scroller's is full), so the
; table stays in ROM0 and one byte names it.
;
; The showing scene's table is named by its index, one byte (wHudScene),
; so a VBlank never reads a pointer half written (review rv175 F1);
; HudTables holds each scene's table's address. Which scene's window
; shows moves with the frame taken, as the bands' schedule does: a scene
; start stages its index, WY, LCDC and its table's first split in
; wHudNext (words the lowering places), and the take shows them (HudShow,
; HudTake, HudTakeArm; with bands the VBlank inlines HudShow and main code
; runs HudTake, in raster.asm's RasterSettle), so a lag frame after a
; seamless start shows the old scene's window over the old scene's frame
; (review rv187 F1's shape, leaf Z0fLkr).
;
; A VBlank writes the window's registers for line 0 before the drain,
; from the staged bytes rather than the table, and arms the first split
; after it, so the drain's budget B is measured from nearly the same
; start with a window or without (06 ▸ VBlank handler). A lag frame,
; rare, reads the shown scene's table (HudFrame, HudArm). In a program with raster bands the bands' schedule
; carries the splits (raster.rs ▸ merged): HudSplit, HudArm and hHudNext
; are left out, and only HudFrame's registers are the window's.

DEF rSTAT EQU $FF41
DEF rWY EQU $FF4A
DEF rWX EQU $FF4B
DEF rLYC EQU $FF45
DEF LCDC_WINDOW EQU $60 ; window on, its map at $9C00
DEF LCDC_OBJ EQU $02
DEF WX_SHOWN EQU 7
DEF WX_HIDDEN EQU 167

; The shown scene's index (wHudScene, HudTake) and whether its start's
; window rows are still to blank (wHudBlank) are words the lowering
; places, since HRAM is full in the scroller with a band.
IF !DEF(RASTER)
SECTION "hud.asm:@LINE@:hud words", HRAM
hHudNext:: ds 2         ; the next split's entry this frame
ENDC

SECTION "hud.asm:@LINE@:hud", ROM0

; A scene start behind its display-off gap, in the gap: the window map's
; rows the new scene's fixed layer shows blanked (question 917 (a)), the
; count the byte before its table, the 20 cells of each that the window
; shows set to the blank tile, as the interpreter's scene start blanks
; them (ldh-interp screen.rs ▸ cut_draw). A, B and HL die.
HudBlank:
	ld a, [wHudBlank]
	and a
	ret z
	xor a
	ld [wHudBlank], a
	call HudTable
	dec hl
	ld a, [hl]              ; the rows
	and a
	ret z
	ld b, a
	push de
	ld hl, $9C00
	ld de, 32 - 20
	xor a
.row
	REPT 20                 ; the cells the window shows, unrolled: the
	ld [hl+], a             ; display-off gap is near a frame already
	ENDR                    ; (measure_display_off.rs)
	add hl, de
	dec b
	jr nz, .row
	pop de
	ret

; HL = the showing scene's table. A dies.
HudTable:
	ld a, [wHudScene]
	add a
	add LOW(HudTables)
	ld l, a
	adc HIGH(HudTables)
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ret

; A frame taken (runtime.asm's VBlank step 2, after the drain;
; queue.asm ▸ FlushPublished), or, under RASTER, main code's
; RasterSettle, first in the next tick: the scene whose window it shows,
; for the lag frames that show it again (HudFrame, HudArm). A dies.
HudTake:
	ld a, [wHudNext]
	ld [wHudScene], a
	ret

; A frame taken by VBlank step 2, before the drain: its line 0 window
; registers, the few cycles the drain's budget allows ahead of it (06 ▸
; VBlank handler). A dies.
HudShow:
	ld a, [wHudNext + 1]
	ldh [rWY], a
	ld a, WX_SHOWN
	ldh [rWX], a
	ld a, [wHudNext + 2]
	ldh [rLCDC], a
	ret

; A lag frame's, or the display turning on: the shown scene's WY and WX
; written, and A = its LCDC, which the caller writes (LcdOn after arming,
; since it turns the display on).
HudFrame:
	push hl
	call HudTable
	ld a, [hl+]
	ldh [rWY], a
	ld a, WX_SHOWN
	ldh [rWX], a
	ld a, [hl]
	pop hl
	ret

IF !DEF(RASTER)
; After the drain of a frame taken: HudTake, and the first split from the
; table entry the scene start staged (its first split's line, then each
; split's). A dies.
HudTakeArm:
	push hl
	ld hl, wHudNext
	ld a, [hl+]
	ld [wHudScene], a
	inc hl
	inc hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	jr HudArm.entry

; After a lag frame's drain, or before the display turns on: the shown
; scene's first split. A dies.
HudArm:
	push hl
	call HudTable
	inc hl
	inc hl
.entry
	ld a, [hl+]
	ldh [rLYC], a
	ld a, l
	ldh [hHudNext], a
	ld a, h
	ldh [hHudNext + 1], a
	pop hl
	ret

; STAT on LYC: a split, in the line's HBlank. The entry is read and the
; next split's line set before the wait for mode 0, which the line's
; drawing pays for anyway (LYC now past LY raises nothing). Registers
; kept.
HudSplit:
	push af
	push hl
	push bc
	ldh a, [hHudNext]
	ld l, a
	ldh a, [hHudNext + 1]
	ld h, a
	ld a, [hl+]
	ld b, a                 ; WX
	ldh a, [rLCDC]
	or [hl]                 ; the bits it turns on
	inc hl
	ld c, a
	ld a, [hl+]
	ldh [rLYC], a           ; the next split's line, $FF for none
	ld a, l
	ldh [hHudNext], a
	ld a, h
	ldh [hHudNext + 1], a
.mode0
	ldh a, [rSTAT]
	and 3
	jr nz, .mode0
	ld a, b
	ldh [rWX], a
	ld a, c
	ldh [rLCDC], a
	pop bc
	pop hl
	pop af
	reti
ENDC
