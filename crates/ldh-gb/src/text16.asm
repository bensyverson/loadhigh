; A `u16` text hole (patterns.md Errata 41; 03 ▸ Templates ▸ Formats):
; its digits, right-aligned in a width of cells by the font's space, a
; wider number keeping every digit, as the game font's digit glyphs at
; hTextPtr (queue.asm ▸ TextStart).

; The words are WRAM's, which ldh-lower places (ldh-ir
; lir::Kernel::Text16; patterns.md Errata 402): wTextW the width, wTextDig
; (5) the five decimal digits, most significant first. HRAM's 127 bytes
; did not hold every kernel's words, and the digits are reached through a
; pointer either way.

SECTION "text16.asm:@LINE@:u16 hole", ROM0

; BC in decimal, right-aligned in A cells. DE kept.
TextU16::
	push de
	ld [wTextW], a
	ld h, b
	ld l, c                 ; HL = the value
	ld de, wTextDig
	ld bc, 10000
	call .digit
	ld bc, 1000
	call .digit
	ld bc, 100
	call .digit
	ld bc, 10
	call .digit
	ld a, l
	ld [de], a
	ld hl, wTextDig
	ld b, 5                 ; B = the digits shown
.lead
	ld a, b
	cp 1
	jr z, .counted
	ld a, [hl]
	and a
	jr nz, .counted
	inc hl
	dec b
	jr .lead
.counted
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a
	ld a, [wTextW]
	sub b
	jr c, .digits
	jr z, .digits
	ld c, a
.pad
	ld a, GLYPH_SPACE
	ld [de], a
	inc de
	dec c
	jr nz, .pad
.digits
	push hl
	ld a, [hl]
	ld hl, GlyphDigits
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	ld [de], a
	inc de
	pop hl
	inc hl
	dec b
	jr nz, .digits
	ld a, e
	ldh [hTextPtr], a
	ld a, d
	ldh [hTextPtr + 1], a
	pop de
	ret
; [DE] = HL ÷ BC, HL = HL mod BC, DE moved on.
.digit
	push de
	ld d, 0
.sub
	ld a, l
	sub c
	ld e, a
	ld a, h
	sbc b
	jr c, .done
	ld h, a
	ld l, e
	inc d
	jr .sub
.done
	ld a, d
	pop de
	ld [de], a
	inc de
	ret
