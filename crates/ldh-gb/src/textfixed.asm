; An integer text hole of the formats TextU8 and TextU16 do not take, and
; of the types they are not (TextInt at the end; patterns.md Errata 320)
; shares this file's padding, so it follows TextFixed's last lines.
; A fixed-point text hole (patterns.md Errata 241; 03 ▸ Templates ▸
; Formats; question 789), as ldh-tables decimal.rs shows it: the value's
; magnitude m in 256ths, its whole part m >> 8 and its fraction byte
; f = m & $FF; N decimals of f by tens (a digit the high byte of f × 10,
; f its low byte), rounded up when what is left is half or more, the carry
; going through the decimals into the whole part; `-` first when the value
; is negative and what is shown is not zero. A bare hole takes the
; fewest places that read back (FixShortest, by f alone, which never
; carries); a width, a zero-padded width and `+` then move what was
; written and pad it. Glyphs go at hTextPtr (queue.asm ▸ TextStart).

DEF FIX_BARE EQU 0
DEF FIX_PLACES EQU 1
DEF FIX_WIDTH EQU 2
DEF FIX_ZERO EQU 3
DEF FIX_PLUS EQU 4
; GlyphFixed's codes past the ten digits.
DEF FIX_MINUS EQU 10
DEF FIX_DOT EQU 11
DEF FIX_PLUSSIGN EQU 12
DEF FIX_SPACE EQU 13

; The words are WRAM's, on one page, which ldh-lower places (ldh-ir
; lir::Kernel::TextFixed; patterns.md Errata 402): a hole is shown only
; when its text is drawn, and HRAM's 127 bytes did not hold every kernel's
; words. In order:
;   wFixRaw (4)   the value, low byte first, its sign through 3 bytes (4 for TextInt)
;   wFixInt       what a stored text's value is (textstore.asm): 0 a fixed-point
;                 one, else bit 6 an integer, bit 7 signed, bits 0-2 its bytes
;   wIntN         TextInt's places left
;   wIntD         TextInt's digit being found
;   wFixKind      FIX_BARE … FIX_PLUS
;   wFixW         a width's cells
;   wFixN         the decimals shown
;   wFixFlag      the value's sign, then whether a digit is shown
;   wFixFrac (8)  the decimals, most significant first, stepped through by
;                 their low byte

SECTION "textfixed.asm:@LINE@:fixed hole", ROM0

; wFixRaw = the value; B = the format's kind, C = its number (N or W).
; A, BC and HL die; DE kept.
TextFixed::
	push de
	ld a, b
	ld [wFixKind], a
	ld a, c
	ld [wFixW], a
	ld a, [wFixRaw + 2]
	rlca
	and 1
	ld [wFixFlag], a
	jr z, .positive
	ld a, [wFixRaw]
	cpl
	add 1
	ld [wFixRaw], a
	ld a, [wFixRaw + 1]
	cpl
	adc 0
	ld [wFixRaw + 1], a
	ld a, [wFixRaw + 2]
	cpl
	adc 0
	ld [wFixRaw + 2], a
.positive
	; N: C for `.N`, else the fewest places that read back.
	ld a, b
	cp FIX_PLACES
	ld a, c
	jr z, .places
IF DEF(TEXT_FX)
	ld a, [wFixRaw]
	ld hl, FixShortest
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
ELSE
	xor a                   ; no fixed-point hole: TextInt's values alone come here
ENDC
.places
	ld [wFixN], a
	ld b, a                 ; B = the decimals to find
	ld a, [wFixRaw]
	ld e, a                 ; E = the fraction left
	ld c, LOW(wFixFrac)
	ld a, b
	and a
	jr z, .round
.decimal
	push bc
	ld h, 0
	ld l, e
	add hl, hl
	ld b, h
	ld c, l                 ; BC = f × 2
	add hl, hl
	add hl, hl
	add hl, bc              ; HL = f × 10
	pop bc
	ld e, l
	ld a, h
	ld h, HIGH(wFixFrac)    ; C the decimal's low byte: wFixFrac is on one page
	ld l, c
	ld [hl], a
	inc c
	dec b
	jr nz, .decimal
.round
	bit 7, e
	jr z, .sign
.carry
	ld a, c
	cp LOW(wFixFrac)
	jr z, .whole_up
	dec c
	ld h, HIGH(wFixFrac)
	ld l, c
	ld a, [hl]
	inc a
	cp 10
	jr c, .carried
	xor a
	ld [hl], a
	jr .carry
.carried
	ld [hl], a
	jr .sign
.whole_up
	ld a, [wFixRaw + 1]
	add 1
	ld [wFixRaw + 1], a
	ld a, [wFixRaw + 2]
	adc 0
	ld [wFixRaw + 2], a
.sign
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a
	push de                 ; [SP] = the hole's first cell
	ld a, [wFixFlag]
	and a
	jr z, .digits
	ld a, [wFixRaw + 1]
	ld b, a
	ld a, [wFixRaw + 2]
	or b
	jr nz, .minus
	ld a, [wFixN]
	and a
	jr z, .digits
	ld b, a
	ld hl, wFixFrac
.any
	ld a, [hl+]
	and a
	jr nz, .minus
	dec b
	jr nz, .any
	jr .digits
.minus
	ld a, FIX_MINUS
	call FixPut
.digits
	xor a
	ld [wFixFlag], a       ; no digit shown yet
	ld a, [wFixRaw + 1]
	ld l, a
	ld a, [wFixRaw + 2]
	ld h, a                 ; HL = the whole part
	ld bc, 10000
	call FixDigit
	ld bc, 1000
	call FixDigit
	ld bc, 100
	call FixDigit
	ld bc, 10
	call FixDigit
	ld a, l
	call FixPut
	ld a, [wFixN]
	and a
	jr z, .format
	ld b, a
	ld a, FIX_DOT
	call FixPut
	ld hl, wFixFrac         ; the whole part's last digit is shown
.fraction
	ld a, [hl+]
	call FixPut
	dec b
	jr nz, .fraction
.format
	pop de                  ; DE = the hole's first cell
	ldh a, [hTextPtr]
	sub e
	ld b, a                 ; B = the cells shown
	ld a, [wFixKind]
	cp FIX_PLUS
	jr z, .plus
	cp FIX_WIDTH
	jr z, .pad
	cp FIX_ZERO
	jr z, .pad
.out
	pop de
	ret
.plus
	ld a, [de]
	ld c, a
	ld a, [GlyphFixed + FIX_MINUS]
	cp c
	jr z, .out
	ld c, 1
	call FixShift
	ld a, [GlyphFixed + FIX_PLUSSIGN]
	ld [de], a
	jr .out
.pad
	ld a, [wFixW]
	sub b
	jr c, .out
	jr z, .out
	ld c, a                 ; C = the cells to pad
	call FixShift
	ld h, d
	ld l, e
	ld a, [wFixKind]
	cp FIX_ZERO
	ld a, [GlyphFixed + FIX_SPACE]
	jr nz, .fill
	; Zeros after the sign: a `-` moved right comes back to the first cell.
	push hl
	ld a, l
	add c
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [GlyphFixed + FIX_MINUS]
	cp [hl]
	pop hl
	jr nz, .zeros
	ld [hl+], a
.zeros
	ld a, [GlyphFixed]
.fill
	ld [hl+], a
	dec c
	jr nz, .fill
	jr .out

; The B cells at DE moved C cells on, last first, and hTextPtr with them.
; A and HL die; B, C and DE kept.
FixShift:
	push bc
	ldh a, [hTextPtr]
	ld l, a
	ldh a, [hTextPtr + 1]
	ld h, a
	push hl
	ld a, l
	add c
	ldh [hTextPtr], a
	ld a, h
	adc 0
	ldh [hTextPtr + 1], a
	pop hl                  ; HL = past the last cell
.move
	dec hl
	ld a, [hl]
	push hl
	push af
	ld a, l
	add c
	ld l, a
	adc h
	sub l
	ld h, a
	pop af
	ld [hl], a
	pop hl
	dec b
	jr nz, .move
	pop bc
	ret

; [one decimal digit] = HL ÷ BC, HL = HL mod BC; shown once a digit has
; been, or when it is not 0. A, D, E die.
FixDigit:
	ld d, 0
.sub
	ld a, l
	sub c
	ld e, a
	ld a, h
	sbc b
	jr c, .got
	ld h, a
	ld l, e
	inc d
	jr .sub
.got
	ld a, d
	and a
	jr nz, .show
	ld a, [wFixFlag]
	and a
	ret z
	xor a
.show
	push af
	ld a, 1
	ld [wFixFlag], a
	pop af
	; fall through

; A = a code (a digit, or FIX_MINUS … FIX_SPACE): its glyph at hTextPtr,
; which moves on. A dies; BC, DE and HL kept.
FixPut:
	push hl
	ld hl, GlyphFixed
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	push af
	ldh a, [hTextPtr]
	ld l, a
	ldh a, [hTextPtr + 1]
	ld h, a
	pop af
	ld [hl+], a
	ld a, l
	ldh [hTextPtr], a
	ld a, h
	ldh [hTextPtr + 1], a
	pop hl
	ret

; An integer (patterns.md Errata 320; 03 ▸ Templates ▸ Formats): the
; decimal of wFixRaw, a 32-bit value its type's width zero- or
; sign-extended, A = 1 when the type is signed, B = the format's kind
; (FIX_BARE, FIX_WIDTH, FIX_ZERO or FIX_PLUS) and C = its number. A
; negative value's magnitude is found, each of the nine places above the
; last by subtracting its power of ten until it borrows, and `-` first;
; the padding is TextFixed's (its `.format`). A, BC and HL die; DE kept.
TextInt::
	push de
	ld e, a                 ; E = signed
	ld a, b
	ld [wFixKind], a
	ld a, c
	ld [wFixW], a
	xor a
	ld [wFixFlag], a
	ld a, e
	and a
	jr z, .magnitude
	ld a, [wFixRaw + 3]
	rlca
	jr nc, .magnitude
	ld a, 1
	ld [wFixFlag], a
	ld a, [wFixRaw]
	cpl
	add 1
	ld [wFixRaw], a
	ld a, [wFixRaw + 1]
	cpl
	adc 0
	ld [wFixRaw + 1], a
	ld a, [wFixRaw + 2]
	cpl
	adc 0
	ld [wFixRaw + 2], a
	ld a, [wFixRaw + 3]
	cpl
	adc 0
	ld [wFixRaw + 3], a
.magnitude
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a
	push de                 ; [SP] = the hole's first cell
	ld a, [wFixFlag]
	and a
	jr z, .digits
	ld a, FIX_MINUS
	call FixPut
.digits
	xor a
	ld [wFixFlag], a       ; no digit shown yet
	ld a, [wFixRaw]
	ld e, a
	ld a, [wFixRaw + 1]
	ld d, a
	ld a, [wFixRaw + 2]
	ld c, a
	ld a, [wFixRaw + 3]
	ld b, a                 ; BCDE = the magnitude
	ld hl, IntPow
	ld a, 9
	ld [wIntN], a
.place
	xor a
	ld [wIntD], a
.sub
	ld a, e
	sub [hl]
	ld e, a
	inc hl
	ld a, d
	sbc [hl]
	ld d, a
	inc hl
	ld a, c
	sbc [hl]
	ld c, a
	inc hl
	ld a, b
	sbc [hl]
	ld b, a
	jr c, .under
	dec hl
	dec hl
	dec hl
	ld a, [wIntD]
	inc a
	ld [wIntD], a
	jr .sub
.under
	dec hl
	dec hl
	dec hl
	ld a, e
	add [hl]
	ld e, a
	inc hl
	ld a, d
	adc [hl]
	ld d, a
	inc hl
	ld a, c
	adc [hl]
	ld c, a
	inc hl
	ld a, b
	adc [hl]
	ld b, a
	inc hl                  ; HL = the next power
	ld a, [wIntD]
	and a
	jr nz, .show
	ld a, [wFixFlag]
	and a
	jr z, .skip
	xor a
.show
	push af
	ld a, 1
	ld [wFixFlag], a
	pop af
	call FixPut
.skip
	ld a, [wIntN]
	dec a
	ld [wIntN], a
	jp nz, .place
	ld a, e
	call FixPut
	jp TextFixed.format

; The powers of ten from 10^9 to 10, as 32-bit values, low byte first.
IntPow:
	dl 1000000000
	dl 100000000
	dl 10000000
	dl 1000000
	dl 100000
	dl 10000
	dl 1000
	dl 100
	dl 10

; wFixInt's value picking TextFixed or TextInt for what a stored text
; holds in wFixRaw: B = the format's kind, C = its number.
TextNum:
	ld a, [wFixInt]
	bit 6, a
	jp z, TextFixed
	rlca
	and 1
	jp TextInt
