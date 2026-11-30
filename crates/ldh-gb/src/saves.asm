; `save`, `restore` and `has_save` (05 ▸ Save/SRAM, Revision 690;
; patterns.md Errata 121): the `saved` vars copied between WRAM and a slot
; of SRAM in ldh-ir's `.sav` format (sav.rs), the bytes the interpreter's
; save memory holds. SRAM is MBC5's RAM at $A000, enabled around each
; routine and disabled after; its banks are paged through $4000, and the
; cursor pages at a bank's end, so a slot past the first bank and a record
; straddling two are both read (question 771 (b); wSavBank holds the
; mapped bank). The routines may run in a bank of their own (saves.rs ▸
; `Unit::Saves`), reached through a ROM0 trampoline at each entry point:
; they page SRAM, not ROM, and their header, table and glyph table stay in
; ROM0, visible from the bank, so nothing here depends on the ROM bank.
; The header: magic and edition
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
; next table entry; wSavLeft the vars it has left, and a restoring text's
; count; wSavStride (2) the header's stride; wSavEnd (2) the slot's bytes
; left to walk; wSavLen (2) the record's bytes, and a text leaf's record
; cursor; wSavSeg (2) the segment list; wSavWr (2) the WRAM cursor;
; wSavBank the SRAM bank paged at $4000.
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
	call SavSeek            ; HL = the slot's first byte, its bank paged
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
	call SavPut
	inc de
	ld a, [de]
	call SavPut
	inc de
	ld a, [wSavLen]
	call SavPut
	ld a, [wSavLen + 1]
	call SavPut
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
IF DEF(SAV_TEXT_RECORD) || DEF(SAV_CANVASES)
	ld a, [wSavSeg]
	ld b, a
	ld a, [wSavSeg + 1]
	or b
	jr z, .whole
.segs
	call SavSegIn            ; a raw run or a text leaf, in order
	jr nc, .segs
	jr .next
ENDC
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
	call SavPut
	xor a
	call SavPut             ; tag 0
	pop bc                  ; C = the slot
	push bc
	ld a, c
	call SavSeek            ; the slot's first byte again, for the checksum
	ld bc, SAV_USED
	call SavSum             ; DE = the records' checksum
	pop bc
	xor a
	call SavPage            ; the checksums are in bank 0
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

IF DEF(SAV_TEXT_RECORD) || DEF(SAV_CANVASES)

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

ENDC                    ; SavSegIn, for a build with segments

; BC bytes from wSavWr to HL, both cursors moving (a raw segment, or a
; whole var whose record's value is its WRAM image), the SRAM cursor
; paging into the next bank at its end. A, BC die; DE is kept; HL ends
; past what was written.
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
	ld a, h
	cp $C0
	jr nz, .byte
	call SavNextBank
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
	; BC = the count, DE = the glyph numbers, [SP] the record's place. A
	; wide place's run never holds more than the capacity: a restore
	; wrote it, a stored-template copy cut it, or the showing stopped.
	pop hl                  ; the record's cursor, where the record grows
	ld a, c
	call SavPut             ; the record's count
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a     ; the record's cursor, past the count
	push bc                 ; the count, for the zero pad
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
	call SavPut
	ld a, d
	call SavPut
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a     ; the record's cursor, past the pair
	pop bc
	pop de
	dec bc
	jr .glyph
.pad
	; Zeros to the record's end: SAV_TEXT_RECORD − 1 − 2 × the count.
	pop bc
	sla c
	rl b
	inc bc
	ld de, SAV_TEXT_RECORD
	ld a, e
	sub c
	ld e, a
	ld a, d
	sbc b
	ld d, a
.zero
	ld a, d
	or e
	jr z, .moved
	xor a
	call SavPut
	dec de
	jr .zero
.moved
	; wSavWr past the leaf; HL is the record's end.
	ld a, [wSavWr]
	add 131
	ld [wSavWr], a
	ld a, [wSavWr + 1]
	adc 0
	ld [wSavWr + 1], a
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
	call SavGet             ; the record's count; a foreign one past the
	cp SAV_TEXT_CAP + 1     ; capacity reads as the capacity
	jr c, .count
	ld a, SAV_TEXT_CAP
.count
	ld [de], a
	ld [wSavLeft], a        ; the count, for the record's zero pad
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
	call SavWord            ; DE = the record's scalar, HL past it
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
	; wSavWr past the leaf, and the record's cursor past its zero pad:
	; SAV_TEXT_RECORD − 1 − 2 × the count, paging across a bank. A restore
	; reads the pad and never writes it (review rv-save F4).
	ld a, [wSavWr]
	add 131
	ld [wSavWr], a
	ld a, [wSavWr + 1]
	adc 0
	ld [wSavWr + 1], a
	pop hl                  ; the record's place, which the count replaces
	ld a, [wSavLeft]
	ld c, a
	ld b, 0
	sla c
	rl b
	inc bc
	ld de, SAV_TEXT_RECORD
	ld a, e
	sub c
	ld e, a
	ld a, d
	sbc b
	ld d, a                 ; DE = the zeros
	ld a, [wSavLen]
	ld l, a
	ld a, [wSavLen + 1]
	ld h, a                 ; HL = the record's cursor
	ld b, d
	ld c, e
	call SavSkip
	ld a, l
	ld [wSavLen], a
	ld a, h
	ld [wSavLen + 1], a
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
	call SavFind            ; HL = the slot, BC = its records
	jp c, .none
	ld a, c
	ld [wSavEnd], a
	ld a, b
	ld [wSavEnd + 1], a     ; the bytes left to walk
.record
	call SavHead            ; a record's head, or the end
	jr c, .done
	; DE = the tag, wSavLen the record's bytes
.fits
	; the value's bytes come off the slot's left too
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	call SavTakeOff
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
IF DEF(SAV_TEXT_RECORD) || DEF(SAV_CANVASES)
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
ENDC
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
	call SavSkip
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

IF DEF(SAV_TEXT_RECORD) || DEF(SAV_CANVASES)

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

ENDC                    ; no segment list without a text or a canvas

; BC bytes from HL to wSavWr, both cursors moving (a raw segment of a
; restore), the SRAM cursor paging into the next bank at its end. A, BC
; die; DE is kept; HL ends past what was read.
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
	ld a, h
	cp $C0
	jr nz, .byte
	call SavNextBank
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
; within the header's count and the save RAM, its records reaching an end
; tag within its stride, their checksum the stored one), HL = its first
; byte and BC = its records' bytes through the end tag; carry set
; otherwise. The walk is sav.rs's `used`, the cursor paging at a bank's
; end so a slot past the first bank and a record straddling two read
; (question 771 (b)).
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
	ld [wSavEnd], a         ; the stride, the bytes left to walk
	inc de
	ld a, [de]
	ld [wSavStride + 1], a
	ld [wSavEnd + 1], a
	; the slot's first byte: the header and its checksums, then its
	; stride for each slot before it
	ld h, 0
	ld l, b
	add hl, hl              ; two checksum bytes a slot, up to 510
	ld de, SAV_FIXED
	add hl, de              ; HL = the header's bytes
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
	; its end within the save RAM
	push hl
	add hl, de
	jp c, .popno
	ld a, h
	cp HIGH(SAV_RAM)
	jr c, .inside
	jp nz, .popno
	ld a, l
	cp LOW(SAV_RAM)
	jr z, .inside
	jr c, .inside
	jp .popno
.inside
	pop hl                  ; the slot's first byte, an offset
	call SavAddr            ; HL = its byte, its bank paged
.walk
	call SavHead            ; a record's head, or the end
	jr nc, .record
	or a
	jp nz, .no              ; a record past the slot
	jr .ended
.record
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	call SavTakeOff
	call SavSkip            ; past the value
	jr .walk
.ended
	; the records' bytes: the stride less what is left
	ld a, [wSavStride]
	ld e, a
	ld a, [wSavStride + 1]
	ld d, a
	call SavRemain
	ld a, e
	sub c
	ld c, a
	ld a, d
	sbc b
	ld b, a
	ld a, c
	ld [wSavLen], a
	ld a, b
	ld [wSavLen + 1], a     ; the records' bytes, for the restore
	; their checksum, from the slot's first byte
	xor a
	call SavPage            ; the checksums are in bank 0
	ld a, [wSavSlot]
	ld l, a
	ld h, 0
	add hl, hl
	ld de, SAV_SRAM + SAV_FIXED
	add hl, de
	ld a, [hl+]
	ld e, a
	ld a, [hl]
	ld d, a                 ; DE = the stored checksum
	push de
	call SavHeaderSeek      ; HL = the slot's first byte, its bank paged
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	call SavSum             ; DE = their checksum
	pop bc                  ; BC = the stored checksum
	ld a, e
	cp c
	jr nz, .no
	ld a, d
	cp b
	jr nz, .no
	; good: the slot's first byte and the records' bytes answer
	call SavHeaderSeek
	ld a, [wSavLen]
	ld c, a
	ld a, [wSavLen + 1]
	ld b, a
	and a
	ret
.popno
	pop hl
.no
	scf
	ret

; HL = the slot wSavSlot's first byte under the header's count and stride,
; from SAV_FIXED (the header, its checksums and each earlier slot), its
; bank paged. The caller has checked the header and the slot's end.
SavHeaderSeek:
	xor a
	call SavPage
	ld a, [SAV_SRAM + 5]    ; the header's slot count
	ld b, a
	ld a, [SAV_SRAM + 6]
	ld e, a
	ld a, [SAV_SRAM + 7]
	ld d, a
	ld a, [wSavSlot]
	jp SavOffset

; HL = slot A's first byte under this build's count and stride, its bank
; paged.
SavSeek:
	ld b, SAV_SLOTS
	ld de, SAV_STRIDE
	jp SavOffset

; HL = the first byte of slot A in B slots of stride DE, its bank paged:
; SAV_FIXED (the header and its checksums) then each earlier slot.
SavOffset:
	push bc
	push de
	ld c, a
	ld h, 0
	ld l, b
	add hl, hl              ; the header's checksums: two a slot, up to 510
	ld de, SAV_FIXED
	add hl, de
	pop de
	ld a, c
	or a
	jr z, .at
.times
	add hl, de
	dec a
	jr nz, .times
.at
	pop bc
	jp SavAddr

; HL = the byte at offset HL in the save RAM, its bank paged.
SavAddr:
	ld a, h
	and $E0
	swap a
	rrca                    ; the bank: the offset's bit 13 and up
	ld d, a
	ld a, h
	and $1F
	or HIGH(SAV_SRAM)
	ld h, a
	ld a, d
	ld [SAV_RAMB], a
	ld [wSavBank], a
	ret

; Map bank A at $A000.
SavPage:
	ld [SAV_RAMB], a
	ld [wSavBank], a
	ret

; Map the next bank, HL at its first byte.
SavNextBank:
	ld a, [wSavBank]
	inc a
	ld [SAV_RAMB], a
	ld [wSavBank], a
	ld hl, SAV_SRAM
	ret

; BC = the bytes left in the slot being walked.
SavRemain:
	ld a, [wSavEnd]
	ld c, a
	ld a, [wSavEnd + 1]
	ld b, a
	ret

; the slot's bytes left, wSavEnd, less BC.
SavTakeOff:
	ld a, [wSavEnd]
	sub c
	ld [wSavEnd], a
	ld a, [wSavEnd + 1]
	sbc b
	ld [wSavEnd + 1], a
	ret

; DE = the two bytes at HL, little-endian, HL moving on and the bank
; paging after each, so a word that ends a bank leaves HL at the next
; bank's first byte (review rv-save F2). A dies.
SavWord:
	ld a, [hl+]
	ld e, a
	ld a, h
	cp HIGH($C000)
	call z, SavNextBank
	ld a, [hl+]
	ld d, a
	ld a, h
	cp HIGH($C000)
	ret nz
	jp SavNextBank

; A written at HL, little-endian, HL moving on and the bank paging at its
; end. A dies.
SavPut:
	ld [hl+], a
	ld a, h
	cp HIGH($C000)
	ret nz
	jp SavNextBank

IF DEF(SAV_TEXT_RECORD)

; A = the byte at HL, HL moving on and the bank paging at its end.
SavGet:
	ld a, [hl+]
	push af
	ld a, h
	cp HIGH($C000)
	jr nz, .done
	call SavNextBank
.done
	pop af
	ret

ENDC

; BC bytes skipped from HL, the cursor moving and the bank paging at its
; end. A dies; BC, DE are kept. One crossing at most: a record's value is
; under a bank, since WRAM holds it; past the bank's end the cursor lands
; as far into the next one as it went past (review rv-save F3).
SavSkip:
	ld a, b
	or c
	ret z
	push de
	ld a, l
	add c
	ld e, a
	ld a, h
	adc b
	cp HIGH($C000)
	jr c, .inside
	sub HIGH($C000) - HIGH(SAV_SRAM)
	ld d, a
	call SavNextBank
	ld a, d
.inside
	ld h, a
	ld l, e
	pop de
	ret

; A record's 4-byte head at HL, its tag and bytes: DE = the tag, wSavLen
; the record's bytes, the head's 4 bytes off wSavEnd and HL past it. Carry
; and A=0 at the end tag, A=1 for a record past the slot (the walk is over
; either way).
SavHead:
	call SavRemain          ; BC = the bytes left
	ld a, b
	or a
	jr nz, .tag
	ld a, c
	cp 2
	jr c, .past            ; a tag's two bytes; the length's follow it
.tag
	call SavWord            ; DE = the tag
	ld bc, 2
	call SavTakeOff
	ld a, d
	or e
	jr z, .end
	push de                 ; the tag, for the caller
	call SavRemain
	ld a, b
	or a
	jr nz, .len
	ld a, c
	cp 2
	jr c, .past2
.len
	call SavWord            ; DE = the value's bytes
	ld a, e
	ld [wSavLen], a
	ld a, d
	ld [wSavLen + 1], a
	ld bc, 2
	call SavTakeOff
	call SavRemain
	ld a, [wSavLen + 1]
	cp b
	jr c, .ok
	jr nz, .past2
	ld a, [wSavLen]
	cp c
	jr c, .ok
	jr nz, .past2
.ok
	pop de                  ; the tag
	and a
	ret
.past2
	pop de
.past
	ld a, 1
	scf
	ret
.end
	xor a
	scf
	ret

; DE = the checksum of the BC bytes from HL: their sum from SAV_SEED,
; wrapping, 0 taken as 1; the cursor pages at a bank's end.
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
	ld a, h
	cp HIGH($C000)
	jr nz, .byte
	call SavNextBank
	jr .byte
.done
	ld a, d
	or e
	ret nz
	inc e
	ret

SavOn:
	ld a, $0A
	ld [SAV_RAMG], a
	xor a
	jp SavPage

SavOff:
	xor a
	ld [SAV_RAMG], a
	ret
