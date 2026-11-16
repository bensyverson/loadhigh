; Maps as logic reads them and the picture a scene's start draws
; (patterns.md Errata 20; 05 ▸ std.platformer ▸ The one map read; 04 §7 ▸
; Scene start), ported from spike S7's rt7.inc ▸ PropsAt. A map value is
; its handle, an index of MapTable (maps.rs), each entry a descriptor
; { db width, height, HIGH(flag table); dw row table; db first tile; dw
; the picture's origin in the hardware map }, the row table each
; row's first cell: in the ROM's cells, or a `ram` map's shadow. The flag
; table, one byte per tile kind (bit i the program's tile property i), is
; on a page of its own. S7 took its arguments in hT0-hT3; LIR's
; temporaries live there, so these take theirs in hMapX and hMapY.

SECTION "maps.asm:@LINE@:map words", HRAM
hMapX:: ds 2            ; the cell's column, an i16
hMapY:: ds 2            ; its row, an i16
hPicture:: db           ; a scene start's picture is still to draw
hMapT:: db              ; settile's kind, then the tile it queues
hMapH:: db              ; settile's map handle

SECTION "maps.asm:@LINE@:map reads", ROM0

; props_at(A, hMapX, hMapY): A = the cell's flag byte. A column off the map
; is MAP_OFF_COLUMN (`solid`'s bit); a row off it, the column in range, 0.
; DE kept.
MapPropsAt::
	call MapCell
	ret c
	ld l, a
	ld h, b
	ld a, [hl]
	ret

; tile_at(A, hMapX, hMapY): A = the cell's tile kind; a cell off the map
; is a precondition this does not check (05). DE kept.
MapTileAt::
	call MapCell
	ret

; settile(A, hMapX, hMapY, hMapT) on a `ram` map a scene shows (K10;
; patterns.md Errata 23): the shadow cell = the kind, then one byte, the
; kind's tile, queued on the visible lane at the cell's place in the
; picture (origin + 32 cy + cx). A cell off the map, which the
; interpreter's bounds check stops, does nothing; one past the hardware
; map's 32 columns or rows, which the interpreter stops as the camera
; streamer's (not built), stops the ROM at MapPastHardware. DE kept.
IF DEF(QUEUE)
MapSetTile::
	push de
	ldh [hMapH], a
	call MapCell
	jr c, .done
	ldh a, [hMapX]          ; on the map, so hMapX + 1 and hMapY + 1 are 0
	cp 32
	jr nc, MapPastHardware
	ldh a, [hMapY]
	cp 32
	jr nc, MapPastHardware
	ldh a, [hMapT]
	ld [hl], a              ; the shadow cell
	ldh a, [hMapH]
	call MapDesc
	ld a, l
	add 5
	ld l, a
	adc h
	sub l
	ld h, a
	ldh a, [hMapT]
	add [hl]                ; + the map's first tile
	ldh [hMapT], a
	inc hl
	ld e, [hl]
	inc hl
	ld d, [hl]              ; the picture's origin
	ldh a, [hMapY]
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ldh a, [hMapX]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l
	ld hl, hMapT
	ld b, 1
	call QAppendEntry
.done
	pop de
	ret

MapPastHardware:
	ld b, b
	jr MapPastHardware
ENDC

; HL = map A's descriptor.
MapDesc:
	add a
	add LOW(MapTable)
	ld l, a
	adc HIGH(MapTable)
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ret

; Map A's cell (hMapX, hMapY): carry clear, A its tile kind and B its flag
; table's page; or carry set and A the off-map flag byte. DE kept.
MapCell:
	call MapDesc
	ldh a, [hMapX + 1]
	and a
	jr nz, .outx            ; cx < 0 or cx >= 256
	ldh a, [hMapX]
	cp [hl]
	jr nc, .outx            ; cx >= width
	inc hl
	ldh a, [hMapY + 1]
	and a
	jr nz, .outy
	ldh a, [hMapY]
	cp [hl]
	jr nc, .outy
	inc hl
	ld b, [hl]              ; the flag table's page
	inc hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; the row table
	ldh a, [hMapY]
	ld c, a
	add l                   ; HL += 2 cy, a byte at a time
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, c
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; the row's first cell
	ldh a, [hMapX]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]              ; the tile kind
	and a                   ; carry clear
	ret
.outx
	ld a, MAP_OFF_COLUMN
	scf
	ret
.outy
	xor a
	scf
	ret

; One row of a scene's picture, with the display off: B cells from HL to
; the hardware map at DE, each tile kind plus C, the map's first tile.
MapPictureRow::
	ld a, [hl+]
	add c
	ld [de], a
	inc de
	dec b
	jr nz, MapPictureRow
	ret

; One tile row of a `cell 16` map's row in a scene's picture, with the
; display off (patterns.md Errata 36): B cells from HL to the hardware map
; at DE, each two tiles, kind k showing C + 4k and C + 4k + 1 (C the map's
; first tile, plus 2 for the bottom row).
MapPictureRow16::
	ld a, [hl+]
	add a
	add a
	add c
	ld [de], a
	inc de
	inc a
	ld [de], a
	inc de
	dec b
	jr nz, MapPictureRow16
	ret
