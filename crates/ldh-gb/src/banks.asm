; MBC5 banking (06 ▸ Banking; patterns.md Errata 100 to 102), in a game
; past ROM0 and bank 1 only. hCurBank shadows the bank register, which
; cannot be read: main code writes it first and the register second, so
; an interrupt between the two finds the bank about to be mapped. No
; interrupt handler switches a bank or reads one (06 ▸ Interrupts ▸
; Bank-switch protocol).

DEF rROMB0 EQU $2000            ; MBC5: the switchable bank's low eight bits

SECTION "banks.asm:@LINE@:bank words", HRAM
hCurBank:: db           ; the bank mapped at $4000-$7FFF
hFar:: ds 4             ; FarRead's bytes

SECTION "banks.asm:@LINE@:far read", ROM0
; FarRead: B bytes from HL in bank A into hFar, the caller's bank mapped
; again after (Errata 101). Keeps DE, the owner's record.
FarRead::
	ld c, a
	ldh a, [hCurBank]
	push af
	ld a, c
	ldh [hCurBank], a
	ld [rROMB0], a
	ld c, LOW(hFar)
.byte
	ld a, [hl+]
	ldh [c], a
	inc c
	dec b
	jr nz, .byte
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
	ret
