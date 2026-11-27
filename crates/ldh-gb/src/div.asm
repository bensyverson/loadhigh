; Unsigned `/` and `%` of one or two bytes (patterns.md Errata 43; 04 §6:
; an integer quotient truncates): restoring division, a bit a step. A
; divisor of 0, which the interpreter stops, leaves a quotient of $FFFF
; and the dividend as the remainder.

SECTION "div.asm:@LINE@:division words", HRAM
hDivN:: ds 2            ; the dividend, then the quotient
hDivD:: ds 2            ; the divisor
hDivR:: ds 2            ; the remainder

SECTION "div.asm:@LINE@:division", ROM0

; hDivN, hDivR = hDivN ÷ hDivD, hDivN mod hDivD, unsigned. DE kept.
DivU16::
	push de
	ldh a, [hDivN]
	ld l, a
	ldh a, [hDivN + 1]
	ld h, a                 ; HL = the dividend, shifted into the quotient
	ldh a, [hDivD]
	ld c, a
	ldh a, [hDivD + 1]
	ld b, a                 ; BC = the divisor
	ld de, 0                ; DE = the remainder
	ld a, 16
.step
	push af
	add hl, hl
	rl e
	rl d
	ld a, e
	sub c
	ld e, a
	ld a, d
	sbc b
	ld d, a
	jr nc, .fits
	ld a, e
	add c
	ld e, a
	ld a, d
	adc b
	ld d, a
	jr .next
.fits
	inc l
.next
	pop af
	dec a
	jr nz, .step
	ld a, l
	ldh [hDivN], a
	ld a, h
	ldh [hDivN + 1], a
	ld a, e
	ldh [hDivR], a
	ld a, d
	ldh [hDivR + 1], a
	pop de
	ret

; The same for one byte (leaf nWdjSb): hDivN, hDivR = hDivN ÷ hDivD, hDivN
; mod hDivD, the low bytes only, eight steps where DivU16 takes sixteen. A
; divisor of 0 leaves a quotient of $FF and the dividend as the remainder.
; DE kept; A, BC, HL and the flags die.
DivU8::
	ldh a, [hDivN]
	ld l, a                 ; L = the dividend, shifted into the quotient
	ldh a, [hDivD]
	ld b, a                 ; B = the divisor
	xor a                   ; A = the remainder
	ld c, 8
.step
	sla l
	rla
	jr c, .fits             ; the remainder passed 8 bits: it is above any divisor
	cp b
	jr c, .next
.fits
	sub b
	inc l
.next
	dec c
	jr nz, .step
	ldh [hDivR], a
	ld a, l
	ldh [hDivN], a
	ret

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
