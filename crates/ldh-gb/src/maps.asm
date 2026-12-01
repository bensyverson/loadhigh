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

IF DEF(MAP_BANKS)
; In a banked game (question 753 (a); patterns.md Errata 168) a map's
; rows and cells are in the bank MapBanks names by its handle, so each
; routine reading them is entered through MAP_IN_BANK: the caller's bank
; pushed, the map's switched in, the routine's body (\1) called with A
; the handle, then the caller's bank mapped again as Errata 100's
; trampoline maps it, A and the flags kept. C and HL clobbered.
MACRO MAP_IN_BANK
	ld c, a
	ldh a, [hCurBank]
	push af
	ld a, c
	call MapBankIn
	ld a, c
	call \1
	pop hl                  ; H = the caller's bank; the flags kept
	ld c, a
	ld a, h
	ldh [hCurBank], a
	ld [rROMB0], a
	ld a, c
	ret
ENDM

; Map A's bank switched in, hCurBank first and the register second, as a
; scene start maps its bank. BC and DE kept; HL clobbered.
MapBankIn::
	add LOW(MapBanks)
	ld l, a
	adc HIGH(MapBanks)
	sub l
	ld h, a
	ld a, [hl]
	ldh [hCurBank], a
	ld [rROMB0], a
	ret
ENDC

; props_at(A, hMapX, hMapY): A = the cell's flag byte. A column off the map
; is MAP_OFF_COLUMN (`solid`'s bit); a row off it, the column in range, 0.
; DE kept.
MapPropsAt::
IF DEF(EDITS)
; With `edits` maps, MapCell's read and MapPatch's scan are one routine
; (patterns.md Errata 90): the descriptor is found once, and the log is
; scanned only when it holds a cell. B, C and HL clobbered.
IF DEF(MAP_BANKS)
	MAP_IN_BANK MapPropsIn
MapPropsIn:
ENDC
	add a
	add LOW(MapTable)
	ld l, a
	adc HIGH(MapTable)
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the descriptor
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
	push de
	inc hl
	ld b, [hl]              ; B = the flag table's page
	inc hl
	ld e, l
	ld d, h                 ; DE = the descriptor's row table word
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
	ld c, [hl]              ; C = the ROM's kind
	ld a, e
	add 6
	ld l, a
	adc d
	sub l
	ld h, a                 ; the log's word, 6 bytes on
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	or h
	jr z, .flags            ; no log
	ld a, [hl+]
	and a
	jr z, .flags            ; an empty one
	ld d, a                 ; D = its cells
.scan
	ldh a, [hMapX]
	cp [hl]
	inc hl
	jr nz, .row
	ldh a, [hMapY]
	cp [hl]
	inc hl
	jr nz, .kind
	ld c, [hl]              ; logged: its kind
	jr .flags
.row
	inc hl
.kind
	inc hl
	dec d
	jr nz, .scan
.flags
	pop de
	ld l, c
	ld h, b
	ld a, [hl]
	ret
.outx
	ld a, MAP_OFF_COLUMN
	ret
.outy
	xor a
	ret
ELSE
	call MapCell
	ret c
	ld l, a
	ld h, b
	ld a, [hl]
	ret
ENDC

; tile_at(A, hMapX, hMapY): A = the cell's tile kind; a cell off the map
; is a precondition this does not check (05). DE kept.
MapTileAt::
IF DEF(EDITS)
	ldh [hMapH], a
	call MapCell
	jp MapPatch
ELSE
	call MapCell
	ret
ENDC

IF DEF(EDITS)
; `edits N` maps (04 §7 ▸ Logic-readable maps; 05 ▸ Camera and streaming,
; Revision 563 (c), and the map read's Revision 570): a program with one
; gives every descriptor three more bytes, { db N; dw the log }, the log 0
; for a map with none; a log is a count byte, then N entries of { db
; column, row, kind } in the order their cells were first logged, in WRAM
; outside every scene's memory, so it outlives its scene. A read is the
; ROM cell patched by a scan of the log (04 §7); the interpreter's twin is
; ldh-interp edits.rs.

; A = map hMapH's cell (hMapX, hMapY) as its log has it, given A, the ROM
; cell's kind: the kind of the entry logging that cell, else A. B and DE
; kept.
MapPatch:
	push bc
	ld c, a                 ; C = the ROM's kind
	ldh a, [hMapH]
	call MapDesc
	ld a, l
	add 9
	ld l, a
	adc h
	sub l
	ld h, a                 ; the log's word
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	or h
	jr z, .done             ; no log
	ld a, [hl+]
	and a
	jr z, .done             ; an empty one
	ld b, a
.scan
	ldh a, [hMapX]
	cp [hl]
	inc hl
	jr nz, .row
	ldh a, [hMapY]
	cp [hl]
	inc hl
	jr nz, .kind
	ld c, [hl]              ; logged: its kind
	jr .done
.row
	inc hl
.kind
	inc hl
	dec b
	jr nz, .scan
.done
	ld a, c
	pop bc
	ret

; settile(A, hMapX, hMapY, hMapT) on an `edits` map: the cell logged (one
; already logged takes its new kind in place), then queued where the
; scene shows the map (MapEditQueue). A cell off the map does nothing, as
; MapSetTile's does; a new cell past N, D-MAP-EDITS-OVERFLOW on the
; interpreter, a debug check the ROM does not make, is dropped: neither
; logged nor queued. A map with no log, which the interpreter stops,
; stops the ROM at MapNoLog. The lowering refuses an `edits` map past the
; hardware map (the camera streamer's), so a cell in the map is in it.
; DE kept.
MapSetTileEdits::
	push de
	ldh [hMapH], a
	ldh a, [hMapX + 1]
	and a
	jr nz, .done            ; a column below 0 or past 255 is off the map
	ldh a, [hMapX]
	ld c, a                 ; C = the cell's column
	ldh a, [hMapY + 1]
	and a
	jr nz, .done
	ldh a, [hMapY]
	ld b, a                 ; B = its row
	ldh a, [hMapH]
	call MapDesc
	ld a, c
	cp [hl]
	jr nc, .done            ; cx >= the map's width
	inc hl
	ld a, b
	cp [hl]
	jr nc, .done            ; cy >= its height
	ld a, l
	add 7
	ld l, a
	adc h
	sub l
	ld h, a                 ; the descriptor's N
	ld a, [hl+]
	ld e, a                 ; E = N
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the log
	or h
	jp z, MapNoLog
	ld a, [hl]              ; its count
	cp e
	push af                 ; carry: room for a new cell
	ld d, a
	push hl
	inc hl
	inc d
.scan
	dec d
	jr z, .new
	ld a, c
	cp [hl]
	inc hl
	jr nz, .row
	ld a, b
	cp [hl]
	inc hl
	jr nz, .kind
	ldh a, [hMapT]
	ld [hl], a              ; logged already: its new kind in place
	pop hl
	pop af
	jr .queue
.row
	inc hl
.kind
	inc hl
	jr .scan
.new
	pop de                  ; DE = the log
	pop af
	jr nc, .done            ; past N: dropped
	ld a, c
	ld [hl+], a
	ld a, b
	ld [hl+], a
	ldh a, [hMapT]
	ld [hl], a
	ld a, [de]
	inc a
	ld [de], a
.queue
IF DEF(QUEUE)
	call MapEditQueue
ENDC
.done
	pop de
	ret

; clear_edits(A): map A's log emptied, then, where the scene shows the
; map, each cell it held queued back to the ROM's kind, in the order the
; cells were first logged. A map with no log stops the ROM at MapNoLog.
; DE kept.
MapClearEdits::
	push de
	ldh [hMapH], a
	call MapDesc
	ld a, l
	add 9
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the log
	or h
	jp z, MapNoLog
	ld a, [hl]
	and a
	jr z, .done
	ld b, a                 ; B = the cells logged
	xor a
	ld [hl+], a             ; the log emptied
IF DEF(QUEUE)
	ldh [hMapX + 1], a
	ldh [hMapY + 1], a
.cell
	ld a, [hl+]
	ldh [hMapX], a
	ld a, [hl+]
	ldh [hMapY], a
	inc hl
	push bc
	push hl
	ldh a, [hMapH]
	call MapCell            ; A = the ROM's kind
	ldh [hMapT], a
	ldh a, [hMapY]
	ld b, a
	ldh a, [hMapX]
	ld c, a
	call MapEditQueue
	pop hl
	pop bc
	dec b
	jr nz, .cell
ENDC
.done
	pop de
	ret

IF DEF(QUEUE)
; Where the scene shows map hMapH (wMapShown), the tile of kind hMapT
; queued on the visible lane at cell (C, B)'s place in the picture
; (origin + 32 B + C), as MapSetTile queues it; elsewhere nothing
; (question 80 (3)). On a map the camera streamer holds as a ring
; (stream.asm), only while the ring holds the cell, at its ring cell
; (column C mod 32, row B mod 32), as the interpreter's queue_cell
; queues it; a cell the ring does not hold is drawn from the log when its
; line comes in. A, BC, DE and HL clobbered.
MapEditQueue:
IF DEF(MAP_HIDE)
	ld a, [wMapHidden]
	and a
	ret nz                  ; no map is shown: nothing queued
ENDC
	ld a, [wMapShown]
	ld e, a
	ldh a, [hMapH]
	cp e
	ret nz
IF DEF(STREAM)
	ld a, [wStream + ST_MAP]
	cp e
	jr nz, .flat
	ld a, [wStream + ST_LASTX]
	inc a
	jr z, .rows             ; not ringed on x: every column held
	ld a, [wStream + ST_RX]
	ld d, a
	ld a, c
	sub d
	cp RING_LEN
	ret nc
.rows
	ld a, [wStream + ST_LASTY]
	inc a
	jr z, .held
	ld a, [wStream + ST_RY]
	ld d, a
	ld a, b
	sub d
	cp RING_LEN
	ret nc
.held
	ld a, c
	and RING_LEN - 1
	ld c, a
	ld a, b
	and RING_LEN - 1
	ld b, a
.flat
	ldh a, [hMapH]
ENDC
	call MapDesc
IF DEF(EDITS16)
	ld a, l
	add 11
	ld e, a
	adc h
	sub e
	ld d, a
	ld a, [de]              ; the cell's tiles a side
	cp 2
	jr z, MapEditQueue16
ENDC
	ld a, l
	add 5
	ld l, a
	adc h
	sub l
	ld h, a                 ; the first tile
	ldh a, [hMapT]
	add [hl]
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
	jp QAppendTile

IF DEF(EDITS16)
; MapEditQueue's `cell 16` map: HL = the descriptor, C the cell's column
; and B its row, which the hardware map holds whole (no ring). The cell's
; four tiles queued as MapSetTile16 queues them: kind k shows C + 4k to
; + 3, at origin + 64 row + 2 column and a row below.
MapEditQueue16:
	ld a, l
	add 5
	ld l, a
	adc h
	sub l
	ld h, a                 ; the first tile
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
	add hl, hl              ; 64 rows: two hardware rows a cell
	ld a, c
	add a                   ; 2 columns
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l                 ; DE = the cell's top-left tile
	jp MapQueue16
ENDC
ENDC

; Map A's log opened for a scene start's picture: hMapH = A, hMapT = the
; map's first tile, DE = the picture's origin, HL = the log's first entry
; and B = its cells; or Z set where it holds none.
MapEditsOpen:
	ldh [hMapH], a
	call MapDesc
	ld a, l
	add 5
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ldh [hMapT], a          ; the first tile
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the picture's origin
	inc hl                  ; past N
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the log
	or h
	ret z
	ld a, [hl+]
	and a
	ret z
	ld b, a
	ret

; With the display off, map A's logged cells written over its picture
; (MapPictureRow's), as the interpreter's scene start draws the map's
; cells patched by the log (ldh-interp edits.rs ▸ restore); with the
; camera streamer, only the cells in the hardware map's 32 columns and
; rows, the ring's lines at the scene's start.
MapPictureEdits::
	call MapEditsOpen
	ret z
.cell
	push bc
	push de
	ld a, [hl+]
	ld c, a                 ; the column
	ld a, [hl+]
IF DEF(STREAM)
	ld b, a
	or c
	and -RING_LEN           ; a column or row past the ring's first
	ld a, b
	jr nz, .skip
ENDC
	push hl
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
	ld e, l                 ; DE = the cell's tile
	pop hl
	ldh a, [hMapT]
	add [hl]
	inc hl
	ld [de], a
IF DEF(STREAM)
.next
ENDC
	pop de
	pop bc
	dec b
	jr nz, .cell
	ret
IF DEF(STREAM)
.skip
	inc hl                  ; past its kind
	jr .next
ENDC

IF DEF(EDITS16)
; MapPictureEdits for a `cell 16` map, which the hardware map holds
; whole: each logged cell's four tiles, kind k showing C + 4k to + 3.
MapPictureEdits16::
	call MapEditsOpen
	ret z
.cell
	push bc
	push de
	ld a, [hl+]
	ld c, a                 ; the column
	ld a, [hl+]
	push hl
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl              ; 64 rows
	ld a, c
	add a                   ; 2 columns
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l                 ; DE = the cell's top-left tile
	pop hl
	ldh a, [hMapT]
	ld b, a
	ld a, [hl+]             ; its kind
	add a
	add a
	add b                   ; C + 4k
	ld [de], a
	inc a
	inc de
	ld [de], a
	inc a
	ld c, a
	ld a, e
	add 31
	ld e, a
	adc d
	sub e
	ld d, a                 ; a row below, a column back
	ld a, c
	ld [de], a
	inc a
	inc de
	ld [de], a
	pop de
	pop bc
	dec b
	jr nz, .cell
	ret
ENDC

MapNoLog:
	ld b, b
	jr MapNoLog
ENDC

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
IF DEF(MAP_HIDE)
	ld a, [wMapHidden]
	and a
	jp nz, \2               ; no map is shown: nothing queued
ENDC
ENDM

MapSetTile::
IF DEF(MAP_BANKS)
	MAP_IN_BANK MapSetTileIn
MapSetTileIn:
ENDC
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
IF DEF(MAP_BANKS)
	MAP_IN_BANK MapSetTile16In
MapSetTile16In:
	MAP_SET_SHADOW 16, MapSetTileIn.done
ELSE
	MAP_SET_SHADOW 16, MapSetTile.done
ENDC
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
	call MapQueue16
	pop de
	ret
ENDC

IF DEF(SETTILE16) || DEF(EDITS16) || DEF(RINGRAM16)
; A `cell 16` cell's two tile rows queued, each a two-byte entry, top
; first: hMapT = its top-left tile (C + 4k), DE = the hardware map address
; of that tile. DE clobbered.
MapQueue16:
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
	jp QAppendPair
ENDC

IF DEF(RINGRAM)
; settile on a `ram` map the camera streams as a ring (question 80 (4)):
; the shadow cell = the kind, as MapSetTile writes it but at any cell of
; the map, then the cell queued where the ring holds it (MapRingQueue),
; as the interpreter's queue_cell queues it. The scene shows the map: the
; lowering refuses a `settile` from a scene that does not (ldh-lower
; run_scenes.rs ▸ ram_map_reach). DE kept.
MapSetTileRing::
IF DEF(MAP_BANKS)
	MAP_IN_BANK MapSetTileRingIn
MapSetTileRingIn:
ENDC
	MAP_SET_SHADOW 255, .done
	call MapRingQueue
.done
	pop de
	ret

; The tile of kind hMapT queued at map cell (C, B) of the streamed map
; hMapH where the ring holds it, at the cell's ring cell (column C mod the
; ring's cells, row B mod them; a `cell 16` cell is its two tile rows,
; MapQueue16); nothing where it does not. On an axis the map is not ringed
; along every cell is held, at its own index (the mask changes nothing).
; Everything clobbered.
MapRingQueue:
	ld a, [wStream + ST_RING]
	ld d, a
	ld a, [wStream + ST_LASTX]
	inc a
	jr z, .rows
	ld a, [wStream + ST_RX]
	ld e, a
	ld a, c
	sub e
	cp d
	ret nc                  ; the ring does not hold the column
.rows
	ld a, [wStream + ST_LASTY]
	inc a
	jr z, .held
	ld a, [wStream + ST_RY]
	ld e, a
	ld a, b
	sub e
	cp d
	ret nc
.held
	dec d                   ; the ring's cells are a power of two
	ld a, c
	and d
	ld c, a
	ld a, b
	and d
	ld b, a                 ; the ring cell
	ldh a, [hMapH]
	call MapDesc
	ld a, l
	add 5
	ld l, a
	adc h
	sub l
	ld h, a                 ; the first tile
IF DEF(RINGRAM16)
	ld a, [wStream + ST_CELL]
	and a
	jr nz, .wide
ENDC
	ldh a, [hMapT]
	add [hl]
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
	jp QAppendTile
IF DEF(RINGRAM16)
.wide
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
	add hl, hl              ; 64 rows: two hardware rows a cell
	ld a, c
	add a                   ; 2 columns
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l
	jp MapQueue16
ENDC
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
IF DEF(MAP_BANKS)
	MAP_IN_BANK MapCellIn
MapCellIn:
ENDC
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
