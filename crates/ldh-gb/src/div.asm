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
