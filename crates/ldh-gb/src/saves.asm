; `save`, `restore` and `has_save` (05 ▸ Save/SRAM, Revision 690;
; patterns.md Errata 121): the `saved` vars copied between WRAM and a slot
; of SRAM in ldh-ir's `.sav` format (sav.rs), the bytes the interpreter's
; save memory holds. SRAM is MBC5's RAM bank 0 at $A000, enabled around
; each routine and disabled after. The header: magic and edition
; (SaveHeader's first SAV_ID bytes), the slot count, the stride, then a
; checksum per slot; each slot a run of records (tag, length, value) and
; tag 0. saves.rs writes the constants, SaveHeader (this build's 8 header
; bytes), SaveTable (per var: dw record bytes, dw tag, dw WRAM address,
; dw segments — 0 when the record's value is the WRAM image whole) and
; each var's SaveSegs (db kind — 0 a raw run, 1 a text leaf, 2 a `saved`
; canvas's buffer, its row followed by db the canvas's handle — dw bytes,
; ended $FF). A canvas's records follow the vars' (Revision 1626), and a
; restore that finds one marks every tile of it dirty (CanvasMarkTiles). Each routine takes the slot in A and keeps DE, the owner's
; base.
;
; A text leaf's record is its glyphs' codes (question 996 (a)): a count,
; then each glyph's two bytes from SavGlyphs (the game font's, in ROM0
; when the program is banked and in bank 1 when not, which every scene's
; bank sees, entry 0 the blank and its own code), zero-padded to
; SAV_TEXT_RECORD. The leaf's WRAM image is
; a descriptor then 129 copy bytes: the glyphs descriptor (SAV_TEXT_DESC,
; number 1) with a restored run after it, or the value stored there,
; whose own descriptor SavTextIn shows into wSavText — the glyphs that
; fit, as any showing writes them — and maps; SavTextOut maps back, a
; scalar the table lacks the blank glyph 0, and writes the glyphs
; descriptor.
;
; The words are in WRAM, not HRAM: a save is rare and slow anyway, and a
; program that reaches many kernels (the music app) passed HRAM's 127
; bytes (patterns.md Errata 298). ldh-lower places them as `wSavWords`,
; and saves.rs names each byte: wSavSlot the slot; wSavTab (2) the save's
; next table entry; wSavLeft the vars it has left; wSavStride (2) the
; header's stride; wSavEnd (2) the slot's end; wSavLen (2) the record's
; bytes, and a text leaf's record cursor; wSavSeg (2) the segment list;
; wSavWr (2) the WRAM cursor.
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
	ld [wSavTab], a
	ld a, HIGH(SaveTable)
	ld [wSavTab + 1], a
	ld a, SAV_VARS
.record
	or a
	jp z, .end
	ld [wSavLeft], a
	ld a, [wSavTab]
	ld e, a
	ld a, [wSavTab + 1]
	ld d, a                 ; DE = the entry: its record's bytes, tag,
	                        ; WRAM address, segments
	ld a, [de]
	ld [wSavLen], a
	inc de
	ld a, [de]
	ld [wSavLen + 1], a
	inc de
	; the record's head: the entry's tag, then its record's bytes
	ld a, [de]
	ld [hl+], a
	inc de
	ld a, [de]
	ld [hl+], a
	inc de
	ld a, [wSavLen]
	ld [hl+], a
	ld a, [wSavLen + 1]
	ld [hl+], a
	ld a, [de]
	ld [wSavWr], a
	inc de
	ld a, [de]
	ld [wSavWr + 1], a      ; the var's WRAM image
	inc de
	ld a, [de]
	ld [wSavSeg], a
	inc de
	ld a, [de]
	ld [wSavSeg + 1], a
	inc de
	ld a, e
	ld [wSavTab], a
	ld a, d
	ld [wSavTab + 1], a
	ld a, [wSavSeg]
	ld b, a
	ld a, [wSavSeg + 1]
	or b
	jr z, .whole
.segs
	call SavSegIn            ; a raw run or a text leaf, in order
	jr nc, .segs
	jr .next
.whole
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	call SavCopyIn
.next
	ld a, [wSavLeft]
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

; One segment of a save's current var: the list at wSavSeg names a raw
; run, copied from wSavWr to HL (SavCopyIn), or a text leaf (SavTextIn),
; both cursors moving. Carry, and wSavSeg past the list, when it ends.
; A, BC die; DE is kept.
SavSegIn:
	push de
	ld a, [wSavSeg]
	ld e, a
	ld a, [wSavSeg + 1]
	ld d, a                 ; DE = the segment row
	ld a, [de]
	cp $FF
	jr z, .over
	inc de
	push af
	ld a, [de]
	ld c, a
	inc de
	ld a, [de]
	ld b, a                 ; BC = the row's bytes
	inc de
	ld a, e
	ld [wSavSeg], a
	ld a, d
	ld [wSavSeg + 1], a
	pop af
IF DEF(SAV_CANVASES)
	cp 2
	jr z, .canvas
ENDC
	or a
	jr z, .raw
IF DEF(SAV_TEXT_RECORD)
	call SavTextIn
	jr .segin
ENDC
.raw
	call SavCopyIn
.segin
	pop de
	and a                   ; carry clear: the list goes on
	ret
.over
	pop de
	scf
	ret
IF DEF(SAV_CANVASES)
.canvas
	; A canvas's buffer saves as a raw run; the handle after its row is
	; the restore's, to mark.
	ld a, [wSavSeg]
	add 1
	ld [wSavSeg], a
	ld a, [wSavSeg + 1]
	adc 0
	ld [wSavSeg + 1], a
	call SavCopyIn
	jr .segin
ENDC

; BC bytes from wSavWr to HL, both cursors moving (a raw segment, or a
; whole var whose record's value is its WRAM image). A, BC die; DE is
; kept; HL ends past what was written.
SavCopyIn:
	push de
	ld a, [wSavWr]
	ld e, a
	ld a, [wSavWr + 1]
	ld d, a
.byte
	ld a, b
	or c
	jr z, .done
	ld a, [de]
	ld [hl+], a
	inc de
	dec bc
	jr .byte
.done
	ld a, e
	ld [wSavWr], a
	ld a, d
	ld [wSavWr + 1], a
	pop de
	ret

IF DEF(SAV_TEXT_RECORD)

; A text leaf saved (question 996 (a)): its record is a count, then each
; glyph's two bytes from SavGlyphs, zero-padded to SAV_TEXT_RECORD. The
; leaf's WRAM image is a descriptor then 129 copy bytes: the glyphs
; descriptor's run is read as it lies; any other descriptor is a stored
; value, shown into wSavText — the glyphs that fit, as any showing writes
; them (textstore.asm ▸ TsFits) — and those glyphs mapped. HL = the
; record's place, moved past it; wSavWr = the leaf, moved past it. A, BC,
; DE die.
SavTextIn:
	push de
	push hl                 ; the record's place
	ld a, [wSavWr]
	ld e, a
	ld a, [wSavWr + 1]
	ld d, a                 ; DE = the leaf
	ld a, [de]
	ld l, a
	inc de
	ld a, [de]
	ld h, a                 ; HL = the descriptor's number
	inc de                  ; DE = the leaf's copy bytes
	ld a, l
	or h
	jr z, .none             ; descriptor 0: the empty text
	ld a, l
	cp LOW(SAV_TEXT_DESC)
	jr nz, .shown
	ld a, h
	cp HIGH(SAV_TEXT_DESC)
	jr nz, .shown
	; The glyphs descriptor: a restored run, its count then its glyphs.
	; A run's count never passes the capacity (a restore wrote it, a
	; showing cut it), but a foreign record's may, and reading past it
	; would write past the leaf and the record: it reads as the capacity,
	; as SavTextOut's does (review rv226 F2).
	ld a, [de]
	cp SAV_TEXT_CAP + 1
	jr c, .count
	ld a, SAV_TEXT_CAP
.count
	ld c, a
	ld b, 0
	inc de                  ; DE = the run's glyphs
	jr .map
.shown
	; The value's own descriptor: shown into the scratch, and its glyphs
	; mapped from there.
	ld a, [wSavWr]
	ld l, a
	ld a, [wSavWr + 1]
	ld h, a                 ; HL = the leaf, a text value
	ld a, LOW(wSavText)
	ldh [hTextPtr], a
	ld a, HIGH(wSavText)
	ldh [hTextPtr + 1], a
	ld a, LOW(wSavText + SAV_TEXT_BYTES)
	ld [wTextEnd], a
	ld a, HIGH(wSavText + SAV_TEXT_BYTES)
	ld [wTextEnd + 1], a
	call TextShowTop
	ldh a, [hTextPtr]
	sub LOW(wSavText)
	ld c, a
	ldh a, [hTextPtr + 1]
	sbc HIGH(wSavText)
	ld b, a                 ; BC = the glyphs that fit
	ld a, LOW(wSavText)
	ld e, a
	ld a, HIGH(wSavText)
	ld d, a                 ; DE = the shown glyphs
	jr .map
.none
	ld bc, 0
.map
	; BC = the count, DE = the glyph numbers, [SP] the record's place.
	; A wide place's run never holds more than the capacity: a restore
	; wrote it, a stored-template copy cut it, or the showing stopped.
	pop hl
	push hl                 ; the record's place, for the zero pad
	ld a, c
	ld [hl+], a             ; the record's count
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a     ; the record's cursor, past the count
.glyph
	ld a, b
	or c
	jr z, .pad
	ld a, [de]
	inc de                  ; the glyph's number
	push de
	push bc
	ld l, a
	ld h, 0
	add hl, hl
	ld de, SavGlyphs
	add hl, de              ; HL = the number's table entry
	ld a, [hl+]
	ld e, a
	ld a, [hl]
	ld d, a                 ; DE = the glyph's code
	ld a, [wSavLen]
	ld l, a
	ld a, [wSavLen + 1]
	ld h, a                 ; HL = the record's cursor
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a
	pop bc
	pop de
	dec bc
	jr .glyph
.pad
	; Zeros to the record's end, the place [SP] names plus its bytes.
	pop hl
	ld de, SAV_TEXT_RECORD
	add hl, de              ; HL = the record's end
	ld a, [wSavLen]
	ld e, a
	ld a, [wSavLen + 1]
	ld d, a                 ; DE = the record's cursor
	ld a, l
	sub e
	ld c, a
	ld a, h
	sbc d
	ld b, a                 ; BC = the end minus the cursor
	ld a, e
	ld l, a
	ld a, d
	ld h, a
	xor a
.zero
	ld a, b
	or c
	jr z, .moved
	xor a
	ld [hl+], a
	dec bc
	jr .zero
.moved
	; wSavWr past the leaf, and the record's end back to the caller.
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a     ; the record's cursor at its end
	ld a, [wSavWr]
	ld e, a
	ld a, [wSavWr + 1]
	ld d, a
	ld hl, 131
	add hl, de
	ld a, l
	ld [wSavWr], a
	ld a, h
	ld [wSavWr + 1], a
	ld a, [wSavLen]
	ld l, a
	ld a, [wSavLen + 1]
	ld h, a
	pop de
	ret

; A text leaf restored (question 996 (a)): the record's count and scalars
; map back through SavGlyphs — a scalar the table lacks the blank glyph 0
; — into the leaf's glyph numbers, the leaf's descriptor the glyphs
; descriptor's and its bytes past the count zero. HL = the record's
; place, moved past it; wSavWr = the leaf, moved past it. A, BC, DE die.
SavTextOut:
	push de
	push hl                 ; the record's place, for the move past it
	ld a, [wSavWr]
	ld e, a
	ld a, [wSavWr + 1]
	ld d, a                 ; DE = the leaf
	ld a, LOW(SAV_TEXT_DESC)
	ld [de], a
	inc de
	ld a, HIGH(SAV_TEXT_DESC)
	ld [de], a
	inc de                  ; DE = the leaf's count
	ld a, [hl+]             ; the record's count; a foreign one past the
	cp SAV_TEXT_CAP + 1     ; capacity reads as the capacity
	jr c, .count
	ld a, SAV_TEXT_CAP
.count
	ld [de], a
	ld c, a
	ld b, 0
	inc de                  ; DE = the leaf's glyphs
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a     ; the record's cursor, past the count
.glyph
	ld a, b
	or c
	jr z, .rest
	push bc
	push de
	ld a, [wSavLen]
	ld l, a
	ld a, [wSavLen + 1]
	ld h, a
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the record's scalar
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a
	; Search the table for the scalar: BC walks its entries.
	ld bc, SavGlyphs
.find
	ld a, [bc]
	cp e
	jr nz, .past
	inc bc
	ld a, [bc]
	cp d
	jr z, .found
	dec bc
.past
	inc bc
	inc bc
	ld hl, SavGlyphs + 2 * SAV_GLYPHS_N
	ld a, b
	cp h
	jr nz, .find
	ld a, c
	cp l
	jr nz, .find
	xor a                   ; a scalar the table lacks: the blank
	jr .write
.found
	dec bc                  ; BC back at the entry it matched
	ld hl, SavGlyphs
	ld a, c
	sub l
	ld l, a
	ld a, b
	sbc h
	srl a                   ; the entry's index: half of how far BC moved
	rr l
	ld a, l
.write
	pop de                  ; the leaf's glyph cursor
	ld [de], a
	inc de
	pop bc
	dec bc
	jr .glyph
.rest
	; The leaf's glyphs past the count zero, up to its run's end.
	ld a, [wSavWr]
	ld l, a
	ld a, [wSavWr + 1]
	ld h, a
	ld bc, 131
	add hl, bc              ; HL = the leaf's end
.zero
	ld a, e
	cp l
	jr nz, .zbyte
	ld a, d
	cp h
	jr z, .leafdone
.zbyte
	xor a
	ld [de], a
	inc de
	jr .zero
.leafdone
	; wSavWr past the leaf, and the record's end back to the caller.
	ld a, [wSavWr]
	ld e, a
	ld a, [wSavWr + 1]
	ld d, a
	ld hl, 131
	add hl, de
	ld a, l
	ld [wSavWr], a
	ld a, h
	ld [wSavWr + 1], a
	pop hl
	ld de, SAV_TEXT_RECORD
	add hl, de
	pop de
	ret

ENDC

; has_save: A = 1 when the slot holds a good save, else 0.
HasSaveSlot::
	push de
	ld [wSavSlot], a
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
; var — a raw run, or its segments', a text leaf's codes mapped back —
; unknown ones skipped, to the end tag or a record past the slot; A = 1,
; or 0 and nothing written for a slot with no good save.
RestoreSlot::
	push de
	ld [wSavSlot], a
	call SavOn
	call SavFind            ; HL = the slot, BC = its stride
	jp c, .none
	push hl
	add hl, bc
	ld a, l
	ld [wSavEnd], a
	ld a, h
	ld [wSavEnd + 1], a
	pop hl
.record
	call SavLeft            ; BC = the bytes left
	ld a, b
	or a
	jr nz, .whole
	ld a, c
	cp 4
	jp c, .done             ; no room for a record's head
.whole
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the tag
	or e
	jp z, .done
	ld a, [hl+]
	ld [wSavLen], a
	ld a, [hl+]
	ld [wSavLen + 1], a     ; the record's bytes
	call SavLeft
	ld a, [wSavLen + 1]
	cp b
	jr c, .fits
	jr nz, .done            ; the value runs past the slot
	ld a, [wSavLen]
	cp c
	jr z, .fits
	jr nc, .done
.fits
	; SaveTable's rows: the record's bytes, the tag, the WRAM address,
	; the segments.
	push hl
	ld hl, SaveTable
	ld b, SAV_VARS
.find
	ld a, b
	or a
	jr z, .skip
	ld a, [wSavLen]
	cp [hl]
	inc hl
	jr nz, .past1
	ld a, [wSavLen + 1]
	cp [hl]
	inc hl
	jr nz, .past2
	ld a, e
	cp [hl]
	inc hl
	jr nz, .past3
	ld a, d
	cp [hl]
	inc hl
	jr nz, .past4
	; The row matches: its WRAM address, then its segments.
	ld a, [hl+]
	ld [wSavWr], a
	ld a, [hl+]
	ld [wSavWr + 1], a
	ld a, [hl+]
	ld [wSavSeg], a
	ld a, [hl+]
	ld [wSavSeg + 1], a
	ld a, [wSavSeg]
	ld b, a
	ld a, [wSavSeg + 1]
	or b
	jr z, .copy
	; Its segments, in order.
	pop hl
.rsegs
	call SavSegOut
	jr nc, .rsegs
	jp .record
.copy
	pop hl
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	call SavCopyOut
	jp .record
.past1
	inc hl
.past2
	inc hl
.past3
	inc hl
.past4
	inc hl
	inc hl
	inc hl
	inc hl
	dec b
	jr .find
.skip
	pop hl
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	add hl, bc
	jp .record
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

; One segment of a restore's current var: the list at wSavSeg names a raw
; run, copied from HL to wSavWr (SavCopyOut), or a text leaf (SavTextOut),
; both cursors moving. Carry, and wSavSeg past the list, when it ends. A,
; BC die; DE is kept.
SavSegOut:
	push de
	ld a, [wSavSeg]
	ld e, a
	ld a, [wSavSeg + 1]
	ld d, a                 ; DE = the segment row
	ld a, [de]
	cp $FF
	jr z, .over
	inc de
	push af
	ld a, [de]
	ld c, a
	inc de
	ld a, [de]
	ld b, a                 ; BC = the row's bytes
	inc de
	ld a, e
	ld [wSavSeg], a
	ld a, d
	ld [wSavSeg + 1], a
	pop af
IF DEF(SAV_CANVASES)
	cp 2
	jr z, .canvas
ENDC
	or a
	jr z, .raw
IF DEF(SAV_TEXT_RECORD)
	call SavTextOut
	jr .segout
ENDC
.raw
	call SavCopyOut
.segout
	pop de
	and a                   ; carry clear: the list goes on
	ret
.over
	pop de
	scf
	ret
IF DEF(SAV_CANVASES)
.canvas
	; A canvas's buffer restores as a raw run, then every tile of the
	; canvas whose handle follows the row is marked dirty (05 ▸ Save/SRAM),
	; with no start's wait: the trickle lands them from this tick.
	call SavCopyOut
	push hl                 ; the record's cursor
	ld a, [wSavSeg]
	ld e, a
	ld a, [wSavSeg + 1]
	ld d, a
	ld a, [de]
	inc de
	push af
	ld a, e
	ld [wSavSeg], a
	ld a, d
	ld [wSavSeg + 1], a
	pop af
	call CanvasMarkTiles
	pop hl
	jr .segout
ENDC

; BC bytes from HL to wSavWr, both cursors moving (a raw segment of a
; restore). A, BC die; DE is kept; HL ends past what was read.
SavCopyOut:
	push de
	ld a, [wSavWr]
	ld e, a
	ld a, [wSavWr + 1]
	ld d, a
.byte
	ld a, b
	or c
	jr z, .done
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	jr .byte
.done
	ld a, e
	ld [wSavWr], a
	ld a, d
	ld [wSavWr + 1], a
	pop de
	ret

; The slot wSavSlot under the header's own layout: carry clear
; when it holds a good save (this format's magic and edition, the slot
; within the header's count and $A000-$BFFF, its records reaching an end
; tag within its stride, their checksum the stored one), HL = its first
; byte and BC = its records' bytes through the end tag; carry set
; otherwise. The walk is sav.rs's `used`.
SavFind:
	ld a, [wSavSlot]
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
	ld [wSavStride], a
	inc de
	ld a, [de]
	ld [wSavStride + 1], a
	ld l, b
	ld h, 0
	add hl, hl
	ld de, SAV_SRAM + SAV_FIXED
	add hl, de              ; HL = the first slot
	ld a, [wSavStride]
	ld e, a
	ld a, [wSavStride + 1]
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
	ld [wSavEnd], a
	ld a, h
	ld [wSavEnd + 1], a    ; the stride's end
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
	ld [wSavStride], a
	ld a, b
	ld [wSavStride + 1], a ; the checked bytes, for the restore's walk
	ld a, [wSavSlot]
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
	ld a, [wSavStride]
	ld c, a
	ld a, [wSavStride + 1]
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

; BC = wSavEnd − HL.
SavLeft:
	ld a, [wSavEnd]
	sub l
	ld c, a
	ld a, [wSavEnd + 1]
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
