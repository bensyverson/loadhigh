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
; streamer's (not built), stops the ROM at MapPastHardware. It reads the
; cell as MapCell does, but keeps the descriptor in DE as it goes, since
; the tile it queues needs its first tile and the picture's origin: two
; reads of it, and of the cell, are one. DE kept. A `cell 16` map's
; settile is MapSetTile16's (below), which the emitter calls for one.
IF DEF(QUEUE)
; The steps both settiles share: the bounds, the shadow cell, then HL = the descriptor's first
; tile, DE = the descriptor, B = cy and C = cx; \1 is the hardware map's
; cells a side (32 tiles over the cell's tiles a side), \2 the exit a
; cell off the map takes (`pop de`, `ret`), within a `jr`.
MACRO MAP_SET_SHADOW
	push de
	ldh [hMapH], a
	ldh a, [hMapX + 1]
	and a
	jr nz, \2               ; a column below 0 or past 255 is off the map
	ldh a, [hMapX]
	ld c, a                 ; C = the cell's column
	ldh a, [hMapY + 1]
	and a
	jr nz, \2               ; a row below 0 or past 255 is off the map
	ldh a, [hMapY]
	ld b, a                 ; B = its row
	ldh a, [hMapH]
	call MapDesc            ; HL = the descriptor
	ld d, h
	ld e, l                 ; DE = the descriptor
	ld a, c
	cp [hl]
	jr nc, \2               ; cx >= the map's width
	inc hl
	ld a, b
	cp [hl]
	jr nc, \2               ; cy >= its height
	inc hl
	inc hl                  ; the row table's word
	ld a, c
	cp \1
	jp nc, MapPastHardware
	ld a, b
	cp \1
	jp nc, MapPastHardware
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the row table
	ld a, b
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, b
	add l
	ld l, a
	adc h
	sub l
	ld h, a                 ; HL = the row table + 2 cy
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the row's first cell
	ld a, c
	add l
	ld l, a
	adc h
	sub l
	ld h, a                 ; HL = the cell
	ldh a, [hMapT]
	ld [hl], a              ; the shadow cell
	ld h, d
	ld l, e                 ; HL = the descriptor
	ld a, l
	add 5
	ld l, a
	adc h
	sub l
	ld h, a                 ; its first tile
ENDM

MapSetTile::
	MAP_SET_SHADOW 32, .done
	ldh a, [hMapT]
	add [hl]                ; + the map's first tile
	ldh [hMapT], a
	inc hl
	ld a, [hl+]
	ld e, a
	ld d, [hl]              ; DE = the picture's origin
	ld a, b
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl              ; 32 rows
	ld a, c
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l
	ldh a, [hMapT]
	call QAppendTile
.done
	pop de
	ret

IF DEF(SETTILE16)
; settile on a `cell 16` map: the shadow cell = the kind, then the cell's
; two tile rows, each a two-byte entry, top first, as the interpreter
; queues them (ldh-interp assets.rs ▸ queue_cell): kind k shows C + 4k
; and C + 4k + 1 at origin + 64 cy + 2 cx, C + 4k + 2 and + 3 a row
; below (C the map's first tile; MapPictureRow16). One past the hardware
; map's 16 cells a side stops the ROM at MapPastHardware. DE kept.
MapSetTile16::
	MAP_SET_SHADOW 16, MapSetTile.done
	ldh a, [hMapT]
	add a
	add a
	add [hl]                ; C + 4k
	ldh [hMapT], a
	inc hl
	ld a, [hl+]
	ld e, a
	ld d, [hl]              ; DE = the picture's origin
	ld l, b
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl              ; 64 cy: two hardware rows a cell
	ld a, c
	add a                   ; 2 cx, below 32
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l                 ; DE = the cell's top-left tile
	ldh a, [hMapT]
	ld b, a
	inc a
	ld c, a
	call QAppendPair
	ld a, e
	add 32
	ld e, a
	adc d
	sub e
	ld d, a                 ; a row below
	ldh a, [hMapT]
	add 2
	ld b, a
	inc a
	ld c, a
	call QAppendPair
	pop de
	ret
ENDC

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
