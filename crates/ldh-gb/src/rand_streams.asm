; `rand` of a named stream (04 §6 ▸ rand streams; patterns.md Errata 236):
; RandHL is Rand0's xorshift16 (7, 9, 8) step on the stream whose word HL
; names, each `rng` a WRAM word seeded at power-on. HL = next(), A = its
; low byte, BC and DE kept, as Rand0 leaves them for Range.

SECTION "rand_streams.asm:@LINE@:rand streams", ROM0
RandHL:
	push bc
	push de
	push hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld d, h
	ld e, l
	ld b, 7
.s7
	sla e
	rl d
	dec b
	jr nz, .s7
	ld a, l
	xor e
	ld l, a
	ld a, h
	xor d
	ld h, a
	ld a, h
	srl a
	xor l
	ld l, a
	ld a, l
	xor h
	ld h, a
	ld d, h
	ld e, l
	pop hl
	ld a, e
	ld [hl+], a
	ld [hl], d
	ld h, d
	ld l, e
	ld a, l
	pop de
	pop bc
	ret
