; `rand(lo, hi)` with bounds read at run time (leaf WDy6qg): A = C + HL
; mod (B − C + 1), B = hi, C = lo, HL the stream's next state, the count
; taken as ldh-tables rand.rs takes it in a u16. RandSpan compares the
; bounds unsigned, RandSpanS signed. In order, B ≥ C, the count is one
; byte (0 meaning 256) and Range divides; reversed by d = C − B, the
; modulus is $10001 − d, above $8000, so HL mod it is HL, less the
; modulus once when HL + d − 1 carries out of 16 bits, and its low byte
; is L + d − 1 then. DE kept.

SECTION "rand_spans.asm:@LINE@:rand spans", ROM0
RandSpanS:
	push de
	ld a, c
	xor $80
	ld e, a
	ld a, b
	xor $80
	cp e
	jr RandSpan.order
RandSpan:
	push de
	ld a, b
	cp c
.order
	jr c, .reversed
	pop de
	ld a, b
	sub c
	inc a
	ld b, a
	jp Range
.reversed
	ld a, c
	sub b
	dec a
	ld e, a
	ld d, 0
	add hl, de
	ld a, l
	jr c, .wrapped
	sub e
.wrapped
	add c
	pop de
	ret
