; Canvases on the ROM (04 §7 ▸ Canvases; 06 ▸ Memory layout ▸ Canvases),
; the interpreter's canvas.rs as the cartridge runs it. ldh-gb embeds this,
; and defines CANVASES, in a program with a canvas; canvases.rs writes each
; canvas's descriptor (CanvasDesc_<i>, listed by handle in CanvasDescs),
; its column table (CanvasCols_<i>) and each scene's list of the canvases
; it names (CanvasScene_<s>, listed by scene id in CanvasScenes: db the
; count, then each handle in declaration order). Here: the descriptor,
; the helpers, `plot`, the reads and fields, and a scene start's marks;
; canvas_draw.asm is `hline`, `vline` and `fill`, canvas_extent.asm
; `extent`, canvas_trickle.asm the trickle and a cut's landing.
;
; A buffer is 16 bytes a tile in the tile-data format, its tiles numbered
; column by column, tile (tx, ty) being tx × rows + ty (ldh-ir canvas.rs),
; so a column of tiles is rows × 16 bytes (the stride) and pixel row y of
; it is at the column's first byte + 2y; its dirty bits mark tile t in
; bit t % 8 of byte t / 8, and the trickle's cursor, the tile it looks at
; first, follows them. A canvas has at most 256 tiles (the lowering
; refuses more), so a tile's number fits a byte.
;
; - A built-in takes its arguments in wCvArgs and the canvas's handle in
;   A, has the descriptor in wCvDesc (CvLoad, which copies it only when
;   another canvas's is there) and keeps DE, as Blit does. Drawing clips
;   silently and marks a tile dirty only where its bytes changed; an ink
;   past 3, a read outside the canvas and an `extent` step other than 1 or
;   -1 stop the ROM (CvStop), as the interpreter stops. `hline` and
;   `extent` go a byte of 8 pixels at a time, masked at a run's ends;
;   `vline` walks one column's bytes, two apart; `fill` compares a tile's
;   bytes only until the first that differs (05-kernel-draw ▸ Cost).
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
DEF CV_FIRST EQU 10     ; dw tile 0's background id (its data's address: CvTrickleOne)
DEF CV_WIDTH EQU 12     ; db its width in pixels
DEF CV_HEIGHT EQU 13    ; db its height in pixels
DEF CV_STRIDE EQU 14    ; dw a column of tiles' bytes, rows × 16
DEF CV_COLTAB EQU 16    ; dw its column table: each column's first byte
DEF CV_START EQU 18     ; db the last dirty byte's first tile's bit, from
                        ; the top: 1 << (8 - its tiles)
DEF CV_DESC EQU 19      ; a descriptor's bytes

; Masks, 32-aligned so an index 0-7 is ORed into the low byte.
SECTION "canvas.asm:@LINE@:canvas masks", ROM0, ALIGN[5]
CvBit:                  ; tile t's dirty bit by t % 8; pixel x's, by 7 - x % 8
	db $01, $02, $04, $08, $10, $20, $40, $80
CvLeft:                 ; a byte's pixels from x % 8 to its end
	db $FF, $7F, $3F, $1F, $0F, $07, $03, $01
CvRight:                ; a byte's pixels from its start to x % 8
	db $80, $C0, $E0, $F0, $F8, $FC, $FE, $FF

SECTION "canvas.asm:@LINE@:canvas", ROM0

; A = a canvas's handle: its descriptor in wCvDesc. BC and HL die.
CvLoad:
	inc a
	ld hl, wCvLoaded
	cp [hl]
	ret z                   ; there already
	ld [hl], a
	dec a
	ld l, a
	ld h, 0
	add hl, hl
	ld bc, CanvasDescs
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld bc, wCvDesc
	REPT CV_DESC
	ld a, [hl+]
	ld [bc], a
	inc bc
	ENDR
	ret

; A = an ink: kept in wCvInk, or the ROM stops past 3.
CvInk:
	cp 4
	jp nc, CvStop
	ld [wCvInk], a
	ret

; wCvInk's two bit planes: B = $FF when its bit 0 is set, else 0; C the
; same of its bit 1. A dies.
CvPlanes:
	ld a, [wCvInk]
	ld b, 0
	rrca
	jr nc, .lo
	dec b
.lo
	ld c, 0
	rrca
	ret nc
	dec c
	ret

; A precondition the interpreter checks failed: the ROM stops here.
CvStop:
	ld b, b
	jr CvStop

; B = x, C = y, inside the canvas: HL = the low-plane byte of pixel row y
; in x's column of tiles. B and C kept; DE dies.
CvRowAddr:
	ld a, b
	rrca
	rrca
	and $3E                 ; x / 8 × 2
	ld e, a
	ld a, [wCvDesc + CV_COLTAB]
	add e
	ld l, a
	ld a, [wCvDesc + CV_COLTAB + 1]
	adc 0
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; the column's first byte
	ld a, c
	add a                   ; + 2y: (y / 8) × 16 + (y % 8) × 2
	jr nc, .low
	inc h
.low
	add l
	ld l, a
	ret nc
	inc h
	ret

; B = x, C = y. Out: carry when (x, y) is outside the canvas; else HL =
; the pixel's low-plane byte, A = its bit's mask. B and C kept; DE dies.
CvPixel:
	ld a, [wCvDesc + CV_WIDTH]
	dec a
	cp b
	ret c                   ; x >= width
	ld a, [wCvDesc + CV_HEIGHT]
	dec a
	cp c
	ret c                   ; y >= height
	call CvRowAddr
	ld a, b
	cpl
	and 7
	or LOW(CvBit)           ; no carry: inside
	ld e, a
	ld d, HIGH(CvBit)
	ld a, [de]
	ret

; HL = a byte of the loaded canvas's buffer: A = its tile. DE and HL die.
CvTileOf:
	ld a, [wCvDesc + CV_BUF]
	ld e, a
	ld a, l
	sub e
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	ld e, a
	ld a, h
	sbc e
	ld h, a                 ; its offset, under 4,096
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld a, h                 ; the offset / 16
	ret

; A = a tile of the loaded canvas: HL = its dirty byte, A = its bit. BC
; kept; DE dies.
CvDirtyOf:
	ld e, a
	and 7
	or LOW(CvBit)
	ld l, a
	ld h, HIGH(CvBit)
	ld d, [hl]
	ld a, e
	rrca
	rrca
	rrca
	and $1F
	ld e, a
	ld a, [wCvDesc + CV_DIRTY]
	add e
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	adc 0
	ld h, a
	ld a, d
	ret

; HL = a byte of a tile of the loaded canvas's buffer: the tile marked
; dirty. BC kept; A, DE and HL die.
CvMarkAt:
	call CvTileOf
; A = a tile of the loaded canvas: marked dirty. BC kept; A, DE and HL
; die.
CvMarkTile:
	call CvDirtyOf
	or [hl]
	ld [hl], a
	ret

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
	jr CvMarkAt

; B = x, C = y, inside the canvas or the ROM stops: A = the pixel's ink,
; HL = its high-plane byte. B and C kept; DE dies.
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

; `c.width`: A = the handle. Out: A = its width in pixels.
CanvasWidth::
	push de
	call CvLoad
	ld a, [wCvDesc + CV_WIDTH]
	pop de
	ret

; `c.height`: A = the handle. Out: A = its height in pixels.
CanvasHeight::
	push de
	call CvLoad
	ld a, [wCvDesc + CV_HEIGHT]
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
