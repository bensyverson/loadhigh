; S3(b) run 3: two 360-byte redraws in a row into a `double` map, each over
; three groups ending in a flip, then the catch-up twins (04 §7, check C8).
; c = t & 31, cycle = t >> 5. Every tick opens a group.
;   c = 8, 9, 10:  redraw A, rows 6g..6g+5 (g = c - 8), columns 0..19,
;                  tile 6 + (cycle & 1); at c = 10 a flip, then 18 twins
;   c = 11, 12, 13: redraw B, columns 12..31, tile 8 + (cycle & 1); flip, twins
; Without a STAT handler there is no top HUD here (out of scope: PrGFJK).
INCLUDE "b_common.inc"

SECTION "test wram", WRAM0
wCol:: db

SECTION "test", ROM0
TestInit:
TestCutBody:
	ret

TestTick:
	xor a
	call QAppendGroup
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
	ld l, b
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
