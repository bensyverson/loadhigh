; `extent` (04 §7 ▸ Canvases) on canvas.asm's descriptor and helpers,
; which ldh-gb embeds first.

SECTION "canvas_extent.asm:@LINE@:canvas extent", ROM0

; `extent(c, x, y, step)`: A = the handle, wCvArgs = x, y, step. Out: A =
; the x of the last pixel of (x, y)'s ink's run from x, rightward for step
; 1 and leftward for -1, stopping at the canvas's edge. A byte at a time:
; its pixels of another ink are (low ^ the ink's low plane) | (high ^ its
; high plane), x's own byte masked to x's side; the first byte with one
; ends the run at the pixel before it.
CanvasExtent::
	push de
	call CvLoad
	ld a, [wCvArgs]
	ld b, a
	ld a, [wCvArgs + 1]
	ld c, a
	call CvInkOf            ; the bounds first, as the interpreter checks
	ld [wCvInk], a          ; the run's ink
	ld a, [wCvArgs + 2]
	cp 1
	jr z, .stepped
	inc a
	jp nz, CvStop           ; a step other than 1 or -1
.stepped
	call CvPlanes
	dec hl
	ld a, [hl+]
	xor b
	ld e, a
	ld a, [hl]
	xor c
	or e
	ld e, a                 ; E = x's byte's pixels of another ink
	push hl
	ld a, [wCvArgs]
	ld d, a                 ; D = x
	and 7
	ld l, a
	ld h, HIGH(CvLeft)
	ld a, [wCvArgs + 2]
	dec a
	ld a, l
	jr nz, .lmask
	or LOW(CvLeft)
	jr .masked
.lmask
	or LOW(CvRight)
.masked
	ld l, a
	ld a, [hl]
	pop hl
	and e                   ; those on x's side
	ld e, a
	ld a, d
	and $F8
	ld d, a                 ; D = the byte's first x
	ld a, e
	and a
	jp nz, .found
	ld a, [wCvArgs + 2]
	dec a
	jr nz, .goLeft
	ld a, [wCvDesc + CV_WIDTH]
	sub 8
	sub d
	jr z, .edgeR            ; x's byte is the last
	rrca
	rrca
	rrca
	ld [wCvArgs + 3], a     ; the bytes right of it
	ld a, [wCvDesc + CV_STRIDE]
	sub 1
	ld e, a
	ld a, [wCvDesc + CV_STRIDE + 1]
	sbc 0
	ld d, a                 ; DE = the stride - 1: high plane to low
	jr .scan
.goLeft
	ld a, d
	and a
	jr z, .edgeL            ; x's byte is the first
	rrca
	rrca
	rrca
	ld [wCvArgs + 3], a     ; the bytes left of it
	ld a, [wCvDesc + CV_STRIDE]
	cpl
	ld e, a
	ld a, [wCvDesc + CV_STRIDE + 1]
	cpl
	ld d, a                 ; DE = -stride - 1
.scan
	ld a, c
	and a
	ld a, [wCvArgs + 3]
	ld c, a                 ; C = the bytes to look at
	jr nz, .scan1
.scan0                  ; the ink's high plane 0: high ^ 0
	add hl, de
	ld a, [hl+]
	xor b
	or [hl]
	jr nz, .next
	dec c
	jr nz, .scan0
	jr .edge
.scan1                  ; its high plane $FF: zero when ~(low ^ B) & high is $FF
	add hl, de
	ld a, [hl+]
	xor b
	cpl
	and [hl]
	inc a
	jr nz, .next
	dec c
	jr nz, .scan1
.edge
	ld a, [wCvArgs + 2]
	dec a
	jr nz, .edgeL
.edgeR
	ld a, [wCvDesc + CV_WIDTH]
	dec a
	jr .done
.edgeL
	xor a
	jr .done
.next                   ; HL = the high plane of the byte C counts
	ld a, [wCvArgs + 2]
	dec a
	ld a, c
	jr nz, .nextL
	add a
	add a
	add a
	ld e, a
	ld a, [wCvDesc + CV_WIDTH]
	sub e
	jr .nextX
.nextL
	dec a
	add a
	add a
	add a
.nextX
	ld d, a                 ; D = its first x
	call CvPlanes
	dec hl
	ld a, [hl+]
	xor b
	ld e, a
	ld a, [hl]
	xor c
	or e
.found                  ; A = the byte at D's pixels of another ink on x's side
	ld e, a
	ld a, [wCvArgs + 2]
	dec a
	ld a, e
	jr nz, .foundL
	ld e, $FF
.right
	inc e
	add a
	jr nc, .right           ; E = the first such pixel's place
	ld a, d
	add e
	dec a                   ; the pixel before it
	jr .done
.foundL
	ld e, 8
.left
	dec e
	srl a
	jr nc, .left            ; E = the last such pixel's place
	ld a, d
	add e
	inc a                   ; the pixel after it
.done
	pop de
	ret
