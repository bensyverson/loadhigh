; Raster bands (04 §7 ▸ Raster bands; 06 ▸ Interrupts ▸ STAT handler, ▸
; Band fill; spike S3(c)'s handler, spikes/s3/include/hwstat.inc). Each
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
; frame taken that a fill preceded swaps them (RasterTake, after the
; VBlank's drain or in queue.asm ▸ FlushPublished), so a lag frame keeps
; showing the pages it showed. Each VBlank with the display on rearms
; the schedule for the next frame: only line 0's scroll before the drain
; (RasterShow, from what RasterStage staged as main code published the
; frame; RasterFrame on a lag frame), the rest after it (RasterTake,
; RasterArm), so the drain starts nearly where B was measured to start
; (patterns.md Errata 303, 311 and 312; 06 ▸ VBlank handler). A scene's window
; splits are entries of its schedule (raster.rs ▸ merged). Which scene is
; shown moves with the pages: a scene start stages its index
; (wRasterNext) and RasterTake shows it, so a lag frame after a seamless
; start shows the old scene's schedule over the old scene's pages (review
; rv187 F1).
;
; Each stretch's entry is its own code (raster.rs ▸ data), so it loads
; only what its axes need, from the shown pages or the camera's scroll,
; and reaches its wait for the line's HBlank about 30 M-cycles after the
; LYC interrupt: an entry has little more than a line between the
; interrupt and its HBlank's end. After its two writes it sets the
; stretch's lines (wRasterIdx, the next line and the stretch's end, the
; handler, and in wRasterAfter the next entry, which RasterLast puts back
; in the jump) and the next entry's line in LYC. A scene's head
; (RasterStage<scene>, RasterArm<scene>) applies its line-0 stretch the
; same way from the VBlank, with no wait. An entry that also makes a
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
ENDC
IF DEF(RASTER_Y)
	ld a, HIGH(wRasterY)
	ldh [hRasterPY], a
ENDC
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

; A published frame taken (runtime.asm's VBlank step 2, before the drain;
; queue.asm ▸ FlushPublished): line 0's scroll staged for it. A dies.
RasterShow:
	ld a, [wRasterL0]
	ldh [rSCX], a
	ld a, [wRasterL0 + 1]
	ldh [rSCY], a
	ret

; After the take's arming (RasterArm), the display on: line 0's scroll
; kept for a lag frame (RasterFrame). A dies.
RasterKeep:
	ld a, [wRasterL0]
	ld [wRasterS0], a
	ld a, [wRasterL0 + 1]
	ld [wRasterS0 + 1], a
	ret

; The rest of the take, after the drain: the frame's scene's schedule,
; its camera scroll kept for the schedule, and the pages a fill wrote
; shown, all the arming reads. A dies.
RasterTake:
	ld a, [wRasterNext]
	ld [wRasterScene], a
IF DEF(CAMERA)
	ldh a, [hCamScx]
	ld [wRasterCam], a
	ldh a, [hCamScy]
	ld [wRasterCam + 1], a
ENDC
	ld a, [wBandSwap]
	and a
	ret z
	xor a
	ld [wBandSwap], a
IF DEF(RASTER_X)
	ldh a, [hRasterPX]
	xor 1
	ldh [hRasterPX], a
ENDC
IF DEF(RASTER_Y)
	ldh a, [hRasterPY]
	xor 1
	ldh [hRasterPY], a
ENDC
	ret

; Main code, as a frame is published (queue.asm ▸ Publish, whose callers
; keep no register across it): the line 0 scroll it will show, staged
; (raster.rs ▸ head). A, B, C, D, H and L die.
RasterStage:
	ld a, [wBandSwap]       ; 1 when the take will swap the pages
	ld d, a
	ld a, [wRasterNext]
	ld hl, RasterStages
	jp RasterCall.scene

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

; A lag frame, or the display turning on, interrupts off: line 0's
; scroll the last frame taken showed. A dies.
RasterFrame:
	ld a, [wRasterS0]
	ldh [rSCX], a
	ld a, [wRasterS0 + 1]
	ldh [rSCY], a
	ret

; After the drain (06 ▸ VBlank handler), or before the display turns on:
; the shown scene's schedule armed for the frame (RasterArm<scene>), the
; first entry's line or line 0's HBlank source. A, B, C, H and L die.
RasterArm:
	ld hl, RasterArms
	jp RasterCall

; Calls the shown scene's routine (.scene: scene A's) from the table at
; HL. A, B, C, H and L die.
RasterCall:
	ld a, [wRasterScene]
.scene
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
