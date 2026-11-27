; The camera streamer (05 ▸ Camera and streaming, Revision 567; leaf
; PScoJV; Revision 1368): ldh-gb embeds this in a program whose LIR keeps
; one, having defined STREAM, RING_LEN, RING_BEHIND, RING_BEHIND_PX,
; TILE_SHIFT, DUE_CAP and STREAM_MAP0 from the LIR, which the lowering
; takes from ldh-target's stream.rs, and StreamMaps, each map's last ring
; start on each axis by handle, in the map's own cells ($FF on an axis the
; map is not ringed along), and its cell side in tiles (1 or 2). It runs
; the interpreter's schedule (crates/ldh-interp/src/stream_lines.rs) step
; for step, with no landing list and no camera-speed check (a debug check
; the ROM does not make):
;
; - The ring. On each axis a scene's map is longer than the hardware map
;   along, the hardware map holds 32 of its tile lines, a whole number of
;   the map's cells: 32 cells for a `cell 8` map, 16 for a `cell 16` one,
;   from s = clamp((camera − 5 tiles) ÷ a cell, 0, length − ring cells),
;   map cell i at hardware line i × t mod 32; at the scene's start cell 0
;   on both axes, which its picture draws.
; - Due lines. Last in phase 6 (StreamStep), the ring follows the camera:
;   the cell lines it gives up leave the due list and those it gains join
;   its end in the order the camera meets them, columns before rows.
; - Catching up. Then the due lines are queued front first, each from its
;   next cell to the end of what the ring holds across it, from the map's
;   cells patched by its log, in the room the tick's other writes leave
;   (B less the backlog, the tick's charges and its header), split where
;   the room ends: a `cell 8` column as a ColumnRec a cell, each charged
;   1 + E as a one-byte entry is (patterns.md Errata 89), a row as a run,
;   two where the hardware row wraps, the last cut to the room less E. A
;   `cell 16` cell is a two-by-two block: a column is two two-byte entries
;   a cell (its two hardware rows), a row a run of two-byte pairs on each
;   of them, two runs where the hardware row wraps. The `goto`'s tick
;   that arms the cut queues every due line whole. A display-off tick
;   (power-on's first, a scene's first, a cut's body) lands the records
;   it queued so far, then writes every due line whole straight to the
;   hardware map (StreamDirect, 06 Revision 1450).
;
; wStream's bytes, by offset (ldh-ir lir::Stream):
DEF ST_MAP EQU 0        ; the shown map's handle, $FF when it is not streamed
DEF ST_TEAR EQU 1       ; the scene's `allow tear`
DEF ST_RX EQU 2         ; the ring's first cell column
DEF ST_RY EQU 3         ; and row
DEF ST_LASTX EQU 4      ; their last, $FF on an axis not ringed
DEF ST_LASTY EQU 5
DEF ST_W EQU 6          ; the map's columns, in cells
DEF ST_H EQU 7          ; and rows
DEF ST_ROOM EQU 8       ; the room left this tick
DEF ST_FREE EQU 9       ; this tick queues unbudgeted
DEF ST_HEAD EQU 10      ; the due list's first entry, a byte offset
DEF ST_COUNT EQU 11     ; its lines
DEF ST_AT EQU 12        ; the line's next cell to queue
DEF ST_END EQU 13       ; past its last held cell
DEF ST_LINE EQU 14      ; the line (a cell column or row)
DEF ST_AXIS EQU 15      ; its axis
DEF ST_K EQU 16         ; a run's bytes
DEF ST_TILE EQU 17      ; the map's first tile
DEF ST_DST EQU 18       ; a scratch word
DEF ST_AT0 EQU 20       ; the gathered run's first cell
DEF ST_CELL EQU 21      ; the map's cell side as a shift (0 or 1)
DEF ST_RING EQU 22      ; the ring's length in cells
DEF ST_DUE EQU 23       ; DUE_CAP entries of { axis, line, next cell }
DEF ST_BUF EQU ST_DUE + 3 * DUE_CAP ; the line's tiles, gathered
DEF AXIS_X EQU 0
DEF AXIS_Y EQU 1
	ASSERT RING_LEN == 32   ; StreamAddr's five doublings, `and RING_LEN - 1`

SECTION "stream.asm:@LINE@:stream", ROM0

; A scene's start, after the camera's: A = the handle of the map it
; shows ($FF for none), B its `allow tear` (0 or 1). The ring starts at
; cell 0 on both axes, nothing due. DE kept.
StreamStart:
	ld c, a
	ld a, b
	ld [wStream + ST_TEAR], a
	xor a
	ld [wStream + ST_RX], a
	ld [wStream + ST_RY], a
	ld [wStream + ST_HEAD], a
	ld [wStream + ST_COUNT], a
	ld a, c
	cp $FF
	jr z, .none
	; E = the handle, HL = StreamMaps + 3 * handle
	ld l, a
	ld h, 0
	add hl, hl              ; 2 * handle
	ld e, a
	ld d, 0
	add hl, de              ; 3 * handle
	ld de, StreamMaps
	add hl, de
	ld a, [hl+]             ; the last first cell, x
	ld [wStream + ST_LASTX], a
	ld b, a
	ld a, [hl+]             ; and y
	ld [wStream + ST_LASTY], a
	and b
	inc a
	jr z, .none             ; ringed on neither axis: not streamed
	ld a, [hl]              ; the cell side in tiles
	dec a                   ; its shift, 0 or 1
	ld [wStream + ST_CELL], a
	and a
	ld a, RING_LEN
	jr z, .ring
	srl a
.ring
	ld [wStream + ST_RING], a
	ld a, c
	ld [wStream + ST_MAP], a
	call MapDesc
	ld a, [hl+]
	ld [wStream + ST_W], a
	ld a, [hl+]
	ld [wStream + ST_H], a
	inc hl
	inc hl
	inc hl
	ld a, [hl]
	ld [wStream + ST_TILE], a ; the descriptor's first tile
	ret
.none
	ld a, $FF
	ld [wStream + ST_MAP], a
	ret

; Phase 6, after the tick's other writes: the ring follows the camera,
; then the due lines are queued in the room left. Every register dies.
StreamStep:
	ld a, [wStream + ST_MAP]
	inc a
	ret z
	ld a, [wStream + ST_LASTX]
	cp $FF
	jr z, .rows
	ld b, a
	ld hl, wCamera + 1      ; x's whole pixels
	call RingStart
	ld hl, wStream + ST_RX
	ld c, AXIS_X
	call RingFollow
.rows
	ld a, [wStream + ST_LASTY]
	cp $FF
	jr z, .room
	ld b, a
	ld hl, wCamera + 4      ; y's
	call RingStart
	ld hl, wStream + ST_RY
	ld c, AXIS_Y
	call RingFollow
.room
	ldh a, [hTickOff]       ; the display off: unbudgeted (an armed cut's tick, the
	and a                   ; LCD on, is budgeted: cut.asm lands what it leaves due)
	ld [wStream + ST_FREE], a
	jr z, .budgeted
	ld a, [wStream + ST_COUNT]
	and a
	call nz, FlushPending   ; the tick's records land first, so the lines written after
	jr .lines               ; them land last, as their queued records would
.budgeted
	ldh a, [hBacklog]       ; the backlog, the tick's charges, and its
	ld l, a                 ; header's H unless they hold it already
	ldh a, [hBacklog + 1]
	ld h, a
	ldh a, [hPendingCharge]
	ld e, a
	ldh a, [hPendingCharge + 1]
	ld d, a
	add hl, de
	ldh a, [hHdrDone]
	and a
	jr nz, .charged
	ld de, GROUP_CHARGE
	add hl, de
.charged
	ld a, h
	and a
	jr nz, .full
	ld a, DRAIN_B
	sub l
	jr nc, .put
.full
	xor a
.put
	ld [wStream + ST_ROOM], a
.lines
	ld a, [wStream + ST_COUNT]
	and a
	ret z
	call DueFront
	ld a, [hl+]
	ld [wStream + ST_AXIS], a
	ld c, a
	ld a, [hl+]
	ld [wStream + ST_LINE], a
	ld b, [hl]              ; B = its next cell
	ld a, c
	and a
	jr nz, .row
	ld a, [wStream + ST_LASTY] ; a column's cells are rows
	ld e, a
	ld a, [wStream + ST_RY]
	ld d, a
	ld a, [wStream + ST_H]
	jr .held
.row
	ld a, [wStream + ST_LASTX]
	ld e, a
	ld a, [wStream + ST_RX]
	ld d, a
	ld a, [wStream + ST_W]
.held
	inc e
	jr z, .whole            ; not ringed across: all of its cells
	ld a, [wStream + ST_RING]
	add d
	jr .ends
.whole
	ld d, 0
.ends
	ld [wStream + ST_END], a
	ld a, b
	cp d
	jr nc, .from
	ld a, d                 ; from the first cell the ring holds
.from
	ld [wStream + ST_AT], a
	ld b, a
	ld a, [wStream + ST_END]
	cp b
	jr c, .queued
	jr z, .queued           ; nothing of it held
	ld a, [wStream + ST_CELL]
	and a
	jr z, .cell8
IF DEF(STREAM16)
	call StreamGather16
	ld a, [wStream + ST_FREE]
	and a
	jr nz, .direct
	ld a, [wStream + ST_AXIS]
	and a
	jr nz, .runs16
	call StreamColumn16
	jr .queued
.runs16
	call StreamRow16
	jr .queued
ENDC
.direct
	call StreamDirect
	jr .queued
.cell8
	call StreamGather
	ld a, [wStream + ST_FREE]
	and a
	jr nz, .direct
	ld a, [wStream + ST_AXIS]
	and a
	jr nz, .runs
	call StreamColumn
	jr .queued
.runs
	call StreamRow
.queued
	ld a, [wStream + ST_END]
	ld b, a
	ld a, [wStream + ST_AT]
	cp b
	jr c, .part
	ld hl, wStream + ST_HEAD ; queued to its end: off the list
	ld a, [hl]
	add 3
	ld [hl+], a
	dec [hl]                ; ST_COUNT
	jp .lines
.part
	ld c, a                 ; the room ended in it: its next cell kept
	call DueFront
	inc hl
	inc hl
	ld [hl], c
	ret

; HL = the due list's front entry.
DueFront:
	ld a, [wStream + ST_HEAD]
	add LOW(wStream + ST_DUE)
	ld l, a
	adc HIGH(wStream + ST_DUE)
	sub l
	ld h, a
	ret

; A = the ring's first cell on an axis: HL = the camera's whole pixels
; on it (a u16, held within the map), B = the last first cell.
RingStart:
	ld c, b                 ; C = the last first cell
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld de, RING_BEHIND_PX
	ld a, l
	sub e
	ld l, a
	ld a, h
	sbc d
	ld h, a                 ; HL = the camera's pixel five tiles behind
	jr c, .zero             ; before the map's start
	ld a, [wStream + ST_CELL]
	add TILE_SHIFT
	ld b, a
.shift
	srl h
	rr l
	dec b
	jr nz, .shift
	ld a, l                 ; the camera's first cell, below 256
	cp c
	ret c
	ld a, c
	ret
.zero
	xor a
	ret

; The ring on axis C follows to first cell A from the one at HL: the
; lines it gives up leave the due list, then the lines it gains join it,
; in the order the camera meets them (ldh-target's Profile::ring_gains).
RingFollow:
	cp [hl]
	ret z
	ld b, [hl]              ; B = from
	ld [hl], a
	ld d, a                 ; D = to
	ld a, c
	ld [wStream + ST_AXIS], a
	push bc
	push de
	ld c, d
	call DueCompact
	pop de
	pop bc
	ld a, [wStream + ST_RING]
	ld [wStream + ST_K], a  ; the ring's cells
	ld a, d
	cp b
	jr c, .back
	; a move on: max(from + ring, to) to to + ring
	ld a, [wStream + ST_K]
	add b
	cp d
	jr nc, .first
	ld a, d
.first
	ld e, a
	ld a, d
	ld b, a
	ld a, [wStream + ST_K]
	add b
	ld b, a
.on
	ld a, e
	cp b
	ret nc
	call DuePush
	inc e
	jr .on
.back
	; a move back: min(from, to + ring) − 1 down to to
	ld a, [wStream + ST_K]
	add d
	cp b
	jr c, .past
	ld a, b
.past
	ld e, a
.down
	ld a, e
	cp d
	ret z
	dec e
	ld a, e
	call DuePush
	jr .down

; The due list kept to the lines of the other axis than ST_AXIS and those
; of ST_AXIS the ring from cell C holds, in order, from its start. C kept.
DueCompact:
	call DueFront
	ld de, wStream + ST_DUE
	ld a, [wStream + ST_COUNT]
	ld b, a
	xor a
	ld [wStream + ST_HEAD], a
	ld [wStream + ST_COUNT], a
	inc b
.next
	dec b
	ret z
	ld a, [wStream + ST_AXIS]
	cp [hl]
	jr nz, .keep
	inc hl
	ld a, [hl]
	dec hl
	sub c                   ; A = the line − the ring's new start
	push de
	ld e, a                 ; E = the line's place from the new start
	ld a, [wStream + ST_RING]
	cp e                    ; carry while the ring is shorter than it
	pop de
	jr c, .drop
	jr nz, .keep            ; a line still held
.drop
	inc hl                  ; past the line the ring does not hold
	inc hl
	inc hl
	jr .next
.keep
REPT 3
	ld a, [hl+]
	ld [de], a
	inc de
ENDR
	push hl
	ld hl, wStream + ST_COUNT
	inc [hl]
	pop hl
	jr .next

; Line A of axis C onto the due list's end, nothing of it queued. BC, DE
; and HL kept.
DuePush:
	push hl
	push af
	ld a, [wStream + ST_COUNT]
	ld l, a
	add a
	add l
	ld l, a
	ld a, [wStream + ST_HEAD]
	add l
	add LOW(wStream + ST_DUE)
	ld l, a
	adc HIGH(wStream + ST_DUE)
	sub l
	ld h, a
	ld [hl], c
	inc hl
	pop af
	ld [hl+], a
	ld [hl], 0
	ld hl, wStream + ST_COUNT
	inc [hl]
	pop hl
	ret

; The run's bytes: the tiles of the line's cells from ST_AT to ST_END,
; the map's kinds patched by its log, each plus the map's first tile;
; ST_AT0 = ST_AT, the run's first cell. ST_AT < ST_END. hColumnN holds
; the first tile until StreamColumn takes it for its count.
StreamGather:
	ld a, [wStream + ST_AT]
	ld [wStream + ST_AT0], a
	ld e, a
	ld a, [wStream + ST_LINE]
	ld d, a
	ld a, [wStream + ST_AXIS]
	and a
	jr z, .column
	ld b, d                 ; a row: cells along it are columns
	ld c, e
	ld e, 1                 ; one byte apart
	jr .from
.column
	ld b, e
	ld c, d
	ld a, [wStream + ST_W]
	ld e, a                 ; a map row apart
.from
IF DEF(MAP_BANKS)
	ldh a, [hCurBank]       ; the map's bank around the cells' reads
	push af                 ; (patterns.md Errata 168)
	ld a, [wStream + ST_MAP]
	call MapBankIn
ENDC
	ld a, [wStream + ST_MAP]
	call MapDesc
	inc hl
	inc hl
	inc hl                  ; the row table's word
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, b
	add l                   ; HL += 2 B, a byte at a time
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, b
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; row B's first cell
	ld a, c
	add l
	ld l, a
	adc h
	sub l
	ld h, a                 ; HL = cell (C, B)
	ld a, [wStream + ST_AT]
	ld b, a
	ld a, [wStream + ST_END]
	sub b
	ld b, a                 ; B = the cells
	ld c, e                 ; C = the step
	ld a, [wStream + ST_TILE]
	ldh [hColumnN], a       ; the first tile, added as each cell is read (Errata 92)
	ld de, wStream + ST_BUF
.kind
	ldh a, [hColumnN]
	add [hl]
	ld [de], a
	inc de
	ld a, l
	add c
	ld l, a
	jr nc, .stepped
	inc h
.stepped
	dec b
	jr nz, .kind
IF DEF(MAP_BANKS)
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
IF DEF(EDITS)
	jp StreamLog
ELSE
	ret
ENDC

IF DEF(EDITS)
; The gathered tiles patched by the streamed map's log: each entry
; logging a cell of the line from ST_AT0 to ST_END puts its kind's tile
; (plus hColumnN, the first tile) there,
; as the interpreter reads the map's cells patched by the log (ldh-interp
; edits.rs); the log holds a cell once.
StreamLog:
	ld a, [wStream + ST_MAP]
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
	ret z                   ; no log
	ld a, [hl+]
	and a
	ret z                   ; an empty one
	ld b, a
.entry
	ld a, [hl+]
	ld d, a                 ; D = the column
	ld a, [hl+]
	ld e, a                 ; E = the row
	ld a, [hl+]
	ld c, a                 ; C = the kind
	push hl
	ld a, [wStream + ST_AXIS]
	and a
	jr z, .along
	ld a, d                 ; a row's line is the row, its cells columns
	ld d, e
	ld e, a
.along
	ld a, [wStream + ST_LINE]
	cp d
	jr nz, .skip
	ld a, [wStream + ST_AT0]
	ld d, a
	ld a, e
	sub d
	ld e, a                 ; E = the cell's place in the run
	ld a, [wStream + ST_END]
	sub d
	ld d, a
	ld a, e
	cp d
	jr nc, .skip
	add LOW(wStream + ST_BUF)
	ld l, a
	adc HIGH(wStream + ST_BUF)
	sub l
	ld h, a
	ldh a, [hColumnN]
	add c
	ld [hl], a              ; its kind's tile
.skip
	pop hl
	dec b
	jr nz, .entry
	ret
ENDC

; The run's byte for cell A of the line: HL = its address.
RunByte:
	ld hl, wStream + ST_AT0
	sub [hl]
	add LOW(wStream + ST_BUF)
	ld l, a
	adc HIGH(wStream + ST_BUF)
	sub l
	ld h, a
	ret

; A column's cell in the queue (patterns.md Errata 89): a record of six
; bytes, { dw ColumnRec; db charge (1 + E), the tile; dw the destination },
; charged as a one-byte entry is (04 §7), so the drain stops before it
; where an entry would stop (StopEntry un-pops its two words).
ColumnRec:
	pop bc                  ; C = the charge, B = the tile
	ld a, e
	sub c
	jp c, StopEntry
	ld e, a
	pop hl
	ld [hl], b
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

	ASSERT LOW(STREAM_MAP0) == 0 ; a column's wrap to the ring's first row is D's
	ASSERT RING_LEN * (1 + DRAIN_E) < 256 ; a column's charges in a byte

SECTION "stream.asm:@LINE@:hram", HRAM
hColumnN: db            ; a column's records still to write; in StreamGather, the first tile

SECTION "stream.asm:@LINE@:column", ROM0

; One ColumnRec at HL, the tile from BC (then BC on), the destination DE
; (then a hardware row down, back to the ring's first past its last).
MACRO COLUMN_REC
	ld a, LOW(ColumnRec)
	ld [hl+], a
	ld a, HIGH(ColumnRec)
	ld [hl+], a
	ld a, 1 + DRAIN_E
	ld [hl+], a
	ld a, [bc]
	inc bc
	ld [hl+], a
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a
	ld a, e
	add RING_LEN
	ld e, a
	jr nc, .row\@
	inc d
	ld a, d
	cp HIGH(STREAM_MAP0) + 4
	jr nz, .row\@
	ld d, HIGH(STREAM_MAP0)
.row\@
ENDM

; Column ST_LINE's cells from row ST_AT to ST_END, as many as the room
; holds at 1 + E each (every one on an unbudgeted tick), each a ColumnRec:
; all reserved at once where the tick's room in the queue holds them, as
; S3's batched appends are, else one at a time through QReserve, which
; wraps the queue or lands it. ST_AT left at the first not queued.
StreamColumn:
	ld a, [wStream + ST_AT]
	ld b, a
	ld a, [wStream + ST_END]
	sub b
	ld c, a                 ; C = the cells left, at least 1
	ld a, [wStream + ST_FREE]
	and a
	jr nz, .all
	ld a, c
REPT DRAIN_E
	add c
ENDR
	ld b, a                 ; B = all of them charged
	ld a, [wStream + ST_ROOM]
	sub b
	jr c, .part
	ld [wStream + ST_ROOM], a
	jr .all                 ; the room holds them all
.part
	ld a, [wStream + ST_ROOM]
	ld b, 0                 ; B = the cells the room holds
.fit
	cp 1 + DRAIN_E
	jr c, .fitted
	sub 1 + DRAIN_E
	inc b
	dec c
	jr nz, .fit
.fitted
	ld [wStream + ST_ROOM], a
	ld a, b
	and a
	ret z
	jr .take
.all
	ld b, c
.take
	ld a, b
	ldh [hColumnN], a
	ld hl, wStream + ST_AT
	ld a, [hl]
	add b
	ld [hl], a              ; ST_AT past them
	sub b
	push af
	call StreamTear
	pop af
	ld b, a
	ld a, [wStream + ST_LINE]
	ld c, a
	call StreamAddr         ; DE = the first cell's place in the ring
	ld a, b
	call RunByte
	ld b, h
	ld c, l                 ; BC = its tile
	ldh a, [hColumnN]
	ld l, a
	add a
	add l
	add a
	ld l, a                 ; L = the records' bytes, 6 a cell
	ldh a, [hHdrDone]
	and a
	ld a, l
	jr nz, .headed
	add 4                   ; and the tick's header
.headed
	ld h, a
	ldh a, [hRoom]
	cp h
	jr c, .slow
	ldh a, [hColumnN]       ; the charges and records, all at once
	ld h, a
	ldh a, [hPendingCount]
	add h
	ldh [hPendingCount], a
	ld a, h
REPT DRAIN_E
	add h
ENDR
	call AddCharge          ; (1 + E) a cell
	ldh a, [hColumnN]
	ld l, a
	add a
	add l
	add a
	call QReserve           ; the room holds them: HL = the tail
.fast
	COLUMN_REC
	ldh a, [hColumnN]
	dec a
	ldh [hColumnN], a
	jr nz, .fast
	jr .tail
.slow
	ld a, 6
	call QReserve           ; HL = the tail; BC and DE kept
	COLUMN_REC
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ld a, 1 + DRAIN_E
	call AddCharge
	ldh a, [hColumnN]
	dec a
	ldh [hColumnN], a
	jr nz, .slow
	ret
.tail
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ret

; Row ST_LINE's cells from column ST_AT to ST_END, a run to each hardware
; row's end, charged its length + E: whole while the room holds it, then
; the part the room less E holds, and no more. ST_AT left at the first
; not queued.
StreamRow:
	ld a, [wStream + ST_END]
	ld b, a
	ld a, [wStream + ST_AT]
	cp b
	ret nc
	ld c, a                 ; C = the run's first cell
	and RING_LEN - 1
	ld d, a
	ld a, RING_LEN
	sub d
	ld e, a                 ; E = the cells to the hardware row's end
	ld a, b
	sub c
	cp e
	jr nc, .wrap
	ld e, a                 ; or to the line's
.wrap
	ld a, [wStream + ST_FREE]
	and a
	jr nz, .take
	ld a, [wStream + ST_ROOM]
	sub DRAIN_E
	ret c
	ret z                   ; the room holds no cell
	cp e
	jr nc, .whole
	ld e, a                 ; the part it holds, the room spent
	xor a
	ld [wStream + ST_ROOM], a
	jr StreamRun
.whole
	sub e
	ld [wStream + ST_ROOM], a
.take
	call StreamRun
	jr StreamRow

; E cells of row ST_LINE from column C (= ST_AT), one entry of the run's
; bytes; ST_AT moved past them.
StreamRun:
	ld a, e
	ld [wStream + ST_K], a
	ld a, [wStream + ST_LINE]
	ld b, a
	call StreamAddr
	call StreamTear
	ld a, [wStream + ST_AT]
	call RunByte
	ld a, [wStream + ST_K]
	ld b, a
	call QAppendEntry
	ld a, [wStream + ST_K]
	ld b, a
	ld a, [wStream + ST_AT]
	add b
	ld [wStream + ST_AT], a
	ret

; DE = the hardware cell of map cell (C, B) in the ring: column C mod 32,
; row B mod 32. BC kept; A and HL die.
StreamAddr:
	ld a, b
	and RING_LEN - 1
	ld l, a
	ld h, 0
REPT 5
	add hl, hl
ENDR
	ld a, c
	and RING_LEN - 1
	or l
	ld l, a
	ld de, STREAM_MAP0
	add hl, de
	ld d, h
	ld e, l
	ret

; A write of a scene that allows tearing opts its group in (queue.asm ▸
; TearOptIn), as each of the streamer's does on the interpreter. A and
; HL die; BC and DE kept.
StreamTear:
	ld a, [wStream + ST_TEAR]
	and a
	ret z
	jp TearOptIn

; A display-off tick's line, written straight to the hardware map, which
; the LCD being off leaves free (Revision 1450): the tiles the gather left
; in ST_BUF for cells ST_AT0 to ST_END, each at its ring cell, where its
; queued records would land them, in the same order after the tick's
; earlier records (StreamStep lands those first). A `cell 16` line takes
; two passes, its cells' top pairs, then their bottom ones (ST_BUF's two
; halves). Queued, each tile cost about four times as much, and a first
; tick's jump across the ring overran the oracle's 10-frame boundary.
; ST_AT left at ST_END. Every register dies.
StreamDirect:
	ld hl, wStream + ST_BUF
	xor a
	ld [wStream + ST_DST], a ; the pass, the cells' tile row (or column)
.pass
	ld a, [wStream + ST_CELL]
	and a
	ld a, [wStream + ST_AT0]
	jr z, .at
	add a                    ; a `cell 16` cell's first tile line
.at
	ld e, a                  ; E = the first cell's tile line along the line
	ld a, [wStream + ST_CELL]
	and a
	ld a, [wStream + ST_LINE]
	jr z, .line
	add a
.line
	ld c, a                  ; C = the line's tile line across it
	ld a, [wStream + ST_AXIS]
	and a
	ld a, [wStream + ST_DST]
	jr nz, .row
	add e                    ; a column: its cells go down the rows
	ld b, a
	jr .first
.row
	add c                    ; a row: its cells go along the columns
	ld b, a
	ld c, e
.first
	ld a, b                  ; DE = STREAM_MAP0 + 32 (B mod 32) + C mod 32
	and RING_LEN - 1
	rrca
	rrca
	rrca
	ld d, a
	and %11100000
	ld e, a
	ld a, d
	and %00000011
	add HIGH(STREAM_MAP0)
	ld d, a
	ld a, c
	and RING_LEN - 1
	or e
	ld e, a
	ld a, [wStream + ST_AT0]
	ld b, a
	ld a, [wStream + ST_END]
	sub b
	ld b, a                  ; B = the cells
	ld a, [wStream + ST_AXIS]
	add a
	ld c, a
	ld a, [wStream + ST_CELL]
	or c
	ld c, a                  ; C = bit 0 `cell 16`, bit 1 a row
.cell
	ld a, [hl+]
	ld [de], a
	bit 0, c
	jr z, .placed
	inc e                    ; the pair's second tile: its first is even, so in the row
	ld a, [hl+]
	ld [de], a
	dec e
.placed
	bit 1, c
	jr nz, .along
	call .down               ; a column's next cell: a hardware row down,
	bit 0, c
	call nz, .down           ; two for a `cell 16` one
	jr .next
.along
	ld a, e                  ; a row's next cell: a column on (two), in its row
	inc a
	bit 0, c
	jr z, .moved
	inc a
.moved
	xor e
	and RING_LEN - 1
	xor e
	ld e, a
.next
	dec b
	jr nz, .cell
	bit 0, c
	jr z, .done
	ld a, [wStream + ST_DST]
	inc a
	ld [wStream + ST_DST], a
	cp 2
	jp nz, .pass
.done
	ld a, [wStream + ST_END]
	ld [wStream + ST_AT], a
	ret
; DE a hardware row down, from the map's last row to its first.
.down
	ld a, e
	add RING_LEN
	ld e, a
	ret nc
	inc d
	ld a, d
	cp HIGH(STREAM_MAP0) + 4
	ret nz
	ld d, HIGH(STREAM_MAP0)
	ret

IF DEF(STREAM16)
; The camera streamer's `cell 16` lines: a cell is a two-by-two block of
; tiles, so its line is two hardware rows (or columns) a cell, each tile
; pair two adjacent bytes. The geometry is ldh-target's stream.rs ▸
; line_writes and line_fit, cell 16.

SECTION "stream.asm:@LINE@:cell16", ROM0

; HL = the map cell ST_AT0 of the line, C = the step along it. A, BC, DE
; and HL clobbered; C = the step out.
GatherStart:
	ld a, [wStream + ST_AT0]
	ld e, a
	ld a, [wStream + ST_LINE]
	ld d, a
	ld a, [wStream + ST_AXIS]
	and a
	jr z, .column
	ld b, d                 ; a row: cells along it are columns
	ld c, e
	ld e, 1                 ; one cell apart
	jr .from
.column
	ld b, e
	ld c, d
	ld a, [wStream + ST_W]
	ld e, a                 ; a map row apart
.from
	ld a, [wStream + ST_MAP]
	call MapDesc
	inc hl
	inc hl
	inc hl                  ; the row table's word
	ld a, [hl+]
	ld h, [hl]
	ld l, a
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
	ld h, a                 ; HL = the row table + 2 B
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; row B's first cell
	ld a, c
	add l
	ld l, a
	adc h
	sub l
	ld h, a                 ; HL = cell (C, B)
	ld c, e                 ; C = the step
	ret

; The line's tiles, a `cell 16` map's cells expanded: ST_BUF holds, for
; each of the cell's two hardware rows, the cells' two tiles each in map
; order, so a row's line is two runs and a column's cells are two bytes.
; ST_AT0 = ST_AT, the cells from ST_AT to ST_END. ST_AT < ST_END.
StreamGather16:
	ld a, [wStream + ST_AT]
	ld [wStream + ST_AT0], a
	ld b, a
	ld a, [wStream + ST_END]
	sub b
	ld [wStream + ST_DST + 1], a ; the cells
IF DEF(MAP_BANKS)
	ld a, [hCurBank]
	push af
	ld a, [wStream + ST_MAP]
	call MapBankIn
ENDC
	xor a
	ld [wStream + ST_DST], a  ; the cell's hardware row
	ld de, wStream + ST_BUF
.row
	push de
	call GatherStart
	pop de
	ld a, [wStream + ST_DST]
	add a                     ; 2 j, the tile row
	ldh [hColumnN], a
	ld a, [wStream + ST_DST + 1]
	ld b, a                   ; B = the cells
.cell
	push bc
	ldh a, [hColumnN]
	ld b, a                   ; B = 2 j
	ld a, [hl]
	add a
	add a                     ; 4 k
	add b                     ; 4 k + 2 j
	ld b, a
	ld a, [wStream + ST_TILE]
	add b                     ; the pair's first tile
	ld [de], a
	inc de
	inc a
	ld [de], a
	inc de
	pop bc
	ld a, l
	add c
	ld l, a
	jr nc, .stepped
	inc h
.stepped
	dec b
	jr nz, .cell
	ld a, [wStream + ST_DST]
	inc a
	ld [wStream + ST_DST], a
	cp 2
	jr nz, .row
IF DEF(MAP_BANKS)
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
	ret

; DE = the hardware cell of `cell 16` map cell (C, B)'s top-left in the
; ring: column 2 C mod 32, row 2 B mod 32. BC kept; A and HL die.
StreamAddr16:
	ld a, b
	add a
	and RING_LEN - 1
	ld l, a
	ld h, 0
REPT 5
	add hl, hl
ENDR
	ld a, c
	add a
	and RING_LEN - 1
	or l
	ld l, a
	ld de, STREAM_MAP0
	add hl, de
	ld d, h
	ld e, l
	ret

; DE = the hardware cell at hardware row B and column C. BC kept; A and
; HL die.
StreamAddrH:
	ld l, b
	ld h, 0
REPT 5
	add hl, hl
ENDR
	ld a, c
	or l
	ld l, a
	ld de, STREAM_MAP0
	add hl, de
	ld d, h
	ld e, l
	ret

; Column ST_LINE's `cell 16` cells from row ST_AT to ST_END, as many as
; the room holds at 2 × (2 + E) a cell (every one on an unbudgeted tick),
; each a two-byte entry on each of its two hardware rows, from the
; gathered ST_BUF, opting the group in to tearing as a `cell 8` line's
; records do (StreamTear). ST_AT left at the first not queued.
StreamColumn16:
	ld a, [wStream + ST_END]
	ld c, a
	ld a, [wStream + ST_AT]
	ld b, a
	ld a, c
	sub b
	ld b, a                 ; B = the cells left, at least 1
	ld a, [wStream + ST_FREE]
	and a
	jr nz, .take
	ld a, [wStream + ST_ROOM]
	ld c, 0
.fit
	cp 2 * (2 + DRAIN_E)
	jr c, .fitted
	sub 2 * (2 + DRAIN_E)
	inc c
	dec b
	jr z, .fitted
	jr .fit
.fitted
	ld [wStream + ST_ROOM], a
	ld b, c
.take
	ld a, b
	and a
	ret z
	ldh [hColumnN], a        ; the cells still to write
	call StreamTear
	ld a, [wStream + ST_END] ; the gathered stride, 2 (END − AT0)
	ld c, a
	ld a, [wStream + ST_AT0]
	ld b, a
	ld a, c
	sub b
	add a
	ld [wStream + ST_K], a
	ld a, LOW(wStream + ST_BUF)
	ld [wStream + ST_DST], a
	ld a, HIGH(wStream + ST_BUF)
	ld [wStream + ST_DST + 1], a
.cell
	ld a, [wStream + ST_AT]
	ld b, a
	ld a, [wStream + ST_LINE]
	ld c, a
	call StreamAddr16        ; DE = the cell's top-left
	push de
	ld a, [wStream + ST_DST]
	ld l, a
	ld a, [wStream + ST_DST + 1]
	ld h, a
	ld a, [hl+]
	ld b, a
	ld c, [hl]
	pop de
	call QAppendPair         ; its first hardware row
	ld a, e
	add RING_LEN
	ld e, a
	jr nc, .nowrap
	inc d
	ld a, d
	cp HIGH(STREAM_MAP0) + 4
	jr nz, .nowrap
	ld a, HIGH(STREAM_MAP0)
	ld d, a
.nowrap
	push de
	ld a, [wStream + ST_DST]
	ld l, a
	ld a, [wStream + ST_DST + 1]
	ld h, a
	ld a, [wStream + ST_K]
	add l
	ld l, a
	ld a, h
	adc 0
	ld h, a
	ld a, [hl+]
	ld b, a
	ld c, [hl]
	pop de
	call QAppendPair         ; its second
	ld hl, wStream + ST_AT
	inc [hl]
	ld a, [wStream + ST_DST]
	add 2
	ld [wStream + ST_DST], a
	jr nc, .nohi
	ld hl, wStream + ST_DST + 1
	inc [hl]
.nohi
	ld hl, hColumnN
	dec [hl]
	jr nz, .cell
	ret

; In B = the `cell 16` row line's cells left; out B = the cells the room
; holds, ST_ROOM reduced by their charge: two runs of 2 B + E, and E more
; a run that wraps the hardware row (ldh-target's line_fit).
FitRow16:
	ld a, [wStream + ST_FREE]
	and a
	ret nz
.try
	ld a, b
	add a
	add a                     ; 4 n
	add 2 * DRAIN_E
	ld c, a                   ; C = the charge so far
	ld a, [wStream + ST_AT]
	add a
	and RING_LEN - 1
	ld e, a                   ; E = the run's first hardware column
	ld a, b
	add a                     ; 2 n
	add e
	cp RING_LEN + 1
	jr c, .nowrap
	ld a, c
	add 2 * DRAIN_E
	ld c, a
.nowrap
	ld a, [wStream + ST_ROOM]
	cp c
	jr nc, .fits
	dec b
	jr nz, .try
	ret
.fits
	sub c
	ld [wStream + ST_ROOM], a
	ret

; Row ST_LINE's `cell 16` cells from column ST_AT to ST_END, a run of
; two-byte pairs on each of its two hardware rows: the cells the room
; holds (FitRow16), then no more, opting the group in to tearing
; (StreamTear). ST_AT left at the first not queued.
StreamRow16:
	ld a, [wStream + ST_END]
	ld c, a
	ld a, [wStream + ST_AT]
	ld b, a
	ld a, c
	sub b
	ld b, a                 ; B = the cells left
	call FitRow16            ; B = n, the room reduced
	ld a, b
	and a
	ret z
	add a
	ld [wStream + ST_K], a   ; the run's bytes, 2 n
	call StreamTear
	ld a, [wStream + ST_END]
	ld c, a
	ld a, [wStream + ST_AT0]
	ld b, a
	ld a, c
	sub b
	add a
	ld [wStream + ST_DST + 1], a ; the gathered stride, 2 (END − AT0)
	xor a
	ld [wStream + ST_DST], a ; j
.row
	ld a, [wStream + ST_LINE]
	add a
	ld b, a
	ld a, [wStream + ST_DST]
	add b
	and RING_LEN - 1
	ld b, a                  ; B = the hardware row
	ld a, [wStream + ST_AT]
	add a
	and RING_LEN - 1
	ld c, a                  ; C = the hardware column
	call StreamAddrH         ; DE = the first cell
	ld a, [wStream + ST_DST]
	and a
	ld hl, wStream + ST_BUF
	jr z, .src
	ld a, [wStream + ST_DST + 1]
	add l
	ld l, a
	ld a, h
	adc 0
	ld h, a
.src
	ld a, [wStream + ST_K]
	ld b, a                  ; B = the bytes
	ld a, c
	add b
	cp RING_LEN + 1
	jr c, .one
	ld a, RING_LEN           ; the part to the hardware row's end
	sub c
	ld b, a
	call QAppendEntry        ; HL and DE past it
	ld a, [wStream + ST_K]   ; and the rest at the row's column 0,
	sub b                    ; one hardware row back
	ld b, a
	ld a, e
	sub RING_LEN
	ld e, a
	jr nc, .rest
	dec d
.rest
	call QAppendEntry
	jr .next
.one
	call QAppendEntry
.next
	ld a, [wStream + ST_DST]
	inc a
	ld [wStream + ST_DST], a
	cp 2
	jr nz, .row
	ld a, [wStream + ST_K]
	srl a
	ld b, a
	ld a, [wStream + ST_AT]
	add b
	ld [wStream + ST_AT], a
	ret
ENDC
