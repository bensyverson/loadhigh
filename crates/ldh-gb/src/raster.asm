; Raster bands (04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸ STAT handler, ▸
; Band fill; spike S3(c)'s handler, fixtures/roms/s7/include/hwstat.inc). Each
; scene's bands are one schedule (raster.rs): the screen cut at every
; band's range boundaries into stretches, each axis of a stretch taking
; the camera's scroll, one value (the page's byte at the stretch's first
; line) or a value per line (the page's byte at each line). A stretch
; starts with an LYC entry at its first line less one, which reads the
; next stretch's record, waits for the line's HBlank and writes both
; scroll registers; a stretch of values per line then turns on the HBlank
; source, and each line's HBlank writes the next line's values until its
; last. The STAT vector writes hRasterNX to SCX in its first three
; instructions (S3(c): the write must sit in the vector to land in the
; shortest HBlank), then jumps through hRasterJump, a `jp` in HRAM that
; names the handler the stretch needs. Outside a stretch of horizontal
; values per line hRasterNX holds the SCX in effect, so the vector's
; write changes nothing.
;
; Each moved axis keeps two 256-byte pages (wRasterX, wRasterY), the
; shown one named by its high byte (hRasterPX, hRasterPY); phase 6's
; fill (the scene's LIR routine, Op::BandStore) writes the other, and a
; frame taken that a fill preceded swaps them (the take's staged pages),
; so a lag frame keeps showing the pages it showed. Each VBlank with the
; display on rearms the schedule for the next frame. Main code stages all
; of a frame's head as it publishes the frame (RasterStage, into
; wRasterStage): line 0's scroll, the next line's values, the shown
; pages after the swap, the camera's scroll, and the head's jump, lines,
; LYC and STAT source. The VBlank writes line 0's scroll before the drain
; (RasterShow) and copies the rest after it (RasterApply), the STAT
; arming first, and leaves the take's bookkeeping to main code
; (RasterSettle: the drain's backlog and tear, the staging kept in
; wRasterKept for lag frames, the window's scene), so a drain of the
; whole budget leaves line 0's HBlank its handler (patterns.md Errata
; 303, 311, 312 and 328; 06 ▸ VBlank handler). A lag frame writes and
; applies the kept staging (RasterFrame, RasterApply). A scene's window
; splits are entries of its schedule (raster.rs ▸ merged). Which scene is
; shown moves with the pages: a scene start stages its index
; (wRasterNext), the frame published stages that scene's head, and the
; take applies it, so a lag frame after a seamless start shows the old
; scene's schedule over the old scene's pages (review rv187 F1).
;
; Each stretch's entry is its own code (raster.rs ▸ data), so it loads
; only what its axes need, from the shown pages or the camera's scroll,
; and reaches its wait for the line's HBlank about 30 M-cycles after the
; LYC interrupt: an entry has little more than a line between the
; interrupt and its HBlank's end. After its two writes it sets the
; stretch's lines (wRasterIdx, the next line and the stretch's end, the
; handler, and in wRasterAfter the next entry, which RasterLast puts back
; in the jump) and the next entry's line in LYC. A scene's head
; (RasterStage<scene>) stages its line-0 stretch the same way, which the
; VBlank applies with no wait. An entry that also makes a
; window split writes WX (and LCDC, objects on) after the wait, ahead of
; the scroll (rulings ▸ Hundred-nineteenth round 1).
;
; HRAM holds only what the vector and each line's handler read before
; their writes: the values for the next line, the jump, the shown pages.
; The rest is the lowering's, in WRAM (ldh-lower raster.rs ▸
; HANDLER_WORDS), since HRAM is full in a game the size of the scroller
; (review rv187 F3); the shown camera scroll moved there too, an entry
; reading it 1 M slower before its wait, when the scroller kept its HUD
; beside a band (leaf Z0fLkr).

DEF STAT_LYC EQU $40
DEF STAT_HBLANK EQU $08
DEF IF_STAT EQU $02

SECTION "raster.asm:@LINE@:raster words", HRAM
hRasterNX:: db          ; SCX for the next line
hRasterNY:: db          ; SCY for the next line
hRasterJump:: ds 3      ; `jp` the handler the next STAT interrupt runs
IF DEF(RASTER_X)
hRasterPX:: db          ; the shown X page's high byte
ENDC
IF DEF(RASTER_Y)
hRasterPY:: db
ENDC
IF DEF(RASTER_S)
hRasterNS:: db          ; LCDC for the next line, when a band shows by line
hRasterPS:: db          ; the shown `show` page's high byte
ENDC

SECTION "raster.asm:@LINE@:raster", ROM0

; Start-up: the jump's opcode, no entry yet, the first pages shown. A dies.
RasterInit:
	ld a, $C3               ; jp a16
	ldh [hRasterJump], a
	ld a, LOW(RasterNone)
	ldh [hRasterJump + 1], a
	ld a, HIGH(RasterNone)
	ldh [hRasterJump + 2], a
IF DEF(RASTER_X)
	ld a, HIGH(wRasterX)
	ldh [hRasterPX], a
	ld [wRasterKept + RS_PX], a
ENDC
IF DEF(RASTER_Y)
	ld a, HIGH(wRasterY)
	ldh [hRasterPY], a
	ld [wRasterKept + RS_PY], a
ENDC
IF DEF(RASTER_S)
	ld a, HIGH(wRasterS)
	ldh [hRasterPS], a
	ld [wRasterKept + RS_PS], a
	ld a, LCDC_SHOWN
	ld [wRasterKept + RS_L0S], a
ENDC
	ld a, $FF               ; no take to settle, and no entry kept
	; (FlushPublished keeps the first frame's staging before LcdOn)
	ld [wTakeDrain], a
	ld [wRasterKept + RS_LYC], a
	ld a, STAT_LYC
	ld [wRasterKept + RS_STAT], a
	ld a, LOW(RasterNone)
	ld [wRasterKept + RS_JUMP], a
	ld a, HIGH(RasterNone)
	ld [wRasterKept + RS_JUMP + 1], a
	ret

; Phase 6: the current scene's fill, which refills the pages not shown
; when what its bands read has changed (raster.rs ▸ fills).
RasterFill:
	ld a, [wScene]
	add a
	add LOW(RasterFills)
	ld l, a
	adc HIGH(RasterFills)
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	rst RST_JPHL

; The fill of a scene with no band.
RasterNoFill:
	ret

; A published frame taken: line 0's scroll staged for it. The VBlank
; inlines these four instructions (runtime.asm ▸ its RASTER take, before
; DrainCore) and does not call this. A dies.
RasterShow:
	ld a, [wRasterStage + RS_L0]
	ldh [rSCX], a
	ld a, [wRasterStage + RS_L0 + 1]
	ldh [rSCY], a
	ret

; The staged head at HL armed (RASTER_APPLY): a lag frame's, from
; wRasterKept, or a frame taken with the display off. A and HL die.
RasterApply:
	RASTER_APPLY
	ret

; Main code, first in a tick whose frame before a VBlank took (runtime.asm
; ▸ MainLoop), before anything reads what it writes (QTickBegin): the
; take's bookkeeping, which no handler reads, left out of the VBlank so
; line 0's HBlank is armed in time after a drain of the whole budget
; (06 ▸ VBlank handler): the frame's charge added to the backlog, the
; drain's taken from it, and its tear (queue.asm ▸ DrainSettle), from the
; stop class and budget left the VBlank kept in wTakeDrain ($FF: no take
; since the last); the staging kept for lag frames; the window's scene.
; A, B, C, E, H and L die.
RasterSettle:
	ld a, [wTakeDrain]
	cp $FF
	ret z
	ld hl, hCommitCharge
	ldh a, [hBacklog]
	add [hl]
	ldh [hBacklog], a
	inc l
	ldh a, [hBacklog + 1]
	adc [hl]
	ldh [hBacklog + 1], a
	ld hl, wTakeDrain
	ld a, [hl]
	ld [hl], $FF
	inc hl
	ld e, [hl]
	call DrainSettle
	call RasterKeep
IF DEF(HUD)
	jp HudTake              ; hud.asm
ELSE
	ret
ENDC

; The frame taken's staging kept for the lag frames after it: main code,
; after the take and before the next frame is staged. A, B, H and L die.
RasterKeep:
	push de
	ld hl, wRasterStage
	ld de, wRasterKept
	ld b, RS_SIZE
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	pop de
	ret

; Main code, as a frame is published (queue.asm ▸ Publish, whose callers
; keep no register across it): all of the head its take applies, staged
; in wRasterStage (raster.rs ▸ head): the pages it shows, those a fill
; wrote when it set wBandSwap, which the stage consumes (each frame
; published is taken, by a VBlank or FlushPublished, before the next
; tick's fill), and the camera's scroll Publish latched; the scene's
; part (RasterStage<scene>, D = the swap bit) then reads them. A, B, C,
; D, H and L die.
RasterStage:
	ld a, [wBandSwap]       ; 1 when the take will swap the pages
	ld d, a
	xor a
	ld [wBandSwap], a
IF DEF(RASTER_X)
	ldh a, [hRasterPX]
	xor d
	ld [wRasterStage + RS_PX], a
ENDC
IF DEF(RASTER_Y)
	ldh a, [hRasterPY]
	xor d
	ld [wRasterStage + RS_PY], a
ENDC
IF DEF(RASTER_S)
	ldh a, [hRasterPS]
	xor d
	ld [wRasterStage + RS_PS], a
ENDC
IF DEF(CAMERA)
	ldh a, [hCamScx]
	ld [wRasterStage + RS_CAM], a
	ldh a, [hCamScy]
	ld [wRasterStage + RS_CAM + 1], a
ENDC
	ld a, [wRasterNext]
	ld hl, RasterStages
	jp RasterCall

; The display turning on (queue.asm ▸ LcdOn): no entry in its first
; frame, which the hardware draws blank; the next VBlank arms the
; schedule. A dies.
RasterQuiet:
	ld a, $FF
	ldh [rLYC], a
	ld a, STAT_LYC
	ldh [rSTAT], a
	ld a, LOW(RasterNone)
	ldh [hRasterJump + 1], a
	ld a, HIGH(RasterNone)
	ldh [hRasterJump + 2], a
	ret

; A lag frame, interrupts off: line 0's scroll the last frame taken
; showed. A dies.
RasterFrame:
	ld a, [wRasterKept + RS_L0]
	ldh [rSCX], a
	ld a, [wRasterKept + RS_L0 + 1]
	ldh [rSCY], a
IF DEF(RASTER_S)
	ld a, [wRasterKept + RS_L0S]
	ldh [rLCDC], a
ENDC
	ret

; Calls scene A's routine from the table at HL. A, H and L die.
RasterCall:
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	jp hl

; What an LYC interrupt runs when no entry is due.
RasterNone:
	pop af
	reti

IF DEF(RASTER_X)
; A line's HBlank in a stretch of X by line: the vector wrote this
; line's successor's SCX; load the one after.
RasterLineX:
	push hl
	ld hl, wRasterIdx
	ld a, [hl+]
	cp [hl]                 ; the stretch's end
	jr z, RasterLast
	ld l, a
	ldh a, [hRasterPX]
	ld h, a
	ld a, [hl+]
	ldh [hRasterNX], a
	ld a, l
	ld [wRasterIdx], a
	pop hl
	pop af
	reti
ENDC

IF DEF(RASTER_Y)
; Y by line: SCY written second, then the next line's loaded.
RasterLineY:
	ldh a, [hRasterNY]
	ldh [rSCY], a
	push hl
	ld hl, wRasterIdx
	ld a, [hl+]
	cp [hl]
	jr z, RasterLast
	ld l, a
	ldh a, [hRasterPY]
	ld h, a
	ld a, [hl+]
	ldh [hRasterNY], a
	ld a, l
	ld [wRasterIdx], a
	pop hl
	pop af
	reti
ENDC

IF DEF(RASTER_X)
IF DEF(RASTER_Y)
; Both by line: two writes and two table reads.
RasterLineXY:
	ldh a, [hRasterNY]
	ldh [rSCY], a
	push hl
	ld hl, wRasterIdx
	ld a, [hl+]
	cp [hl]
	jr z, RasterLast
	ld l, a
	ldh a, [hRasterPX]
	ld h, a
	ld a, [hl]
	ldh [hRasterNX], a
	ldh a, [hRasterPY]
	ld h, a
	ld a, [hl+]
	ldh [hRasterNY], a
	ld a, l
	ld [wRasterIdx], a
	pop hl
	pop af
	reti
ENDC
ENDC

; A stretch's last HBlank: back to the LYC source, whose line the entry
; set, and the next entry as the handler. HL and AF pushed. This runs late in
; the line, so the next line, the entry's, may have begun by the time the
; write's spurious request is cleared: when LY already matches LYC, the
; entry runs at once, jumped to with AF pushed as the vector leaves it
; (raising the request again and returning cost the entry about 27 M,
; enough to miss its HBlank behind a short stretch by line; leaf Z0fLkr).
; The coincidence's own request, raised if the line began after the
; clear, is cleared again, or the entry after would run on its return.
RasterLast:
	ld a, STAT_LYC
	ldh [rSTAT], a
	ld hl, rIF
	res 1, [hl]
	ld a, [wRasterAfter]
	ldh [hRasterJump + 1], a
	ld a, [wRasterAfter + 1]
	ldh [hRasterJump + 2], a
	ldh a, [rSTAT]
	bit 2, a                ; the coincidence flag
	jr z, .wait
	res 1, [hl]
	pop hl
	jp hRasterJump
.wait
	pop hl
	pop af
	reti
