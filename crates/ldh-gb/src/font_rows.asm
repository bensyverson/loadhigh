; The copy that loads a font's glyph tiles at start-up (ldh-gb fonts.rs):
; a glyph's 8 rows are stored once, and the ink goes in both bit planes as
; the tile is written, so a glyph costs 8 bytes of ROM0, not 16.

SECTION "font_rows.asm:@LINE@:copy", ROM0
; Start-up, the LCD off (ProgramInit): BC rows from HL to DE, each written
; twice. BC is not 0.
CopyRows2bpp:
	ld a, [hl+]
	ld [de], a
	inc de
	ld [de], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, CopyRows2bpp
	ret
