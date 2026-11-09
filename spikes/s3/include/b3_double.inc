; S3(b) run 3: two 360-byte redraws in a row into a `double` map, each over
; three groups ending in a flip, then the catch-up twins (04 §7, check C8).
; c = t & 31, cycle = t >> 5. Every tick opens a group.
;   c = 8, 9, 10:  redraw A, rows 6g..6g+5 (g = c - 8), columns 0..19,
;                  tile 6 + (cycle & 1); at c = 10 a flip, then 18 twins
;   c = 11, 12, 13: redraw B, columns 12..31, tile 8 + (cycle & 1); flip, twins
; With B3_HUD defined (rom/b3h_double_hud, leaf PrGFJK) the scene has a
; one-row top HUD (second check K3, K4): the window at WY = 0, WX = 7 on map
; $9800, whose row 0 is the HUD (tile 11) in that map only; the background
; is laid at rows 1..18 of both maps and shown with SCY = 8, so every redraw
; row above moves down one; objects are off above the split at LYC = 7, whose
; LCDC write must keep the flipped map bit. HUD_TEXT (with B3_HUD) adds a
; 4-byte HUD write every tick, which must show on its own tick (lanes, 04 §7).
IF DEF(B3_HUD)
DEF STAT_SCHED EQU 1
DEF TEST_TICK_POST EQU 1
ENDC
INCLUDE "b_common.inc"

SECTION "test wram", WRAM0
wCol:: db

SECTION "test", ROM0
IF DEF(B3_HUD)
TestInit:
	ld hl, $9800
	ld a, 11
	ld c, 32
	call FillDirect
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

TestCutBody:
	ret
ELSE
TestInit:
TestCutBody:
	ret
ENDC

TestTick:
	xor a
	call QAppendGroup
IF DEF(HUD_TEXT)
	; a HUD counter: window row 0, columns 0..3, tile 9 + (t & 1), every tick
	; (a visible-lane entry; rom/b6_lanes)
	ld a, [wTicks]
	and 1
	add 9
	call SetBuf
	ld de, $9800
	ld hl, wBuf
	ld c, 4
	call QAppendCopy
ENDC
	ld a, [wTicks]
	and 31
	sub 8
	ret c
	cp 6
	ret nc
	ld d, a                 ; 0..5
	cp 3
	jr nc, .redrawB
	; redraw A
	ld b, a
	xor a
	ld [wCol], a
	ld a, [wTicks + 0]
	swap a
	srl a
	and 1
	add 6
	jr .common
.redrawB
	sub 3
	ld b, a
	ld a, 12
	ld [wCol], a
	ld a, [wTicks]
	swap a
	srl a
	and 1
	add 8
.common
	push bc
	call SetBuf
	pop bc
	; rows 6g .. 6g+5, g = B
	ld a, b
	add a
	add b
	add a
	ld b, a                 ; first row
	push bc
	ld c, 6
	call AppendRows         ; double entries
	pop bc
	ld a, b
	cp 12
	ret nz                  ; not the redraw's last group
	call QAppendFlip
IF DEF(MUT_NO_TWINS)
	ret
ENDC
	ld b, 0
	ld c, 18
	; twins for every row of this redraw, behind the flip
	ld a, 1
	ld [wK], a
	jp AppendRowsTwin

; B = first row, C = rows: double entries of 20 bytes at (row, wCol).
AppendRows:
	xor a
	ld [wK], a
AppendRowsTwin:
.row
	push bc
IF DEF(B3_HUD)
	ld a, b
	inc a                   ; the background starts at map row 1
	ld l, a
ELSE
	ld l, b
ENDC
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld a, [wCol]
	add l
	ld e, a
	ld d, h                 ; DE = map offset
	ld hl, wBuf
	ld c, 20
	ld a, [wK]
	and a
	jr nz, .twin
	call QAppendDouble
	jr .next
.twin
	call QAppendTwin
.next
	pop bc
	inc b
	dec c
	jr nz, .row
	ret
