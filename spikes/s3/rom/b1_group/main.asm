; S3(b) run 1: a Sokoban-sized 16-byte group each tick, 8 entries of 2 bytes.
; Entry k of tick t: idx = (8t + k) & 255, row idx >> 4, column (idx & 15) * 2,
; both bytes 6 + ((t >> 5) & 1).
INCLUDE "b_common.inc"

SECTION "test", ROM0
TestInit:
TestCutBody:
	ret

TestTick:
	xor a
	call QAppendGroup
	ld a, [wTicks]
	swap a
	srl a
	and 1
	add 6
	call SetBuf
	ld a, [wTicks]
	add a
	add a
	add a
	ld [wK], a
	ld b, 8
.entry
	push bc
	ld a, [wK]
	ld e, a
	and $0F
	add a
	ld c, a                 ; column
	ld a, e
	swap a
	and $0F
	ld b, a                 ; row
	call CellAddr
	ld hl, wBuf
	ld c, 2
	call QAppendCopy
	ld hl, wK
	inc [hl]
	pop bc
	dec b
	jr nz, .entry
	ret
