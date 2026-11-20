; Declared fixed fonts (04 §7 ▸ Fonts in text; ldh-gb fonts.rs): each
; font's glyph tiles loaded at their glyph numbers, and the remap that puts
; a declared font's numbers in place of the game font's digits and signs
; a hole routine wrote. ldh-gb appends it after the write queue's layer
; (hTextPtr) when the program draws in a declared font.

SECTION "fonts.asm:@LINE@:copy", ROM0
; Start-up, the LCD off (ProgramInit): BC bytes from HL to DE.
FontCopy:
	ld a, b
	or c
	ret z
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	jr FontCopy

SECTION "fonts.asm:@LINE@:remap", ROM0
; In: HL the text buffer's start, DE a remap table (db n, then n pairs of
; db from, to). Each byte from HL up to hTextPtr that is some pair's from
; becomes its to; no declared font's number is a game font's, so a
; literal's glyphs are never touched.
TextRemap:
	ldh a, [hTextPtr]
	cp l
	jr nz, .byte
	ldh a, [hTextPtr + 1]
	cp h
	ret z
.byte
	push de
	ld a, [de]
	ld b, a
	inc de
.find
	ld a, [de]
	cp [hl]
	jr z, .hit
	inc de
	inc de
	dec b
	jr nz, .find
	jr .next
.hit
	inc de
	ld a, [de]
	ld [hl], a
.next
	pop de
	inc hl
	jr TextRemap
