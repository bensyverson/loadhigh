; `await menu targets arr` (04 §9, question 596; leaf FNLNGa): the menu's
; descriptor (textwait.asm ▸ MD_*) built in work RAM when it opens, as
; ldh-interp menu.rs ▸ targets reads the entries then: an item for each
; entry whose `hp` is above 0, its `name` shown (TextShowTop, its holes
; read now), the down ones left out. The site's code (targets.rs) calls
; TgOpen, then TgItem for each living entry in index order, then
; TgFinish, and steps the block as any menu's descriptor.
;
; A site's ROM descriptor: dw its block, then TG_TEMPLATE bytes copied to
; the block's head (the menu descriptor with no items, then the scratch
; below), then the fields from TG_COUNT. Item k's write and cursor cell:
; down the screen, places[k]; across it, places[0] for item 0, each
; later item's cell its names' cells (and a mark and a space each) on.
; A line keeps to TARGET_LIT bytes (lir::TARGET_LIT): TextShowTop shows
; a name's pieces while they fit 128 glyphs from the line's first, and
; drops whole a piece that would pass them (textstore.asm ▸ TsFits).
; Down the screen, an item past the last place is not built (TG_COUNT).
DEF TG_TEMPLATE EQU 28 ; lir::Targets::HEAD
DEF TG_COUNT EQU 30     ; the most items built (lir::Targets::shown)
DEF TG_FLAGS EQU 31     ; bit 0 across, 1 box rows written whole
DEF TG_COL EQU 32       ; the items' column in a whole row
DEF TG_MARK EQU 33      ; dw ▶'s literal, 0 with a `cursor NAME`
DEF TG_BLANK EQU 35     ; dw a blank glyph's literal
DEF TG_PLACES EQU 37    ; dw write, dw cell, an item down, one across

; The block's scratch, after the menu descriptor's 15 bytes.
DEF TB_DESC EQU 15      ; dw the ROM descriptor
DEF TB_INDEXES EQU 17   ; dw each item's entry index
DEF TB_LITS EQU 19      ; dw the literals, TARGET_LIT bytes each
DEF TB_LINE EQU 21      ; dw the line being written
DEF TB_AT EQU 23        ; dw where its next item goes
DEF TB_OFF EQU 25       ; db across: the next item's cells past item 0's
DEF TB_MARKG EQU 26     ; db the cursor item's first glyph
DEF TB_BLANKG EQU 27    ; db a blank glyph
DEF TARGET_LIT EQU 131
DEF TG_BOX_COLS EQU 20

SECTION "targets.asm:@LINE@:targets", ROM0

; HL = a site's ROM descriptor: DE = its block, its head set.
TgOpen:
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	ld b, d
	ld c, e
	ld a, TG_TEMPLATE
.copy
	push af
	ld a, [hl+]
	ld [bc], a
	inc bc
	pop af
	dec a
	jr nz, .copy
	ld a, TG_BLANK
	call TgD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	inc hl
	ld b, [hl]
	ld a, TG_MARK
	call TgD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	or h
	ld c, b
	jr z, .marked
	inc hl
	ld c, [hl]
.marked
	ld a, TB_MARKG
	call TgB
	ld [hl], c
	inc hl
	ld [hl], b
	ret

; A = an offset: HL = the block (DE) + A. A dies.
TgB:
	add e
	ld l, a
	ld a, d
	adc 0
	ld h, a
	ret

; A = an offset: HL = the ROM descriptor + A. BC, DE kept.
TgD:
	push af
	ld a, TB_DESC
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	pop af
	add l
	ld l, a
	ret nc
	inc h
	ret

; HL += C, B times (B at least 1). A dies; BC, DE kept.
TgTimes:
	push bc
	ld a, b
	ld b, 0
.add
	add hl, bc
	dec a
	jr nz, .add
	pop bc
	ret

; A = a block offset holding a table's address, C = an index, B = an
; entry's bytes: HL = the entry. A dies; BC, DE kept.
TgRow:
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	jr TgTimes

; One living entry, the k-th item (k the descriptor's n so far): A = its
; index in the array, HL = its name's text value. A, BC, HL die; DE kept.
TgItem:
	push hl
	ld b, a
	ld a, MD_N
	call TgB
	ld c, [hl]
	ld a, TG_COUNT
	call TgD
	ld a, c
	cp [hl]
	jr c, .room
	pop hl
	ret
.room
	push bc
	ld b, 1
	ld a, TB_INDEXES
	call TgRow
	pop af
	ld [hl], a
	ld a, MD_ENABLED
	call TgRow
	ld [hl], 1
	ld a, TG_FLAGS
	call TgD
	ld a, [hl]
	bit 0, a
	jr nz, .across
	ld b, TARGET_LIT
	ld a, TB_LITS
	call TgRow
	call TgLine
	ld a, MD_N
	call TgB
	ld c, [hl]
	ld b, 4
	ld a, TG_PLACES
	call TgD
	call TgTimes
	push hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call TgWrite
	pop hl
	inc hl
	inc hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call TgCell
	pop hl
	call TgName
	call TgLen
	jr .counted
.across
	bit 1, a
	jr z, .runs
	ld a, c
	and a
	jr nz, .later
	ld a, TB_LITS
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call TgLine
	ld a, TG_PLACES
	call TgD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call TgWrite
.later
	ld a, TG_PLACES + 2
	call TgD
	call TgOffCell
	call TgCell
	pop hl
	call TgName
	call TgLen
	call TgSpace
	jr .counted
.runs
	ld b, TARGET_LIT
	ld a, TB_LITS
	call TgRow
	call TgLine
	ld a, TG_PLACES + 2
	call TgD
	call TgOffCell
	push hl
	call TgWrite
	pop hl
	call TgCell
	pop hl
	call TgName
	call TgLen
	call TgSpace
	ld a, TB_LINE
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	inc [hl]                ; its space, which TgFinish takes off the last
.counted
	ld a, MD_N
	call TgB
	inc [hl]
	ret

; HL = a literal: the line being written; a whole row's first 20 cells
; blank, and its items from TG_COL. A, BC, HL die.
TgLine:
	ld b, h
	ld c, l
	ld a, TB_LINE
	call TgB
	ld [hl], c
	inc hl
	ld [hl], b
	inc bc
	ld a, TG_FLAGS
	call TgD
	bit 1, [hl]
	jr z, .at
	ld a, TB_BLANKG
	call TgB
	ld a, [hl]
	ld h, b
	ld l, c
	push bc
	ld b, TG_BOX_COLS
.fill
	ld [hl+], a
	dec b
	jr nz, .fill
	pop bc
	ld a, TG_COL
	call TgD
	ld a, [hl]
	add c
	ld c, a
	jr nc, .at
	inc b
.at
	ld a, TB_AT
	call TgB
	ld [hl], c
	inc hl
	ld [hl], b
	ret

; HL = a write's first cell: the k-th write, of the line at TB_LINE; the
; writes counted to k + 1. A, BC, HL die.
TgWrite:
	push hl
	ld a, MD_N
	call TgB
	ld c, [hl]
	ld b, 4
	ld a, MD_WRITES
	call TgRow
	pop bc
	ld [hl], c
	inc hl
	ld [hl], b
	inc hl
	push hl
	ld a, TB_LINE
	call TgB
	ld a, [hl+]
	ld b, [hl]
	pop hl
	ld [hl+], a
	ld [hl], b
	ld a, MD_N
	call TgB
	ld a, [hl]
	inc a
	ld b, a
	ld a, MD_NW
	call TgB
	ld [hl], b
	ret

; HL = a cell: the k-th item's cursor cell. A, BC, HL die.
TgCell:
	push hl
	ld a, MD_N
	call TgB
	ld c, [hl]
	ld b, 2
	ld a, MD_CELLS
	call TgRow
	pop bc
	ld [hl], c
	inc hl
	ld [hl], b
	ret

; HL = a cell word: HL = that cell + TB_OFF. A, BC die.
TgOffCell:
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	push hl
	ld a, TB_OFF
	call TgB
	ld c, [hl]
	ld b, 0
	pop hl
	add hl, bc
	ret

; HL = the name's text value: the item's first glyph (▶ on item 0, which
; the cursor starts on) at TB_AT, the name shown after it. Out: HL = the
; cell past its last glyph. A, BC die.
TgName:
	push hl
	ld a, MD_N
	call TgB
	ld a, [hl]
	and a
	ld a, TB_MARKG
	jr z, .glyph
	ld a, TB_BLANKG
.glyph
	call TgB
	ld b, [hl]
	ld a, TB_AT
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld [hl], b
	inc hl
	ld a, l
	ldh [hTextPtr], a
	ld a, h
	ldh [hTextPtr + 1], a
	ld a, TB_LINE
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld bc, 1 + 128
	add hl, bc
	ld a, l
	ld [wTextEnd], a
	ld a, h
	ld [wTextEnd + 1], a
	pop hl
	call TextShowTop
	ldh a, [hTextPtr]
	ld l, a
	ldh a, [hTextPtr + 1]
	ld h, a
	ret

; HL = the cell past the item's last glyph: the line's length, at least
; 20 in a whole row. A, BC die; HL kept.
TgLen:
	push hl
	call .len
	pop hl
	ret
.len
	push hl
	ld a, TB_LINE
	call TgB
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	pop bc
	ld a, c
	sub l
	dec a
	ld c, a
	push hl
	ld a, TG_FLAGS
	call TgD
	bit 1, [hl]
	pop hl
	jr z, .put
	ld a, c
	cp TG_BOX_COLS
	jr nc, .put
	ld c, TG_BOX_COLS
.put
	ld [hl], c
	ret

; HL = the cell past an across item's last glyph: a space there, the
; next item from past it, TB_OFF on by this item's cells. A, BC, HL die.
TgSpace:
	push hl
	ld a, TB_BLANKG
	call TgB
	ld b, [hl]
	pop hl
	ld [hl], b
	inc hl
	ld b, h
	ld c, l
	ld a, TB_AT
	call TgB
	ld a, c
	sub [hl]
	ld [hl], c
	inc hl
	ld [hl], b
	ld b, a
	ld a, TB_OFF
	call TgB
	ld a, [hl]
	add b
	ld [hl], a
	ret

; The menu starts on item 0 when it has one; an across menu's own writes
; leave their last item's space off. A, BC, HL die.
TgFinish:
	ld a, MD_N
	call TgB
	ld a, [hl]
	and a
	ret z
	ld c, a
	inc hl
	ld [hl], 0
	ld a, TG_FLAGS
	call TgD
	ld a, [hl]
	and %11
	cp %01
	ret nz
	dec c
	ld b, TARGET_LIT
	ld a, TB_LITS
	call TgRow
	dec [hl]
	ret
