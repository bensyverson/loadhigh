SECTION "div_s16.asm:@LINE@:signed division", ROM0

; Signed (patterns.md Errata 55; ldh-tables arith.rs ▸ trunc_div): hDivN,
; hDivR = hDivN ÷ hDivD, hDivN mod hDivD, the quotient truncated toward
; zero and the remainder taking the dividend's sign; DivU16 on the
; magnitudes, then the signs. DE kept.
DivS16::
	ldh a, [hDivN + 1]
	ld b, a                 ; B bit 7 = the dividend's sign
	ldh a, [hDivD + 1]
	xor b
	ld c, a                 ; C bit 7 = the quotient's sign
	push bc
	bit 7, b
	jr z, .dividend
	ld hl, hDivN
	call .negate
.dividend
	ldh a, [hDivD + 1]
	bit 7, a
	jr z, .divisor
	ld hl, hDivD
	call .negate
.divisor
	call DivU16
	pop bc
	bit 7, c
	jr z, .quotient
	ld hl, hDivN
	call .negate
.quotient
	bit 7, b
	ret z
	ld hl, hDivR
	; falls into .negate
; [HL], [HL + 1] = 0 minus themselves
.negate
	xor a
	sub [hl]
	ld [hl+], a
	ld a, 0                 ; keeps the borrow
	sbc [hl]
	ld [hl], a
	ret

