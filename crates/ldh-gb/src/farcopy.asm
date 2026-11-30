; A block copy of a banked game's constant table (patterns.md Errata 466),
; in a game that makes one only.

SECTION "farcopy.asm:@LINE@:far copy", ROM0
; FarCopy: bytes from HL in bank A to DE in work RAM, the caller's bank
; mapped again after: C of them, then 256 for each count of B past 1. The
; bank word first and the register second, both ways, as FarRead's are, so
; an interrupt anywhere in the copy restores the bank it found
; (06 ▸ Interrupts ▸ Bank-switch protocol). Interrupts stay on. Keeps
; nothing; the caller keeps DE.
FarCopy::
	push bc
	ld c, a
	ldh a, [hCurBank]
	ld b, a
	ld a, c
	ldh [hCurBank], a
	ld [rROMB0], a
	ld a, b
	pop bc
	push af
.byte
	ld a, [hl+]
	ld [de], a
	inc de
	dec c
	jr nz, .byte
	dec b
	jr nz, .byte
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
	ret
