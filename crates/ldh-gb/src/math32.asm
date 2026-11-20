; Four-byte arithmetic (patterns.md Errata 153, 154): `*` of `u32` and
; `i32`, and fixed point's `*`, as the low 32 bits of the product of the
; operands extended to four bytes (math32.rs takes the fixed-point
; product's bytes from bit 8: ldh-tables arith.rs ▸ exact, `(x × y) >> 8`,
; which floors); `/` and `%` of `u32` and `i32`, and fixed point's `/` of
; the dividend shifted left 8 (`(x << 8) / y`, truncated toward zero), by
; restoring division on the magnitudes. The low bytes of a product are
; the wrapped product of signed and unsigned values alike, and the ROM's
; `*` and `/` wrap (06 ▸ LIR). A divisor of 0, which the interpreter
; stops on, leaves a quotient of all ones and the dividend as the
; remainder (of the magnitudes, for a signed division), as DivU16 does.

SECTION "math32.asm:@LINE@:four-byte words", HRAM
hM32A:: ds 4            ; the multiplicand or dividend, then the result
hM32R:: ds 4            ; the remainder, just above hM32A: one shift moves both
hM32B:: ds 4            ; the multiplier or divisor
hM32T:: ds 1            ; a multiplier byte, then the bits left

SECTION "math32.asm:@LINE@:four-byte arithmetic", ROM0

; hM32A = hM32A × hM32B mod 2^32, signed: the magnitudes' product, negated
; when the signs differ (exact mod 2^32: -2^31's magnitude is $80000000).
; DE kept.
Mul32S::
	ldh a, [hM32A + 3]
	ld b, a
	ldh a, [hM32B + 3]
	xor b
	push af                 ; A bit 7 = the product's sign
	bit 7, b
	ld hl, hM32A
	call nz, Neg32
	ldh a, [hM32B + 3]
	bit 7, a
	ld hl, hM32B
	call nz, Neg32
	call Mul32
	pop af
	bit 7, a
	ret z
	ld hl, hM32A
	jp Neg32

; hM32A = hM32A × hM32B mod 2^32: shift and add, DEHL the product, BC the
; multiplicand's low half, a multiplier byte at a time from its top; a
; zero byte only moves the product up a byte. DE kept.
Mul32::
	push de
	ldh a, [hM32A]
	ld c, a
	ldh a, [hM32A + 1]
	ld b, a
	ld hl, 0
	ld d, h
	ld e, l
	ldh a, [hM32B + 3]
	call .byte
	ldh a, [hM32B + 2]
	call .byte
	ldh a, [hM32B + 1]
	call .byte
	ldh a, [hM32B]
	call .byte
	ld a, l
	ldh [hM32A], a
	ld a, h
	ldh [hM32A + 1], a
	ld a, e
	ldh [hM32A + 2], a
	ld a, d
	ldh [hM32A + 3], a
	pop de
	ret
; DEHL = DEHL × 256 + A × the multiplicand, mod 2^32.
.byte
	and a
	jr nz, .bits
	ld d, e
	ld e, h
	ld h, l
	ld l, a
	ret
.bits
	ldh [hM32T], a
	ld a, 8
.bit
	push af
	add hl, hl
	rl e
	rl d
	ldh a, [hM32T]
	add a
	ldh [hM32T], a
	jr nc, .next
	add hl, bc
	ldh a, [hM32A + 2]
	adc e
	ld e, a
	ldh a, [hM32A + 3]
	adc d
	ld d, a
.next
	pop af
	dec a
	jr nz, .bit
	ret

; Signed: hM32A, hM32R = hM32A ÷ hM32B, hM32A mod hM32B, the quotient
; truncated toward zero and the remainder of the dividend's sign
; (ldh-tables arith.rs ▸ trunc_div); Div32 on the magnitudes, then the
; signs. DE kept.
Div32S::
	ldh a, [hM32A + 3]
	ld b, a                 ; B bit 7 = the dividend's sign
	ldh a, [hM32B + 3]
	xor b
	ld c, a                 ; C bit 7 = the quotient's sign
	push bc
	bit 7, b
	ld hl, hM32A
	call nz, Neg32
	ldh a, [hM32B + 3]
	bit 7, a
	ld hl, hM32B
	call nz, Neg32
	call Div32
	pop bc
	bit 7, c
	ld hl, hM32A
	call nz, Neg32
	bit 7, b
	ret z
	ld hl, hM32R
	; falls into Neg32

; [HL] to [HL + 3] = 0 minus themselves. B and C kept.
Neg32::
	xor a
	sub [hl]
	ld [hl+], a
	ld a, 0                 ; keeps the borrow
	sbc [hl]
	ld [hl+], a
	ld a, 0
	sbc [hl]
	ld [hl+], a
	ld a, 0
	sbc [hl]
	ld [hl], a
	ret

; Unsigned: hM32A, hM32R = hM32A ÷ hM32B, hM32A mod hM32B. Restoring
; division, a bit a step, the dividend's leading zero bytes skipped (each
; would shift a 0 into a remainder of 0 below a nonzero divisor); DEBC
; holds the divisor. DE kept.
Div32::
	push de
	ld hl, hM32B
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ld e, a
	ld d, [hl]
	xor a
	ldh [hM32R], a
	ldh [hM32R + 1], a
	ldh [hM32R + 2], a
	ldh [hM32R + 3], a
	ld a, b
	or c
	or d
	or e
	jp z, .by_zero
	ld a, 32
.skip
	ld l, a
	ldh a, [hM32A + 3]
	and a
	ld a, l
	jr nz, .start
	sub 8
	jp z, .done             ; a dividend of 0: a quotient of 0
	ld l, a
	ldh a, [hM32A + 2]
	ldh [hM32A + 3], a
	ldh a, [hM32A + 1]
	ldh [hM32A + 2], a
	ldh a, [hM32A]
	ldh [hM32A + 1], a
	xor a
	ldh [hM32A], a
	ld a, l
	jr .skip
.start
	ldh [hM32T], a
.step
	ld hl, hM32A            ; hM32A then hM32R: one eight-byte shift
	sla [hl]
	inc l
	rl [hl]
	inc l
	rl [hl]
	inc l
	rl [hl]
	inc l
	rl [hl]
	inc l
	rl [hl]
	inc l
	rl [hl]
	inc l
	rl [hl]
	ld l, LOW(hM32R)        ; after k shifts the remainder is below 2^k: no carry out
	ld a, [hl+]
	sub c
	ld a, [hl+]
	sbc b
	ld a, [hl+]
	sbc e
	ld a, [hl]
	sbc d
	jr c, .next
	ld l, LOW(hM32R)
	ld a, [hl]
	sub c
	ld [hl+], a
	ld a, [hl]
	sbc b
	ld [hl+], a
	ld a, [hl]
	sbc e
	ld [hl+], a
	ld a, [hl]
	sbc d
	ld [hl], a
	ld l, LOW(hM32A)
	inc [hl]                ; the quotient's new bit, 0 after the shift
.next
	ldh a, [hM32T]
	dec a
	ldh [hM32T], a
	jr nz, .step
.done
	pop de
	ret
.by_zero
	ld hl, hM32A
	ld de, hM32R
	ld c, 4
.copy
	ld a, [hl]
	ld [de], a
	ld [hl], $FF
	inc l
	inc e
	dec c
	jr nz, .copy
	pop de
	ret
