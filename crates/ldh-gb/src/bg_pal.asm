; 04 §7 ▸ The background's palette on the ROM (leaf JyB5G2): `bg.pal =
; NAME` stores the palette's BGP byte in wBgPal (Op::BgPal), which each
; scene start sets to the identity, $E4, and ShadowsPublish writes to BGP
; with the tick's frame. ldh-gb embeds this, and defines BGPAL, only in a
; program that sets `bg.pal`. With a fade the frame's BGP is wBgPal's
; shades through the fade's palette, hPal (fade.asm), composed into wBgp
; as the tick publishes (queue.asm ▸ Publish), so a fade shifts the
; palette the program set, as the interpreter's frame does (frame.rs);
; OBP0 keeps hPal itself.

IF DEF(FADE)
SECTION "bg_pal.asm:@LINE@:compose", ROM0
; wBgp = hPal ∘ wBgPal: for each index i, wBgPal's shade s for it, then
; hPal's shade for s. A, BC and DE die.
BgPalCompose:
	ld a, [wBgPal]
	ld c, a
	ld b, 4
	ld e, 0
.field                  ; index 3 first, so each lands below the last
	rlc c
	rlc c
	ld a, c
	and 3
	ld d, a
	inc d
	ldh a, [hPal]
.take                   ; hPal's field d − 1 into bits 0 and 1
	dec d
	jr z, .took
	rrca
	rrca
	jr .take
.took
	and 3
	ld d, a
	ld a, e
	add a
	add a
	or d
	ld e, a
	dec b
	jr nz, .field
	ld [wBgp], a
	ret
ENDC
