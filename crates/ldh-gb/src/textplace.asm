; A text whose column or row is known only when it runs (04 §7; question
; 451; patterns.md Errata 282): its cell's address from the column and
; the row, then queue.asm's TextQueue. The checks are the interpreter's
; debug checks (ldh-interp draw.rs ▸ queue_text, fixed_rows_shown), each a
; stop here: the row is one of the map rows the layer shows, the column
; is on the map, and the glyphs, run on from the last column into the next
; row as their bytes do, end within the last row the layer shows (a
; background shows the map's 32 rows, a fixed layer the rows its window
; shows from the map's first, so its rows' cells are one run).
;
; ldh-gb text.rs ▸ text calls these after the pieces are in wTextBuf,
; which is where `center` reads how many glyphs the holes wrote.

SECTION "textplace.asm:@LINE@:text place", ROM0

; `center` (question 451): column (width - glyphs) / 2, or 0 when the
; glyphs are wider, on the background. In: B = the row, C = the screen's
; width in cells, H = the map's base address, high byte. Out: A, BC and HL
; clobbered; DE kept, as TextQueue keeps it.
TextQueueCenter:
	push de
	ldh a, [hTextPtr]
	sub LOW(wTextBuf)
	ld d, a                 ; D = the glyphs
	ld a, c
	sub d
	jr nc, .column
	xor a
.column
	srl a
	ld c, a                 ; C = the column
	ld l, 0
	ld de, 32               ; no first row, 32 rows
	jr TextPlace

; In: B = the row, C = the column, H = the map's base address, high byte,
; L = the first screen row its rows show, A = how many rows it shows. Out:
; A, BC and HL clobbered; DE kept.
TextQueueAt:
	push de
	ld d, l
	ld e, a
	ld l, 0
TextPlace:
	push hl                 ; the map's base
	ld a, b
	sub d
	jr c, TextOutside       ; above the first row shown
	cp e
	jr nc, TextOutside      ; below the last
	ld b, a                 ; B = the map row
	ld a, c
	cp 32
	jr nc, TextOutside      ; off the map's right edge
	ld a, e                 ; DE = the cells the rows hold, 32 a row
	rrca
	rrca
	rrca
	ld d, a
	and $E0
	ld e, a
	ld a, d
	and 7
	ld d, a
	ld a, b                 ; HL = the cell's offset, 32 * row + column
	rrca
	rrca
	rrca
	ld h, a
	and $E0
	or c
	ld l, a
	ld a, h
	and 3
	ld h, a
	push hl
	ldh a, [hTextPtr]
	sub LOW(wTextBuf)
	ld c, a                 ; C = the glyphs
	ld b, 0
	add hl, bc              ; the offset one past the last glyph
	ld a, e
	sub l
	ld a, d
	sbc h
	jr c, TextOutside       ; past the rows' last cell
	pop bc
	pop hl
	add hl, bc
	ld b, h
	ld c, l                 ; BC = the cell's address
	pop de
	jp TextQueue

TextOutside:
	ld b, b
	jr TextOutside
