; Pattern-table rows as macros, one per row id of project/design/patterns.md
; (SHA-256 826be57b…). The lowered programs are sequences of these; code
; that is not a row is the runtime's (rt.inc) and says so.

MACRO A1 ; k: HL = DE + k
	ld h, d
	ld a, e
	add \1
	ld l, a
ENDM
MACRO A2
	inc l
ENDM
MACRO A3 ; nn
	ld hl, \1
ENDM
MACRO A4 ; k: HL += k within the page
	ld a, l
	add \1
	ld l, a
ENDM
MACRO L1
	ld a, \1
ENDM
MACRO L2
	ld a, [\1]
ENDM
MACRO L3 ; k
	A1 \1
	ld a, [hl]
ENDM
MACRO L4
	ldh a, [\1]
ENDM
MACRO S1
	ld [\1], a
ENDM
MACRO S2 ; k
	ld c, a
	A1 \1
	ld [hl], c
ENDM
MACRO S3
	ldh [\1], a
ENDM
MACRO S4 ; k
	ld c, a
	A4 \1
	ld [hl], c
ENDM
MACRO S5 ; k, n
	A1 \1
	ld [hl], \2
ENDM
MACRO S6 ; nn, n
	ld a, \2
	ld [\1], a
ENDM
MACRO B2 ; op, tmp
	ld b, a
	ldh a, [\2]
	ld c, a
	ld a, b
	\1 c
ENDM
MACRO B4 ; k, op, n
	A1 \1
	ld a, [hl]
	\2 \3
	ld [hl], a
ENDM
MACRO B5 ; nn
	ld hl, \1
	inc [hl]
ENDM
MACRO B6 ; k
	A1 \1
	inc [hl]
ENDM
MACRO U1
	cpl
	inc a
ENDM
MACRO U3
	bit 7, a
	jr z, .u3\@
	cpl
	inc a
.u3\@
ENDM
MACRO U4
	and a
	jr z, .u4\@
	bit 7, a
	ld a, 1
	jr z, .u4\@
	ld a, $FF
.u4\@
ENDM
; W1/W2: px at HL += / -= imm (b0, b1, b2)
MACRO W1
	ld a, [hl]
	add \1
	ld [hl+], a
	ld a, [hl]
	adc \2
	ld [hl+], a
	ld a, [hl]
	adc \3
	ld [hl], a
ENDM
MACRO W2
	ld a, [hl]
	sub \1
	ld [hl+], a
	ld a, [hl]
	sbc \2
	ld [hl+], a
	ld a, [hl]
	sbc \3
	ld [hl], a
ENDM
MACRO W4 ; i8 in A -> px tmp at \1 (frac), \1+1, \1+2
	ldh [\1 + 1], a
	add a
	sbc a
	ldh [\1 + 2], a
	xor a
	ldh [\1], a
ENDM
; M1 for an HL-addressed px into tmp t: per byte load + S3 + A2
MACRO M1_TO_TMP ; t
	ld a, [hl]
	ldh [\1], a
	A2
	ld a, [hl]
	ldh [\1 + 1], a
	A2
	ld a, [hl]
	ldh [\1 + 2], a
ENDM
; M1 tmp t into the px at HL
MACRO M1_FROM_TMP ; t
	ldh a, [\1]
	ld [hl], a
	A2
	ldh a, [\1 + 1]
	ld [hl], a
	A2
	ldh a, [\1 + 2]
	ld [hl], a
ENDM
; W3: px at HL (x) op tmp y -> tmp d ; op add/sub, then adc/sbc
MACRO W3 ; first, carry-op, y, d
	ldh a, [\3]
	ld c, a
	ld a, [hl]
	\1 c
	ldh [\4], a
	A2
	ldh a, [\3 + 1]
	ld c, a
	ld a, [hl]
	\2 c
	ldh [\4 + 1], a
	A2
	ldh a, [\3 + 2]
	ld c, a
	ld a, [hl]
	\2 c
	ldh [\4 + 2], a
ENDM
MACRO C1
	cp \1
ENDM
MACRO C5 ; i8 vs imm, signed (C: a < n)
	xor $80
	cp (\1) ^ $80
ENDM
MACRO C6 ; i8 <= / > imm
	xor $80
	cp ((\1) + 1) ^ $80
ENDM
MACRO C9 ; px at HL vs imm b0,b1,b2 (C: x < imm)
	ld a, [hl+]
	sub \1
	ld a, [hl+]
	sbc \2
	ld a, [hl]
	xor $80
	sbc (\3) ^ $80
ENDM
MACRO C12 ; cmp -> bool, \1 = the flag that means false (nc, c, nz, z)
	ld a, 0
	jr \1, .c12\@
	inc a
.c12\@
ENDM
; T6 WaitTicks on trail offset t
MACRO T6 ; t, label, n
	A1 \1
	ld [hl], HIGH(\2)
	A2
	ld [hl], LOW(\2)
	A2
	ld [hl], LOW(\3)
	A2
	ld [hl], HIGH(\3)
	ret
ENDM
; T7 without its ret is T8's prefix
MACRO T7NORET ; t, label
	A1 \1
	ld [hl], HIGH(\2)
	A2
	ld [hl], LOW(\2)
ENDM
MACRO T7
	T7NORET \1, \2
	ret
ENDM
MACRO T8 ; t, cond block (falls into it)
	T7NORET \1, \2
ENDM
MACRO T9 ; t, edge block
	T7 \1, \2
ENDM
MACRO T9EDGE ; mask
	ldh a, [hPressed]
	and \1
	ret z
ENDM
MACRO T10 ; t
	A1 \1
	ld [hl], 0
	ret
ENDM
MACRO T15 ; scene, t
	ld a, \1
	ld [wNextScene], a
	T10 \2
ENDM
MACRO K6 ; slot0, false-label
	ld a, [\1]
	add a
	jr z, \2
	jr c, \2
ENDM
MACRO K11 ; sfx id
	ld a, \1
	ld [wSfxReq], a
ENDM
MACRO K14 ; mask
	ldh a, [hHeld]
	and \1
ENDM
