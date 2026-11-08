; S3(b) run 5: a visible group over B outside an `allow tear` opt-in.
; Every 32 ticks at t % 32 == 16: 4 entries of 64 bytes (rows 2-3, 4-5, 6-7,
; 8-9, all 32 columns), tile 10 + ((t >> 5) & 1): charge 4 * (64 + 5) + 5 =
; 281 > B = 176, so it drains over two VBlanks and tears once.
INCLUDE "b_common.inc"

SECTION "test", ROM0
TestInit:
TestCutBody:
	ret

TestTick:
	ld a, [wTicks]
	and 31
	cp 16
	ret nz
	xor a                   ; no GROUP_ALLOW_TEAR
	call QAppendGroup
	ld a, [wTicks]
	swap a
	srl a
	and 1
	add 10
	ld hl, wBuf
	ld c, 64
.fill
	ld [hl+], a
	dec c
	jr nz, .fill
FOR R, 2, 10, 2
	ld de, $9800 + R * 32
	ld hl, wBuf
	ld c, 64
	call QAppendCopy
ENDR
	ret
