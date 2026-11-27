SECTION "div_u8.asm:@LINE@:byte division", ROM0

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
