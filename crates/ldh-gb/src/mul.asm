; `*` of one or two integer bytes (patterns.md Errata 47): the product's
; low 16 bits, shift and add, a bit of the multiplier a step from its
; top. The low bytes of a product are the same for signed and unsigned
; values, and the ROM's `*` wraps (06 ▸ LIR).

SECTION "mul.asm:@LINE@:multiplication words", HRAM
hMulA:: ds 2            ; the multiplicand, then the product
hMulB:: ds 2            ; the multiplier

SECTION "mul.asm:@LINE@:multiplication", ROM0

; hMulA = hMulA × hMulB mod 65536. DE kept.
MulU16::
	push de
	ldh a, [hMulA]
	ld c, a
	ldh a, [hMulA + 1]
	ld b, a                 ; BC = the multiplicand
	ldh a, [hMulB]
	ld e, a
	ldh a, [hMulB + 1]
	ld d, a                 ; DE = the multiplier
	ld hl, 0
	ld a, 16
.step
	add hl, hl
	sla e
	rl d
	jr nc, .skip
	add hl, bc
.skip
	dec a
	jr nz, .step
	ld a, l
	ldh [hMulA], a
	ld a, h
	ldh [hMulA + 1], a
	pop de
	ret
