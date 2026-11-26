; The copy that loads tiles into video memory at start-up (ldh-gb
; tilesets.rs): a declared font's glyph tiles (fonts.rs) and each
; tileset's tiles. ldh-gb appends it when either has tiles to load.

SECTION "tile_copy.asm:@LINE@:copy", ROM0
; Start-up, the LCD off (ProgramInit): BC bytes from HL to DE.
CopyTiles:
	ld a, b
	or c
	ret z
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	jr CopyTiles
