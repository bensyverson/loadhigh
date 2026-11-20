; A scene's `hud top N` (06 ▸ Interrupts ▸ Window and sprites at a split;
; patterns.md Errata 21): the window shows the fixed layer's map ($9C00)
; over the top N rows, objects off above the split; at line 8N - 1 the
; STAT handler, in that line's HBlank, hides the window (WX = 167, LCDC's
; window bit untouched) and turns objects on, as `rLCDC | OBJ` read before
; the wait. Each VBlank restores WX = 7, LCDC and the split's LYC. A scene
; with no HUD keeps the window off and LYC past the last line.

DEF rSTAT EQU $FF41
DEF rWY EQU $FF4A
DEF rWX EQU $FF4B
DEF rLYC EQU $FF45
DEF LCDC_WINDOW EQU $60 ; window on, its map at $9C00
DEF LCDC_OBJ EQU $02

SECTION "hud.asm:@LINE@:hud words", HRAM
hHudLyc:: db            ; 8N - 1 for the showing scene's `hud top N`; 0 for none
IF DEF(HUD_BOX)
hHudBox:: db            ; 8Y for a `messages` box from row Y to the last; 0 for none
ENDC

SECTION "hud.asm:@LINE@:hud", ROM0

; A frame's HUD registers, with the display on or turning on. A dies.
HudFrame:
IF DEF(HUD_BOX)
	ldh a, [hHudBox]
	and a
	jr nz, .box
ENDC
	ldh a, [hHudLyc]
	and a
	jr z, .none
	ldh [rLYC], a
	ld a, 7
	ldh [rWX], a
	xor a
	ldh [rWY], a
	ld a, (LCDC_SHOWN | LCDC_WINDOW) & ~LCDC_OBJ
	ldh [rLCDC], a
	ret
.none
	ld a, $FF
	ldh [rLYC], a
	ld a, LCDC_SHOWN
	ldh [rLCDC], a
	ret
IF DEF(HUD_BOX)
; A box: the window from line 8Y to the last, objects on over it (the
; interpreter's frame turns them off only above a top HUD), no split
; (patterns.md Errata 112).
.box
	ldh [rWY], a
	ld a, 7
	ldh [rWX], a
	ld a, $FF
	ldh [rLYC], a
	ld a, LCDC_SHOWN | LCDC_WINDOW
	ldh [rLCDC], a
	ret
ENDC

; STAT on LYC: the split, in the line's HBlank. Registers kept.
HudSplit:
	push af
	ldh a, [rLCDC]
	or LCDC_SHOWN & LCDC_OBJ
	push bc
	ld b, a
.mode0
	ldh a, [rSTAT]
	and 3
	jr nz, .mode0
	ld a, 167
	ldh [rWX], a
	ld a, b
	ldh [rLCDC], a
	pop bc
	pop af
	reti
