; `clear(bg)` and `clear(fixed)` (04 §7; question 812 (b); patterns.md
; Errata 230): rows of a hardware map, each one fill record of one byte
; (queue.asm ▸ QAppendFill), a map row of 32 cells apart.

SECTION "fill.asm:@LINE@:fill rows", ROM0

; In: A = the byte, HL = the first row's first cell, B = each row's
; length (1 to FILL_MAX, within a page), C = the rows (1 or more). Out: A,
; BC and HL clobbered; DE kept, as TextQueue keeps it (the walk's code
; holds its record there across a statement).
FillRows:
	push de
	ld d, h
	ld e, l
.row
	push af
	push bc
	call QAppendFill        ; DE past the run; A, C and HL clobbered
	pop bc
	ld a, 32
	sub b
	add e
	ld e, a
	adc d
	sub e
	ld d, a                 ; DE = the next row's first cell
	pop af
	dec c
	jr nz, .row
	pop de
	ret
