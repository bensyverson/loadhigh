; A scene start's clear and map copy, four bytes a pass (ldh-gb
; scene_start.rs): 3 M-cycles a byte cleared and 7 a byte copied. B counts
; the passes, 0 for 256.

SECTION "scene_start.asm:@LINE@:clear", ROM0
; Zeroes 4 * B bytes from HL, HL left past them. A is 0 after.
ZeroQuads:
	xor a
.quad
	ld [hl+], a
	ld [hl+], a
	ld [hl+], a
	ld [hl+], a
	dec b
	jr nz, .quad
	ret

SECTION "scene_start.asm:@LINE@:copy", ROM0
; Copies 4 * B bytes from HL to DE, both left past them.
CopyQuads:
REPT 4
	ld a, [hl+]
	ld [de], a
	inc de
ENDR
	dec b
	jr nz, CopyQuads
	ret
