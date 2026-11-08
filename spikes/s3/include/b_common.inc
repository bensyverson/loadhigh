; S3(b) common: the budget (B = 170 with the STAT work, rulings ▸ Tenth round 3;
; S3(a) measured 176 without it; E = 5) and helpers. A test that was measured at
; another B (S3(d)'s fill to exactly 176) defines DRAIN_B before including this.
; s3b.py mirrors every test's writes; change both together.

IF !DEF(DRAIN_B)
DEF DRAIN_B EQU 170
ENDC
DEF DRAIN_E EQU 5
IF !DEF(QSIZE)
DEF QSIZE EQU 2048
ENDC

INCLUDE "harness.inc"

SECTION "b common wram", WRAM0
wBuf:: ds 64           ; a run of one tile value, the entries' source
wK:: db
wCutNum:: db

SECTION "b common", ROM0

; Fills wBuf with A.
SetBuf::
	ld hl, wBuf
	ld c, 32
.l
	ld [hl+], a
	dec c
	jr nz, .l
	ret

; DE = $9800 + B * 32 + C (row B, column C).
CellAddr::
	ld l, b
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld a, l
	add c
	ld e, a
	ld a, h
	adc HIGH($9800)
	ld d, a
	ret

; Direct fill, LCD off: rows 0..17, columns C..C+19 of $9800 with A.
DirectRedraw::
	ld [wK], a
	ld b, 0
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
	cp 18
	jr nz, .row
	ret

; Probe: VRAM byte at row B, column C into wProbe[wProbeN] (LCD off).
Probe::
	call CellAddr
	ld a, [wProbeN]
	and 15
	ld c, a
	ld b, 0
	ld hl, wProbe
	add hl, bc
	ld a, [de]
	ld [hl], a
	ld hl, wProbeN
	inc [hl]
	ret
