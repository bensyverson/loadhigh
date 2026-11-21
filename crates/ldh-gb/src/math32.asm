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

; The operands are WRAM's, on one page (Div32 steps through wM32A and
; wM32R by their low byte), which ldh-lower places (ldh-ir
; lir::Kernel::Math32; patterns.md Errata 402): HRAM's 127 bytes did not
; hold every kernel's words. In order: wM32A (4) the multiplicand or
; dividend, then the result; wM32R (4) the remainder, just above wM32A, so
; one shift moves both; wM32B (4) the multiplier or divisor. The loop
; count stays HRAM's, read and written at every bit.

SECTION "math32.asm:@LINE@:loop count", HRAM
hM32T:: db              ; a multiplier byte, then the bits left

SECTION "math32.asm:@LINE@:four-byte arithmetic", ROM0

; wM32A = wM32A × wM32B mod 2^32, signed: the magnitudes' product, negated
; when the signs differ (exact mod 2^32: -2^31's magnitude is $80000000).
; DE kept.
Mul32S::
	ld a, [wM32A + 3]
	ld b, a
	ld a, [wM32B + 3]
	xor b
	push af                 ; A bit 7 = the product's sign
	bit 7, b
	ld hl, wM32A
	call nz, Neg32
	ld a, [wM32B + 3]
	bit 7, a
	ld hl, wM32B
	call nz, Neg32
	call Mul32
	pop af
	bit 7, a
	ret z
	ld hl, wM32A
	jp Neg32

; wM32A = wM32A × wM32B mod 2^32: shift and add, DEHL the product, BC the
; multiplicand's low half, a multiplier byte at a time from its top; a
; zero byte only moves the product up a byte. DE kept.
Mul32::
	push de
	ld a, [wM32A]
	ld c, a
	ld a, [wM32A + 1]
	ld b, a
	ld hl, 0
	ld d, h
	ld e, l
	ld a, [wM32B + 3]
	call .byte
	ld a, [wM32B + 2]
	call .byte
	ld a, [wM32B + 1]
	call .byte
	ld a, [wM32B]
	call .byte
	ld a, l
	ld [wM32A], a
	ld a, h
	ld [wM32A + 1], a
	ld a, e
	ld [wM32A + 2], a
	ld a, d
	ld [wM32A + 3], a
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
	ld a, [wM32A + 2]
	adc e
	ld e, a
	ld a, [wM32A + 3]
	adc d
	ld d, a
.next
	pop af
	dec a
	jr nz, .bit
	ret

; Signed: wM32A, wM32R = wM32A ÷ wM32B, wM32A mod wM32B, the quotient
; truncated toward zero and the remainder of the dividend's sign
; (ldh-tables arith.rs ▸ trunc_div); Div32 on the magnitudes, then the
; signs. DE kept.
Div32S::
	ld a, [wM32A + 3]
	ld b, a                 ; B bit 7 = the dividend's sign
	ld a, [wM32B + 3]
	xor b
	ld c, a                 ; C bit 7 = the quotient's sign
	push bc
	bit 7, b
	ld hl, wM32A
	call nz, Neg32
	ld a, [wM32B + 3]
	bit 7, a
	ld hl, wM32B
	call nz, Neg32
	call Div32
	pop bc
	bit 7, c
	ld hl, wM32A
	call nz, Neg32
	bit 7, b
	ret z
	ld hl, wM32R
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

; Unsigned: wM32A, wM32R = wM32A ÷ wM32B, wM32A mod wM32B. Restoring
; division, a bit a step, the dividend's leading zero bytes skipped (each
; would shift a 0 into a remainder of 0 below a nonzero divisor); DEBC
; holds the divisor. DE kept.
Div32::
	push de
	ld hl, wM32B
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ld e, a
	ld d, [hl]
	xor a
	ld [wM32R], a
	ld [wM32R + 1], a
	ld [wM32R + 2], a
	ld [wM32R + 3], a
	ld a, b
	or c
	or d
	or e
	jp z, .by_zero
	ld a, 32
.skip
	ld l, a
	ld a, [wM32A + 3]
	and a
	ld a, l
	jr nz, .start
	sub 8
	jp z, .done             ; a dividend of 0: a quotient of 0
	ld l, a
	ld a, [wM32A + 2]
	ld [wM32A + 3], a
	ld a, [wM32A + 1]
	ld [wM32A + 2], a
	ld a, [wM32A]
	ld [wM32A + 1], a
	xor a
	ld [wM32A], a
	ld a, l
	jr .skip
.start
	ldh [hM32T], a
.step
	ld hl, wM32A            ; wM32A then wM32R: one eight-byte shift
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
	ld l, LOW(wM32R)        ; after k shifts the remainder is below 2^k: no carry out
	ld a, [hl+]
	sub c
	ld a, [hl+]
	sbc b
	ld a, [hl+]
	sbc e
	ld a, [hl]
	sbc d
	jr c, .next
	ld l, LOW(wM32R)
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
	ld l, LOW(wM32A)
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
	ld hl, wM32A
	ld de, wM32R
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
