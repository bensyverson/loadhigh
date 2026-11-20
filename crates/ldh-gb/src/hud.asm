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
; table stays in ROM0 and four bytes point into it.

DEF rSTAT EQU $FF41
DEF rWY EQU $FF4A
DEF rWX EQU $FF4B
DEF rLYC EQU $FF45
DEF LCDC_WINDOW EQU $60 ; window on, its map at $9C00
DEF LCDC_OBJ EQU $02
DEF WX_SHOWN EQU 7
DEF WX_HIDDEN EQU 167

SECTION "hud.asm:@LINE@:hud words", HRAM
hHudTable:: ds 2        ; the showing scene's table (hud.rs ▸ scene_start)
hHudNext:: ds 2         ; the next split's entry this frame

SECTION "hud.asm:@LINE@:hud", ROM0

; A frame's window registers, with the display on or turning on. A dies.
HudFrame:
	push hl
	ldh a, [hHudTable]
	ld l, a
	ldh a, [hHudTable + 1]
	ld h, a
	ld a, [hl+]
	ldh [rWY], a
	ld a, WX_SHOWN
	ldh [rWX], a
	ld a, [hl+]
	ldh [rLCDC], a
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
