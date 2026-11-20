; `save`, `restore` and `has_save` (05 ▸ Save/SRAM, Revision 690;
; patterns.md Errata 121): the `saved` vars copied between WRAM and a slot
; of SRAM in ldh-ir's `.sav` format (sav.rs), the bytes the interpreter's
; save memory holds. SRAM is MBC5's RAM bank 0 at $A000, enabled around
; each routine and disabled after. The header: magic and edition
; (SaveHeader's first SAV_ID bytes), the slot count, the stride, then a
; checksum per slot; each slot a run of records (tag, length, value) and
; tag 0. saves.rs writes the constants, SaveHeader (this build's 8 header
; bytes) and SaveTable (per var: dw tag, dw bytes, dw WRAM address).
; Each routine takes the slot in A and keeps DE, the owner's base.
;
; A slot's checksum covers its records through the end tag (SAV_USED bytes
; for this build's records), which may fall short of its stride under
; `game { save_slots: N }`; a reader finds them by walking the records.
; A save writes in sav.rs's order (Image::writes; review rv165 F4), so a
; save cut off anywhere leaves each slot its old save, the new one or none:
; a header started over has its checksums zeroed before its own bytes, and
; the slot's checksum is zeroed before its records and written after them.
;
; Interrupts stay on (review rv165 F6, not taken): no handler writes the
; MBC's RAM registers or reads SRAM, and a `di` across a save of many bytes
; would hold the VBlank handler past its window, so its drain would write
; VRAM outside VBlank and its sound step land in another tick.

DEF SAV_RAMG EQU $0000          ; MBC5's RAM enable: $0A on, $00 off
DEF SAV_RAMB EQU $4000          ; its RAM bank
DEF SAV_SRAM EQU $A000

SECTION "saves.asm:@LINE@:save words", HRAM
hSavSlot:: db                   ; the slot
hSavTab:: ds 2                  ; save: the table entry next
hSavLeft:: db                   ; save: the vars left
hSavStride:: ds 2               ; restore: the header's stride
hSavEnd:: ds 2                  ; restore: the slot's end
hSavLen:: ds 2                  ; restore: the record's length

SECTION "saves.asm:@LINE@:saves", ROM0

; save: the records into the slot, the header started over first when it
; is not this build's (every checksum 0, no slot saved); a slot past the
; count is left alone.
SaveSlot::
	cp SAV_SLOTS
	ret nc
	push de
	ld c, a
	call SavOn
	ld hl, SaveHeader
	ld de, SAV_SRAM
	ld b, SAV_FIXED
.same
	ld a, [de]
	cp [hl]
	jr nz, .fresh
	inc hl
	inc de
	dec b
	jr nz, .same
	jr .slot
.fresh
	ld hl, SAV_SRAM + SAV_FIXED
	ld b, SAV_SLOTS
	xor a
.unsaved
	ld [hl+], a             ; every checksum 0 before the header names them
	ld [hl+], a
	dec b
	jr nz, .unsaved
	ld hl, SaveHeader
	ld de, SAV_SRAM
	ld b, SAV_FIXED
.header
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .header
.slot
	ld b, 0
	ld hl, SAV_SRAM + SAV_FIXED
	add hl, bc
	add hl, bc
	xor a
	ld [hl+], a             ; the slot's checksum 0 before its records
	ld [hl], a
	push bc                 ; C = the slot
	ld a, c
	ld hl, SAV_BASE
	ld de, SAV_STRIDE
	call SavAt
	push hl                 ; the slot's first byte
	ld a, LOW(SaveTable)
	ldh [hSavTab], a
	ld a, HIGH(SaveTable)
	ldh [hSavTab + 1], a
	ld a, SAV_VARS
.record
	or a
	jr z, .end
	ldh [hSavLeft], a
	ldh a, [hSavTab]
	ld e, a
	ldh a, [hSavTab + 1]
	ld d, a                 ; DE = the entry
	ld b, 4
.head
	ld a, [de]              ; its tag and length, as the record's head
	ld [hl+], a
	inc de
	dec b
	jr nz, .head
	dec de
	ld a, [de]
	ld b, a
	dec de
	ld a, [de]
	ld c, a                 ; BC = the length
	inc de
	inc de
	ld a, [de]
	inc de
	push af                 ; the address's low byte
	ld a, [de]
	inc de
	push af                 ; its high byte
	ld a, e
	ldh [hSavTab], a
	ld a, d
	ldh [hSavTab + 1], a
	pop af
	ld d, a
	pop af
	ld e, a                 ; DE = the var's WRAM bytes
.value
	ld a, b
	or c
	jr z, .next
	ld a, [de]
	ld [hl+], a
	inc de
	dec bc
	jr .value
.next
	ldh a, [hSavLeft]
	dec a
	jr .record
.end
	xor a
	ld [hl+], a
	ld [hl+], a             ; tag 0
	pop hl
	ld bc, SAV_USED
	call SavSum             ; DE = the records' checksum
	pop bc
	ld b, 0
	ld hl, SAV_SRAM + SAV_FIXED
	add hl, bc
	add hl, bc
	ld a, e
	ld [hl+], a
	ld [hl], d
	call SavOff
	pop de
	ret

; has_save: A = 1 when the slot holds a good save, else 0.
HasSaveSlot::
	push de
	ldh [hSavSlot], a
	call SavOn
	call SavFind
	ld a, 0
	jr c, .off
	inc a
.off
	ld b, a
	call SavOff
	ld a, b
	pop de
	ret

; restore: each record whose tag and length SaveTable names copied to its
; var, unknown ones skipped, to the end tag or a record past the slot;
; A = 1, or 0 and nothing written for a slot with no good save.
RestoreSlot::
	push de
	ldh [hSavSlot], a
	call SavOn
	call SavFind            ; HL = the slot, BC = its stride
	jr c, .none
	push hl
	add hl, bc
	ld a, l
	ldh [hSavEnd], a
	ld a, h
	ldh [hSavEnd + 1], a
	pop hl
.record
	call SavLeft            ; BC = the bytes left
	ld a, b
	or a
	jr nz, .whole
	ld a, c
	cp 4
	jr c, .done             ; no room for a record's head
.whole
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the tag
	or e
	jr z, .done
	ld a, [hl+]
	ldh [hSavLen], a
	ld a, [hl+]
	ldh [hSavLen + 1], a
	call SavLeft
	ldh a, [hSavLen + 1]
	cp b
	jr c, .fits
	jr nz, .done            ; the value runs past the slot
	ldh a, [hSavLen]
	cp c
	jr z, .fits
	jr nc, .done
.fits
	push hl                 ; the value
	ld hl, SaveTable
	ld b, SAV_VARS
.find
	ld a, b
	or a
	jr z, .skip
	ld a, [hl+]
	cp e
	jr nz, .past1
	ld a, [hl+]
	cp d
	jr nz, .past2
	ldh a, [hSavLen]
	cp [hl]
	inc hl
	jr nz, .past3
	ldh a, [hSavLen + 1]
	cp [hl]
	inc hl
	jr nz, .past4
	ld a, [hl+]
	ld e, a
	ld d, [hl]              ; DE = the var's WRAM bytes
	pop hl
	ldh a, [hSavLen]
	ld c, a
	ldh a, [hSavLen + 1]
	ld b, a
.value
	ld a, b
	or c
	jr z, .record
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	jr .value
.past1
	inc hl
.past2
	inc hl
.past3
	inc hl
.past4
	inc hl
	inc hl
	dec b
	jr .find
.skip
	pop hl
	ldh a, [hSavLen]
	ld c, a
	ldh a, [hSavLen + 1]
	ld b, a
	add hl, bc
	jr .record
.done
	call SavOff
	ld a, 1
	pop de
	ret
.none
	call SavOff
	xor a
	pop de
	ret

; The slot hSavSlot under the header's own layout: carry clear
; when it holds a good save (this format's magic and edition, the slot
; within the header's count and $A000-$BFFF, its records reaching an end
; tag within its stride, their checksum the stored one), HL = its first
; byte and BC = its records' bytes through the end tag; carry set
; otherwise. The walk is sav.rs's `used`.
SavFind:
	ldh a, [hSavSlot]
	ld c, a
	ld hl, SaveHeader
	ld de, SAV_SRAM
	ld b, SAV_ID
.id
	ld a, [de]
	cp [hl]
	jp nz, .no
	inc hl
	inc de
	dec b
	jr nz, .id
	ld a, [de]
	ld b, a                 ; B = the header's slot count
	ld a, c
	cp b
	jp nc, .no
	inc de
	ld a, [de]
	ldh [hSavStride], a
	inc de
	ld a, [de]
	ldh [hSavStride + 1], a
	ld l, b
	ld h, 0
	add hl, hl
	ld de, SAV_SRAM + SAV_FIXED
	add hl, de              ; HL = the first slot
	ldh a, [hSavStride]
	ld e, a
	ldh a, [hSavStride + 1]
	ld d, a
	ld a, c
	or a
	jr z, .at
.times
	add hl, de
	jp c, .no
	dec a
	jr nz, .times
.at
	push hl
	add hl, de              ; the slot's end, at most $C000
	jp c, .pop
	ld a, h
	cp HIGH(SAV_SRAM + SAV_BANK)
	jr c, .inside
	jp nz, .pop
	ld a, l
	or a
	jp nz, .pop
.inside
	pop hl
	push hl
	add hl, de
	ld a, l
	ldh [hSavEnd], a
	ld a, h
	ldh [hSavEnd + 1], a    ; the stride's end
	pop hl
	push hl
.walk
	call SavLeft            ; BC = the bytes left
	ld a, b
	or a
	jr nz, .tag
	ld a, c
	cp 2
	jr c, .pop              ; no room for a tag
.tag
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	or e
	jr z, .ended
	call SavLeft
	ld a, b
	or a
	jr nz, .length
	ld a, c
	cp 2
	jr c, .pop              ; no room for a length
.length
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	add hl, de              ; past the value
	jr c, .pop
	call SavLeft
	bit 7, b
	jr nz, .pop             ; the value runs past the stride
	jr .walk
.ended
	pop de
	push de                 ; the slot's first byte
	ld a, l
	sub e
	ld c, a
	ld a, h
	sbc d
	ld b, a                 ; BC = the records through the end tag
	ld h, d
	ld l, e
	push bc
	call SavSum             ; DE = their checksum
	pop bc
	ld a, c
	ldh [hSavStride], a
	ld a, b
	ldh [hSavStride + 1], a ; the checked bytes, for the restore's walk
	ldh a, [hSavSlot]
	ld l, a
	ld h, 0
	add hl, hl
	ld bc, SAV_SRAM + SAV_FIXED
	add hl, bc
	ld a, [hl+]
	cp e
	jr nz, .pop
	ld a, [hl]
	cp d
	jr nz, .pop
	pop hl
	ldh a, [hSavStride]
	ld c, a
	ldh a, [hSavStride + 1]
	ld b, a
	and a
	ret
.pop
	pop hl
.no
	scf
	ret

; HL = HL + A × DE.
SavAt:
	or a
	ret z
.add
	add hl, de
	dec a
	jr nz, .add
	ret

; DE = the checksum of the BC bytes from HL: their sum from SAV_SEED,
; wrapping, 0 taken as 1.
SavSum:
	ld de, SAV_SEED
.byte
	ld a, b
	or c
	jr z, .done
	ld a, [hl+]
	add e
	ld e, a
	jr nc, .carried
	inc d
.carried
	dec bc
	jr .byte
.done
	ld a, d
	or e
	ret nz
	inc e
	ret

; BC = hSavEnd − HL.
SavLeft:
	ldh a, [hSavEnd]
	sub l
	ld c, a
	ldh a, [hSavEnd + 1]
	sbc h
	ld b, a
	ret

SavOn:
	ld a, $0A
	ld [SAV_RAMG], a
	xor a
	ld [SAV_RAMB], a
	ret

SavOff:
	xor a
	ld [SAV_RAMG], a
	ret
