; Corrected comparison rows (deviation D1 of the S1 finding): patterns.md's
; C8–C11 apply `xor $80` to the high byte between `sbc`s, and `xor` clears
; carry, so the borrow from the lower bytes is lost. The corrected form biases
; the high byte first, into B. Cost 20 M (C9 as frozen: 14).

MACRO C9F ; px at HL (frac) vs imm b0, b1, b2 -> C: x < imm
	inc l
	inc l
	ld a, [hl]
	xor $80
	ld b, a
	dec l
	dec l
	ld a, [hl+]
	sub \1
	ld a, [hl]
	sbc \2
	ld a, b
	sbc (\3) ^ $80
ENDM

; K5: resolve the reference in loc k (index, gen) through a page-aligned
; slot-address table; HL = the slot base, or jump to `none`.
MACRO K5 ; k, tbl, none
	A1 \1
	ld c, [hl]
	A2
	ld b, [hl]
	ld hl, \2
	ld a, c
	add a
	add l
	ld l, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	inc l
	ld a, [hl-]
	cp b
	jp nz, \3               ; T2's jp form: out of jr range
ENDM

; L1 + S4 for a 1-byte immediate through a reference (k relative to HL).
MACRO SETREF ; k, n
	L1 \2
	S4 \1
ENDM
MACRO SETREF_PX ; k (to the frac byte), b0, b1, b2
	SETREF \1, \2
	SETREF 1, \3
	SETREF 1, \4
ENDM
; S5 per byte for a px immediate into fld k.
MACRO SETFLD_PX ; k, b0, b1, b2
	A1 \1
	ld [hl], \2
	A2
	ld [hl], \3
	A2
	ld [hl], \4
ENDM

MACRO K6J ; K6 with T2's jp form (target out of jr range)
	ld a, [\1]
	add a
	jp z, \2
	jp c, \2
ENDM
