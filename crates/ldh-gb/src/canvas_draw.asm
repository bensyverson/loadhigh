; The canvas built-ins that draw runs (04 §7 ▸ Canvases): `hline`, `vline`
; and `fill`, on canvas.asm's descriptor and helpers, which ldh-gb embeds
; first.

SECTION "canvas_draw.asm:@LINE@:canvas draw", ROM0

; HL = a pixel row's low-plane byte, A = the pixels of it to set, B and C
; = the ink's planes, E = its tile: those pixels set to the ink, the tile
; marked dirty when a byte changed. BC, DE and HL kept.
CvRunByte:
	push de
	ld d, a
	ld a, [hl]
	xor b
	and d
	ld e, a                 ; the low plane's pixels to flip
	xor [hl]
	ld [hl+], a
	ld a, [hl]
	xor c
	and d
	ld d, a                 ; the high plane's
	xor [hl]
	ld [hl-], a
	ld a, d
	or e
	pop de
	ret z
; E = a tile of the loaded canvas: marked dirty. Every register but A
; kept.
CvMarkE:
	push hl
	ld a, e
	and 7
	or LOW(CvBit)
	ld l, a
	ld h, HIGH(CvBit)
	ld a, [hl]
	push af                 ; its bit
	ld a, e
	rrca
	rrca
	rrca
	and $1F
	ld l, a
	ld a, [wCvDesc + CV_DIRTY]
	add l
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	adc 0
	ld h, a                 ; its byte
	pop af
	or [hl]
	ld [hl], a
	pop hl
	ret

; `hline(c, x0, x1, y, ink)`: x from x0 to x1, both included, up to the
; canvas's right edge (ldh-interp canvas.rs), a byte of 8 pixels at a
; time: the run's first and last bytes masked, the bytes between whole.
CanvasHline::
	push de
	call CvLoad
	ld a, [wCvArgs + 3]
	call CvInk
	ld a, [wCvArgs + 2]
	ld c, a                 ; C = y
	ld a, [wCvDesc + CV_HEIGHT]
	dec a
	cp c
	jp c, .done             ; below the canvas: nothing
	ld a, [wCvDesc + CV_WIDTH]
	dec a
	ld d, a
	ld a, [wCvArgs + 1]
	cp d
	jr c, .end
	ld a, d
.end
	ld d, a                 ; D = the last x
	ld a, [wCvArgs]
	ld b, a                 ; B = x0
	ld a, d
	cp b
	jp c, .done             ; empty, or right of the canvas
	and 7
	or LOW(CvRight)
	ld l, a
	ld h, HIGH(CvRight)
	ld a, [hl]
	ld [wCvArgs + 1], a     ; the last byte's mask
	ld a, b
	and 7
	or LOW(CvLeft)
	ld l, a
	ld a, [hl]
	ld [wCvArgs], a         ; the first byte's
	ld a, b
	and $F8
	ld e, a
	ld a, d
	and $F8
	sub e
	rrca
	rrca
	rrca
	ld [wCvArgs + 2], a     ; the bytes after the first
	call CvRowAddr          ; HL = x0's byte
	push hl
	call CvTileOf
	pop hl
	ld e, a                 ; E = its tile
	ld a, [wCvArgs + 2]
	ld d, a                 ; D = the bytes after it
	call CvPlanes
	ld a, d
	and a
	ld a, [wCvArgs]
	jr nz, .wide
	push hl
	ld hl, wCvArgs + 1
	and [hl]                ; one byte: both ends' masks
	pop hl
	jr .lastByte
.wide
	call CvRunByte
	dec d
	jr z, .nextLast
.full
	ld a, [wCvDesc + CV_STRIDE]
	add l
	ld l, a
	ld a, [wCvDesc + CV_STRIDE + 1]
	adc h
	ld h, a                 ; the next column's byte
	ld a, [wCvDesc + CV_ROWS]
	add e
	ld e, a                 ; and its tile
	ld a, b
	cp [hl]
	jr nz, .fullW
	inc hl
	ld a, c
	cp [hl]
	dec hl
	jr z, .fullSame
.fullW
	ld [hl], b
	inc hl
	ld [hl], c
	dec hl
	call CvMarkE
.fullSame
	dec d
	jr nz, .full
.nextLast
	ld a, [wCvDesc + CV_STRIDE]
	add l
	ld l, a
	ld a, [wCvDesc + CV_STRIDE + 1]
	adc h
	ld h, a
	ld a, [wCvDesc + CV_ROWS]
	add e
	ld e, a
	ld a, [wCvArgs + 1]
.lastByte
	call CvRunByte
.done
	pop de
	ret

; `vline(c, x, y0, y1, ink)`: y from y0 to y1, both included, up to the
; canvas's bottom edge: one column's bytes, two apart, a tile at a time,
; each byte compared only until the tile's first change.
CanvasVline::
	push de
	call CvLoad
	ld a, [wCvArgs + 3]
	call CvInk
	ld a, [wCvArgs]
	ld b, a                 ; B = x
	ld a, [wCvDesc + CV_WIDTH]
	dec a
	cp b
	jp c, .out              ; right of the canvas: nothing
	ld a, [wCvDesc + CV_HEIGHT]
	dec a
	ld d, a
	ld a, [wCvArgs + 2]
	cp d
	jr c, .end
	ld a, d
.end
	ld d, a                 ; D = the last y
	ld a, [wCvArgs + 1]
	ld c, a                 ; C = y0
	ld a, d
	cp c
	jp c, .out              ; empty, or below the canvas
	sub c
	inc a
	ld [wCvArgs + 2], a     ; the pixels to set
	call CvRowAddr          ; HL = (x, y0)'s low-plane byte
	push hl
	call CvTileOf
	call CvDirtyOf
	ld [wCvTile], a         ; its tile's dirty bit
	ld a, l
	ld [wCvArgs], a
	ld a, h
	ld [wCvArgs + 3], a     ; and byte
	pop hl
	ld a, b
	cpl
	and 7
	or LOW(CvBit)
	ld e, a
	ld d, HIGH(CvBit)
	ld a, [de]
	ld d, a                 ; D = the pixel's mask
	call CvPlanes
	ld a, b
	and d
	ld b, a                 ; B, C = the ink's planes at the mask
	ld a, c
	and d
	ld c, a
	ld a, d
	cpl
	ld e, a                 ; E = the other pixels
	ld a, [wCvArgs + 1]
	and 7
	ld d, a
	ld a, 8
	sub d
	ld d, a                 ; D = the first tile's rows from y0
.tile
	ld a, [wCvArgs + 2]
	cp d
	jr nc, .some
	ld d, a                 ; fewer left than the tile holds
.some
	sub d
	ld [wCvArgs + 2], a     ; the pixels after this tile
.same
	ld a, [hl]
	and e
	or b
	cp [hl]
	jr nz, .lo
	inc hl
	ld a, [hl]
	and e
	or c
	cp [hl]
	jr nz, .hi
	inc hl
	dec d
	jr nz, .same
	jr .next                ; the tile is unchanged
.lo
	ld [hl+], a
	ld a, [hl]
	and e
	or c
.hi
	ld [hl+], a
	dec d
	jr z, .mark
.set
	ld a, [hl]
	and e
	or b
	ld [hl+], a
	ld a, [hl]
	and e
	or c
	ld [hl+], a
	dec d
	jr nz, .set
.mark
	push hl
	ld a, [wCvArgs]
	ld l, a
	ld a, [wCvArgs + 3]
	ld h, a
	ld a, [wCvTile]
	or [hl]
	ld [hl], a
	pop hl
.next
	ld a, [wCvArgs + 2]
	and a
	jr z, .out
	ld a, [wCvTile]         ; the next tile's bit, the next byte's first
	rlca
	ld [wCvTile], a
	jr nc, .bit
	ld a, [wCvArgs]
	add 1
	ld [wCvArgs], a
	ld a, [wCvArgs + 3]
	adc 0
	ld [wCvArgs + 3], a
.bit
	ld d, 8
	jr .tile
.out
	pop de
	ret

; `fill(c, ink)`: every pixel; a tile's bytes are compared until the first
; that differs, from which on the tile is written, and the tile marked.
; The marks of each dirty byte's 8 tiles gather in B (C the tile's bit);
; the last byte's fewer tiles start at CV_START's bit, and their marks
; are shifted down to bit 0 after.
CanvasFill::
	push de
	call CvLoad
	ld a, [wCvArgs]
	call CvInk
	call CvPlanes
	ld d, b
	ld e, c                 ; D, E = the planes' bytes
	ld a, [wCvDesc + CV_DIRTY]
	ld [wCvTile], a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld [wCvTile + 1], a     ; wCvTile = the dirty byte
	ld a, [wCvDesc + CV_DBYTES]
	ld [wCvArgs], a         ; the dirty bytes left
	ld a, [wCvDesc + CV_BUF]
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	ld h, a
.byte
	ld b, 0
	ld c, 1
	ld a, [wCvArgs]
	dec a
	jr nz, .tile
	ld a, [wCvDesc + CV_START]
	ld c, a                 ; the last byte: from its first tile's bit
.tile
FOR CV_K, 16
	IF CV_K % 2 == 0
	ld a, [hl+]
	cp d
	jr nz, .x{d:CV_K}
	ELSE
	ld a, [hl+]
	cp e
	jr nz, .x{d:CV_K}
	ENDC
ENDR
	jr .kept                ; the tile is the ink already
FOR CV_K, 16
.x{d:CV_K}
	dec hl
	jr .w{d:CV_K}
ENDR
FOR CV_K, 16
.w{d:CV_K}
	IF CV_K % 2 == 0
	ld a, d
	ELSE
	ld a, e
	ENDC
	ld [hl+], a
ENDR
	ld a, b
	or c
	ld b, a                 ; the tile marked
.kept
	sla c
	jp nc, .tile
	ld a, [wCvArgs]
	dec a
	jr nz, .store
	ld a, [wCvDesc + CV_START]
.shift
	rrca
	jr c, .store
	srl b
	jr .shift
.store
	push hl
	ld hl, wCvTile
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, b
	or [hl]
	ld [hl+], a
	ld a, l
	ld [wCvTile], a
	ld a, h
	ld [wCvTile + 1], a
	pop hl
	ld a, [wCvArgs]
	dec a
	ld [wCvArgs], a
	jp nz, .byte
	pop de
	ret
