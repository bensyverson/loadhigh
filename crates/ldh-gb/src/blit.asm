; `blit(picture, col, row)` (04 §7; question 520 (a); patterns.md Errata
; 260): the picture's rows queued on the visible lane from cell (col, row)
; of the first hardware map, one entry a row of its width (queue.asm ▸
; QAppendEntry), a map row of 32 cells apart, as the interpreter queues
; them (ldh-interp blit.rs). A row starts on a map row, 32-aligned, so a
; row of at most 32 cells stays within its page and is one entry. Each
; picture: db width, height, then its cells' tile numbers row by row
; (ldh-gb pictures.rs). A picture a `blit` computes at run time is its
; index in the program's pictures, which BlitHandle looks up in
; PictureTable. ldh-gb appends this after the write queue's layer, and
; PicturesInit with the tiles where a `blit` names a picture with art.

SECTION "blit.asm:@LINE@:blit", ROM0

; In: HL = the picture, B = the row, C = the column. Out: A, BC and HL
; clobbered; DE kept, as TextQueue keeps it (the walk's code holds its
; record there across a statement). A picture past the map's right or
; bottom edge stops here, as the interpreter's debug check stops it.
Blit:
	push de
	ld a, [hl+]
	ld d, a                 ; D = the width
	add c
	jr c, BlitOutside
	cp 33
	jr nc, BlitOutside      ; col + width > 32
	ld a, [hl+]
	ld e, a                 ; E = the height
	add b
	jr c, BlitOutside
	cp 33
	jr nc, BlitOutside      ; row + height > 32
	push hl
	ld l, b
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl              ; 32 cells a row
	ld a, c
	add l
	ld l, a
	ld a, h
	adc HIGH($9800)
	ld h, a
	ld b, d
	ld c, e                 ; B = the width, C = the rows
	ld d, h
	ld e, l                 ; DE = the first row's first cell
	pop hl                  ; HL = the first row's cells
.row
	push bc
	call QAppendEntry       ; DE and HL past the row; B kept
	pop bc
	ld a, 32
	sub b
	add e
	ld e, a
	adc d
	sub e
	ld d, a                 ; DE = the next row's first cell
	dec c
	jr nz, .row
	pop de
	ret

; In: A = the picture's handle, its index among the program's pictures
; (ldh-lower blits.rs), B = the row, C = the column. Turns the handle into
; the picture's label through PictureTable and runs Blit; A, BC and HL
; clobbered as Blit clobbers them, DE kept. ldh-gb defines
; PICTURE_HANDLES where some `blit` computes its picture.
IF DEF(PICTURE_HANDLES)
BlitHandle:
	push de
	ld l, a
	ld h, 0
	add hl, hl              ; two bytes a label
	ld de, PictureTable
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	pop de
	jp Blit
ENDC

BlitOutside:
	ld b, b
	jr BlitOutside
