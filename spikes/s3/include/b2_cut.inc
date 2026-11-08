; S3(b) run 2: `cut { 360-byte redraw }` every 64 ticks, at t % 64 == 40,
; with a settile (row 5, column 5, tile 10; one byte, the odd copier) queued
; in the cut's statement tick. The body probes that cell, then redraws rows
; 0..17, columns 0..19 with 6 + (cut number & 1), cut number = t >> 6.
INCLUDE "b_common.inc"

SECTION "test", ROM0
TestInit:
	ret

TestTick:
	ld a, [wTicks]
	and 63
	cp 40
	ret nz
	ld a, [wTicks]
	swap a
	srl a
	srl a
	and 3
	ld [wCutNum], a
	xor a
	call QAppendGroup
	ld a, 10
	call SetBuf
	ld b, 5
	ld c, 5
	call CellAddr
	ld hl, wBuf
	ld c, 1
	call QAppendCopy
	ld a, 1
	ld [wCutArm], a
	ret

TestCutBody:
	ld b, 5
	ld c, 5
	call Probe
	ld a, [wCutNum]
	and 1
	add 6
	ld c, 0
	jp DirectRedraw
