; S3(b) run 4: `cut fade 16 { goto X }` every 64 ticks (04 §7's table, N = 16).
; c = t & 63, cycle = t >> 6; the statement is reached at c = 8 (tick T).
;   c = 9..24    fade-out: k = 1 + (c - 9) / 4; armed at c = 24, which also
;                queues a text run (row 4, columns 2..17, tile 10)
;   body         goto X: the new scene's first tick (c = 25, k = 4) runs with
;                the LCD off, probes (4, 2), redraws rows 0..17, columns 0..19
;                with 6 + (cycle & 1)
;   c = 26..41   fade-in: k = 3 - (c - 26) / 4
; With B4_HUD (rom/b4h_fade_hud) both scenes have b3h's one-row top HUD: the
; window at WY = 0, WX = 7 on map $9800, whose row 0 is the HUD (tile 11); the
; background at rows 1..18 shown with SCY = 8, so every row above moves down
; one; objects off above the split at LYC = 7. The cut body builds scene X's
; schedule afresh and its first tick redraws the HUD row, as a new scene's
; would.
IF DEF(B4_HUD)
DEF STAT_SCHED EQU 1
DEF TEST_TICK_POST EQU 1
DEF ROW0 EQU 1
ELSE
DEF ROW0 EQU 0
ENDC
INCLUDE "b_common.inc"

SECTION "test", ROM0
IF DEF(B4_HUD)
TestInit:
	call DrawHudRow
	; fall through
BuildSched:
	ld hl, wSched
	ld a, 7
	ld [hl+], a
	ld a, 167
	ld [hl+], a
	ld a, LOW(SplitHud)
	ld [hl+], a
	ld a, HIGH(SplitHud)
	ld [hl+], a
	ld a, SCHED_END
	ld [hl], a
	ret

DrawHudRow:
	ld hl, $9800
	ld a, 11
	ld c, 32
	jp FillDirect

TestTickPost:
	ld a, (LCDC_BASE & ~LCDC_OBJ_ON) | LCDC_WIN_ON | LCDC_WIN_9800
	ld [wShLCDC], a
	ld a, 7
	ld [wShWX], a
	ld [wShLYC], a
	ld a, 8
	ld [wShSCY], a
	xor a
	ld [wShWY], a
	ret
ELSE
TestInit:
	ret
ENDC

TestTick:
	ld a, [wTicks]
	and 63
	ld b, a
	; fade level
	xor a
	ld [wFadeK], a
	ld a, b
	sub 9
	jr c, .noFade
	cp 16
	jr nc, .notOut
	srl a
	srl a
	inc a
	ld [wFadeK], a
	jr .noFade
.notOut
	cp 16                   ; c = 25
	jr nz, .notFirst
	ld a, 4
	ld [wFadeK], a
	jr .noFade
.notFirst
	sub 17                  ; c - 26
	jr c, .noFade
	cp 16
	jr nc, .noFade
	srl a
	srl a
	cpl
	add 4                   ; 3 - (c - 26) / 4
	ld [wFadeK], a
.noFade
	ld a, b
	cp 24
	jr z, .armed
	cp 25
	ret nz
	; the new scene's first tick, LCD off: probe, then draw its map
	ld b, 4 + ROW0
	ld c, 2
	call Probe
IF DEF(B4_HUD)
	call DrawHudRow
ENDC
	ld a, [wTicks]
	swap a
	srl a
	srl a
	and 1
	add 6
	ld c, 0
IF DEF(B4_HUD)
	; DirectRedraw from row 1: rows 1..18, columns 0..19
	ld [wK], a
	ld b, 1
.row
	push bc
	call CellAddr
	ld h, d
	ld l, e
	ld a, [wK]
	ld c, 20
	call FillDirect
	pop bc
	inc b
	ld a, b
	cp 19
	jr nz, .row
	ret
ELSE
	jp DirectRedraw
ENDC
.armed
	xor a
	call QAppendGroup
	ld a, 10
	call SetBuf
	ld b, 4 + ROW0
	ld c, 2
	call CellAddr
	ld hl, wBuf
	ld c, 16
	call QAppendCopy
	ld a, 1
	ld [wCutArm], a
	ret

TestCutBody:
	ld a, 1
	ld [wGotoFirstTick], a
IF DEF(B4_HUD)
	call BuildSched         ; scene X's schedule
	jp StatInit
ELSE
	ret
ENDC
