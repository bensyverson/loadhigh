; Canvases on the ROM (04 §7 ▸ Canvases; 06 ▸ Memory layout ▸ Canvases),
; the interpreter's canvas.rs as the cartridge runs it. ldh-gb embeds this,
; and defines CANVASES, in a program with a canvas; canvases.rs writes each
; canvas's descriptor (CanvasDesc_<i>, listed by handle in CanvasDescs) and
; each scene's list of the canvases it names (CanvasScene_<s>, listed by
; scene id in CanvasScenes: db the count, then each handle in declaration
; order).
;
; A buffer is 16 bytes a tile in the tile-data format, its tiles numbered
; column by column, tile (tx, ty) being tx × rows + ty (ldh-ir canvas.rs);
; its dirty bits mark tile t in bit t % 8 of byte t / 8, and the trickle's
; cursor, the tile it looks at first, follows them.
;
; - A built-in takes its arguments in wCvArgs and the canvas's handle in
;   A, copies the descriptor to wCvDesc (CvLoad) and keeps DE, as Blit
;   does. Drawing clips silently and marks a tile dirty only where its
;   bytes changed; an ink past 3, a read outside the canvas and an
;   `extent` step other than 1 or -1 stop the ROM (CvStop), as the
;   interpreter stops.
; - Phase 6's trickle (CanvasTrickle), after the camera streamer's lines:
;   the canvases the scene names, in declaration order, each its dirty
;   tiles from its cursor, wrapping, each a 16-byte entry on the visible
;   lane while the room the tick leaves holds one (CvRoom), every one in a
;   tick the display-off flush lands. A scene started in this tick's phase
;   5 trickles from its own first tick (wCvFresh, cleared at each tick's
;   start).
; - A cut's body ends with CanvasCutEnd: the trickle with the display off,
;   so every dirty tile lands.

DEF CV_BUF EQU 0        ; dw the buffer
DEF CV_DIRTY EQU 2      ; dw the dirty bits, then the cursor
DEF CV_COLS EQU 4       ; db its width in tiles
DEF CV_ROWS EQU 5       ; db its height in tiles
DEF CV_TILES EQU 6      ; dw its tiles
DEF CV_DBYTES EQU 8     ; db the dirty bits' bytes
DEF CV_LAST EQU 9       ; db the last dirty byte's bits that are tiles
DEF CV_VRAM EQU 10      ; dw tile 0's address in video memory
DEF CV_DESC EQU 12      ; a descriptor's bytes

SECTION "canvas.asm:@LINE@:canvas", ROM0

; A = a canvas's handle: its descriptor into wCvDesc. BC and HL die.
CvLoad:
	ld l, a
	ld h, 0
	add hl, hl
	ld bc, CanvasDescs
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld bc, wCvDesc
	ld a, CV_DESC
.copy
	push af
	ld a, [hl+]
	ld [bc], a
	inc bc
	pop af
	dec a
	jr nz, .copy
	ret

; A = an ink: kept in wCvInk, or the ROM stops past 3.
CvInk:
	cp 4
	jp nc, CvStop
	ld [wCvInk], a
	ret

; A precondition the interpreter checks failed: the ROM stops here.
CvStop:
	ld b, b
	jr CvStop

; B = x, C = y. Out: carry when (x, y) is outside the canvas; else HL =
; the pixel's low-plane byte, A = its bit's mask, wCvTile = its tile. B and
; C kept; DE dies.
CvPixel:
	ld a, [wCvDesc + CV_COLS]
	ld d, a
	ld a, b
	srl a
	srl a
	srl a
	cp d
	ccf
	ret c                   ; x / 8 >= cols
	ld e, a                 ; E = tx
	ld a, [wCvDesc + CV_ROWS]
	ld d, a
	ld a, c
	srl a
	srl a
	srl a
	cp d
	ccf
	ret c                   ; y / 8 >= rows
	ld l, a
	ld h, 0                 ; HL = ty
	ld a, e
	and a
	jr z, .tiled
.mul
	ld a, l
	add d
	ld l, a
	jr nc, .carried
	inc h
.carried
	dec e
	jr nz, .mul             ; HL = tx × rows + ty
.tiled
	ld a, l
	ld [wCvTile], a
	ld a, h
	ld [wCvTile + 1], a
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld a, c
	and 7
	add a
	add l
	ld l, a                 ; + (y % 8) × 2, within the tile's 16
	ld a, [wCvDesc + CV_BUF]
	add l
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	adc h
	ld h, a
	ld a, b
	and 7
	ld d, a
	ld a, $80
	inc d
.shift
	dec d
	jr z, .masked
	srl a
	jr .shift
.masked
	and a                   ; no carry: inside
	ret

; wCvTile = a tile: HL = its dirty byte, A = its bit's mask. B, C and E
; kept; D dies.
CvTileBit:
	ld a, [wCvTile]
	ld l, a
	and 7
	ld d, a
	ld a, [wCvTile + 1]
	ld h, a
	srl h
	rr l
	srl h
	rr l
	srl h
	rr l
	ld a, [wCvDesc + CV_DIRTY]
	add l
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	adc h
	ld h, a
	ld a, 1
	inc d
.bit
	dec d
	ret z
	add a
	jr .bit

; B = x, C = y: the pixel set to wCvInk if it is inside, its tile marked
; dirty when a byte changes. B and C kept; A, DE and HL die.
CvSet:
	call CvPixel
	ret c
	ld d, a                 ; D = the mask
	ld a, [wCvInk]
	ld e, a                 ; E = the ink; bit 7 set once a byte changes
	ld a, d
	cpl
	and [hl]
	bit 0, e
	jr z, .lo
	or d
.lo
	cp [hl]
	jr z, .loSame
	ld [hl], a
	set 7, e
.loSame
	inc hl
	ld a, d
	cpl
	and [hl]
	bit 1, e
	jr z, .hi
	or d
.hi
	cp [hl]
	jr z, .hiSame
	ld [hl], a
	set 7, e
.hiSame
	bit 7, e
	ret z
	call CvTileBit
	or [hl]
	ld [hl], a
	ret

; B = x, C = y, inside the canvas or the ROM stops: A = the pixel's ink.
; B and C kept; DE and HL die.
CvInkOf:
	call CvPixel
	jp c, CvStop
	ld d, a
	ld e, 0
	and [hl]
	jr z, .lo
	inc e
.lo
	inc hl
	ld a, d
	and [hl]
	jr z, .hi
	inc e
	inc e
.hi
	ld a, e
	ret

; A = the loaded canvas's width or height in tiles: A = it in pixels.
CvPixels:
	add a
	add a
	add a
	ret

; nz when some tile of the loaded canvas is dirty. B and HL die.
CvAnyDirty:
	ld a, [wCvDesc + CV_DIRTY]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld h, a
	ld a, [wCvDesc + CV_DBYTES]
	ld b, a
	xor a
.byte
	or [hl]
	inc hl
	dec b
	jr nz, .byte
	and a
	ret

; `plot(c, x, y, ink)`: A = the handle, wCvArgs = x, y, ink.
CanvasPlot::
	push de
	call CvLoad
	ld a, [wCvArgs + 2]
	call CvInk
	ld a, [wCvArgs]
	ld b, a
	ld a, [wCvArgs + 1]
	ld c, a
	call CvSet
	pop de
	ret

; `hline(c, x0, x1, y, ink)`: x from x0 to x1, both included, up to the
; canvas's right edge (ldh-interp canvas.rs).
CanvasHline::
	push de
	call CvLoad
	ld a, [wCvArgs + 3]
	call CvInk
	ld a, [wCvDesc + CV_COLS]
	call CvPixels
	dec a
	ld d, a
	ld a, [wCvArgs + 1]
	cp d
	jr c, .end
	ld a, d
.end
	ld [wCvArgs + 1], a     ; the last x
	ld a, [wCvArgs]
	ld b, a
	ld a, [wCvArgs + 2]
	ld c, a
.x
	ld a, [wCvArgs + 1]
	cp b
	jr c, .done
	call CvSet
	inc b
	jr nz, .x
.done
	pop de
	ret

; `vline(c, x, y0, y1, ink)`: y from y0 to y1, both included, up to the
; canvas's bottom edge.
CanvasVline::
	push de
	call CvLoad
	ld a, [wCvArgs + 3]
	call CvInk
	ld a, [wCvDesc + CV_ROWS]
	call CvPixels
	dec a
	ld d, a
	ld a, [wCvArgs + 2]
	cp d
	jr c, .end
	ld a, d
.end
	ld [wCvArgs + 2], a     ; the last y
	ld a, [wCvArgs]
	ld b, a
	ld a, [wCvArgs + 1]
	ld c, a
.y
	ld a, [wCvArgs + 2]
	cp c
	jr c, .done
	call CvSet
	inc c
	jr nz, .y
.done
	pop de
	ret

; `fill(c, ink)`: every pixel, each tile whose bytes change marked dirty.
CanvasFill::
	push de
	call CvLoad
	ld a, [wCvArgs]
	call CvInk
	ld d, 0
	rrca
	jr nc, .lo
	dec d
.lo
	ld e, 0
	rrca
	jr nc, .hi
	dec e                   ; D, E = the low and high planes' bytes
.hi
	xor a
	ld [wCvTile], a
	ld [wCvTile + 1], a
	ld a, [wCvDesc + CV_BUF]
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	ld h, a
	ld a, [wCvDesc + CV_TILES]
	ld c, a
	ld a, [wCvDesc + CV_TILES + 1]
	ld b, a
.tile
	push bc
	ld bc, $0800            ; B = 8 rows, C = whether a byte changed
.row
	ld a, [hl]
	cp d
	jr z, .loSame
	ld [hl], d
	ld c, 1
.loSame
	inc hl
	ld a, [hl]
	cp e
	jr z, .hiSame
	ld [hl], e
	ld c, 1
.hiSame
	inc hl
	dec b
	jr nz, .row
	ld a, c
	and a
	jr z, .clean
	push hl
	push de
	call CvTileBit
	or [hl]
	ld [hl], a
	pop de
	pop hl
.clean
	ld a, [wCvTile]
	add 1
	ld [wCvTile], a
	ld a, [wCvTile + 1]
	adc 0
	ld [wCvTile + 1], a
	pop bc
	dec bc
	ld a, b
	or c
	jr nz, .tile
	pop de
	ret

; `ink_at(c, x, y)`: A = the handle, wCvArgs = x, y. Out: A = the ink.
CanvasInkAt::
	push de
	call CvLoad
	ld a, [wCvArgs]
	ld b, a
	ld a, [wCvArgs + 1]
	ld c, a
	call CvInkOf
	pop de
	ret

; `extent(c, x, y, step)`: A = the handle, wCvArgs = x, y, step. Out: A =
; the x of the last pixel of (x, y)'s ink's run from x, rightward for step
; 1 and leftward for -1, stopping at the canvas's edge.
CanvasExtent::
	push de
	call CvLoad
	ld a, [wCvArgs]
	ld b, a
	ld a, [wCvArgs + 1]
	ld c, a
	call CvInkOf            ; the bounds first, as the interpreter checks
	ld [wCvInk], a          ; the run's ink
	ld a, [wCvDesc + CV_COLS]
	call CvPixels
	dec a
	ld [wCvArgs + 3], a     ; the last x
	ld a, [wCvArgs + 2]
	cp 1
	jr z, .right
	inc a
	jp nz, CvStop           ; a step other than 1 or -1
.left
	ld a, b
	and a
	jr z, .done
	dec b
	call CvInkOf
	ld hl, wCvInk
	cp [hl]
	jr z, .left
	inc b
	jr .done
.right
	ld a, [wCvArgs + 3]
	cp b
	jr z, .done
	inc b
	call CvInkOf
	ld hl, wCvInk
	cp [hl]
	jr z, .right
	dec b
.done
	ld a, b
	pop de
	ret

; `c.width`: A = the handle. Out: A = its width in pixels.
CanvasWidth::
	push de
	call CvLoad
	ld a, [wCvDesc + CV_COLS]
	call CvPixels
	pop de
	ret

; `c.height`: A = the handle. Out: A = its height in pixels.
CanvasHeight::
	push de
	call CvLoad
	ld a, [wCvDesc + CV_ROWS]
	call CvPixels
	pop de
	ret

; `c.pending`: A = the handle. Out: A = 1 while a tile is dirty, else 0.
CanvasPending::
	push de
	call CvLoad
	call CvAnyDirty
	jr z, .out
	ld a, 1
.out
	pop de
	ret

; A scene start (ldh-interp canvas.rs ▸ scene_start): A = the handle of a
; canvas the scene owns, its buffer, dirty bits and cursor zeroed: ink 0,
; nothing dirty. Every register but DE dies.
CanvasClear::
	push de
	call CvLoad
	ld a, [wCvDesc + CV_BUF]
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	ld h, a
	ld a, [wCvDesc + CV_TILES]
	ld c, a
	ld a, [wCvDesc + CV_TILES + 1]
	ld b, a
.tile
	ld e, 16
	xor a
.byte
	ld [hl+], a
	dec e
	jr nz, .byte
	dec bc
	ld a, b
	or c
	jr nz, .tile
	ld a, [wCvDesc + CV_DIRTY]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld h, a
	ld a, [wCvDesc + CV_DBYTES]
	add 2                   ; and the cursor
	ld b, a
	xor a
.dirty
	ld [hl+], a
	dec b
	jr nz, .dirty
	pop de
	ret

; A scene start: A = the handle of a canvas the scene names, every one of
; its tiles marked dirty, so its first tick lands it whole. Every register
; but DE dies.
CanvasMarkAll::
	call CanvasMarkTiles
	ld a, 1
	ld [wCvFresh], a        ; its scene trickles from its first tick
	ret

; A = a canvas's handle: every one of its tiles marked dirty (a scene
; start, or a restore that found its record, which the trickle lands from
; its own tick). Every register but DE dies.
CanvasMarkTiles::
	push de
	call CvLoad
	ld a, [wCvDesc + CV_DIRTY]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld h, a
	ld a, [wCvDesc + CV_DBYTES]
	ld b, a
	ld a, $FF
	jr .test
.full
	ld [hl+], a
.test
	dec b
	jr nz, .full
	ld a, [wCvDesc + CV_LAST]
	ld [hl], a
	pop de
	ret

; Phase 6's trickle, after the camera streamer's lines. Every register
; dies.
CanvasTrickle::
	ld a, [wCvFresh]
	and a
	ret nz                  ; a scene started in this tick's phase 5
; A cut body's end: the trickle in its display-off flush, every dirty tile.
CanvasCutEnd::
	ld a, [wScene]
	ld l, a
	ld h, 0
	add hl, hl
	ld de, CanvasScenes
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the scene's list
	ld a, [hl+]
	and a
	ret z
	ld b, a
.canvas
	push bc
	push hl
	ld a, [hl]
	call CvLoad
	call CvTrickleOne
	pop hl
	pop bc
	ret c                   ; the room ran out
	inc hl
	dec b
	jr nz, .canvas
	ret

; carry when the room the tick leaves holds no tile's entry, 16 + E: B
; less the group header H, the tick's charges so far and the backlog
; earlier ticks left (04 §7 ▸ Canvases, as the seamless stream set takes
; it); never in a tick the display-off flush lands: hTickOff, hCutPending
; once a cut or a scene change has armed one, or hLcdOff once a full ring
; has made the armed cut's VBlank turn the LCD off and clear hCutPending
; mid-tick (review rv264 F2). Every register but BC dies.
CvRoom:
	ldh a, [hTickOff]
	and a
	ret nz
	ldh a, [hCutPending]
	and a
	ret nz
	ldh a, [hLcdOff]
	and a
	ret nz
	ldh a, [hBacklog]
	ld l, a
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
	jr nz, .none
	ld a, DRAIN_B
	sub l
	jr c, .none
	cp 16 + DRAIN_E
	ret
.none
	scf
	ret

; HL = the loaded canvas's cursor's address.
CvCursor:
	ld a, [wCvDesc + CV_DBYTES]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY]
	add l
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	adc 0
	ld h, a
	ret


; The loaded canvas's dirty tiles from its cursor, wrapping, each landed
; while the room holds an entry, its mark cleared and the cursor moved
; past it: with the LCD off copied straight to its slot (the flush would
; land it unbudgeted at once, and no other write touches the canvas's
; slots), else queued on the visible lane. wCvArgs holds the tile looked
; at and the tiles left to look at; HL the tile's dirty byte and C its
; bit. A clean byte from its first bit is passed whole. Out: carry when
; the room ran out. Every register dies.
CvTrickleOne:
	call CvAnyDirty
	ret z                   ; no carry: nothing to land
	call CvCursor
	ld a, [hl+]
	ld [wCvArgs], a
	ld [wCvTile], a
	ld a, [hl]
	ld [wCvArgs + 1], a
	ld [wCvTile + 1], a
	ld a, [wCvDesc + CV_TILES]
	ld [wCvArgs + 2], a
	ld a, [wCvDesc + CV_TILES + 1]
	ld [wCvArgs + 3], a
	call CvTileBit
	ld c, a
.look
	ld a, [hl]
	and c
	jr nz, .dirty
	ld a, c
	dec a
	jr nz, .step            ; not the byte's first bit
	or [hl]
	jr nz, .step            ; some later bit of the byte is dirty
	call CvSkip8
	jr nc, .look
	jr .done
.step
	call CvStep
	jr nc, .look
.done
	and a
	ret
.dirty
	push hl
	push bc
	call CvRoom
	pop bc
	pop hl
	ret c
	ld a, c
	cpl
	and [hl]
	ld [hl], a              ; the mark cleared
	push hl
	push bc
	call CvLand
	pop bc
	pop hl
	call CvStep
	jr nc, .look
	jr .done

; The tile wCvArgs names landed, and the cursor moved past it. Every
; register dies.
CvLand:
	call CvAfter
	call CvCursor
	ld a, c
	ld [hl+], a
	ld [hl], b
	ld a, [wCvArgs]
	ld l, a
	ld a, [wCvArgs + 1]
	ld h, a
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl              ; the tile's 16 bytes in
	ld a, [wCvDesc + CV_VRAM]
	add l
	ld e, a
	ld a, [wCvDesc + CV_VRAM + 1]
	adc h
	ld d, a                 ; DE = its slot in video memory
	ld a, [wCvDesc + CV_BUF]
	add l
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	adc h
	ld h, a                 ; HL = its bytes in the buffer
	ld b, 16
	ldh a, [hLcdOff]
	and a
	jp z, QAppendEntry
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	ret

; One tile on: wCvArgs's tile after it, wrapping (HL, C with it), and one
; fewer left. Out: carry when none is left. DE kept.
CvStep:
	ld a, [wCvArgs + 2]
	sub 1
	ld [wCvArgs + 2], a
	ld b, a
	ld a, [wCvArgs + 3]
	sbc 0
	ld [wCvArgs + 3], a
	or b
	jr z, .out
	push hl
	push bc
	call CvAfter
	ld a, c
	ld [wCvArgs], a
	ld a, b
	ld [wCvArgs + 1], a
	or c
	pop bc
	pop hl
	jr z, .wrap
	sla c
	jr nc, .kept            ; the same byte's next bit
	inc hl
	ld c, 1
.kept
	and a
	ret
.wrap
	ld a, [wCvDesc + CV_DIRTY]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld h, a
	ld c, 1
	and a
	ret
.out
	scf
	ret

; At a clean byte's first bit: past its 8 tiles at once when 8 are left
; to look at and all 8 are tiles, else one tile on (CvStep). Out: carry
; when none is left. DE kept.
CvSkip8:
	ld a, [wCvArgs + 3]
	and a
	jr nz, .left
	ld a, [wCvArgs + 2]
	cp 9
	jr c, CvStep            ; 8 or fewer left: tile by tile
.left
	ld a, [wCvArgs]
	add 8
	ld b, a
	ld a, [wCvArgs + 1]
	adc 0
	ld c, a                 ; CB = the tile 8 on
	ld a, [wCvDesc + CV_TILES + 1]
	cp c
	jr c, CvStep
	jr nz, .whole
	ld a, [wCvDesc + CV_TILES]
	cp b
	jr c, CvStep            ; past the last tile: tile by tile
.whole
	ld a, b
	ld [wCvArgs], a
	ld a, c
	ld [wCvArgs + 1], a
	ld a, [wCvArgs + 2]
	sub 8
	ld [wCvArgs + 2], a
	ld a, [wCvArgs + 3]
	sbc 0
	ld [wCvArgs + 3], a
	inc hl
	ld c, 1
	ld a, [wCvDesc + CV_TILES]
	cp b
	jr nz, .kept
	ld a, [wCvDesc + CV_TILES + 1]
	ld b, a
	ld a, [wCvArgs + 1]
	cp b
	jr nz, .kept
	xor a                   ; at the tiles' end: wrap to tile 0
	ld [wCvArgs], a
	ld [wCvArgs + 1], a
	ld a, [wCvDesc + CV_DIRTY]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld h, a
.kept
	and a
	ret

; BC = the tile after wCvArgs's, wrapping at the loaded canvas's tiles.
CvAfter:
	ld a, [wCvArgs]
	ld c, a
	ld a, [wCvArgs + 1]
	ld b, a
	inc bc
	ld a, [wCvDesc + CV_TILES]
	cp c
	ret nz
	ld a, [wCvDesc + CV_TILES + 1]
	cp b
	ret nz
	ld bc, 0
	ret
