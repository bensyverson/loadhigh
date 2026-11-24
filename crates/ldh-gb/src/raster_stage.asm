; Raster bands' staged head (raster.asm; 06 ▸ VBlank handler), ahead of
; runtime.asm, whose VBlank applies it inline. Main code stages a frame's
; head as it publishes the frame (raster.asm ▸ RasterStage, into
; wRasterStage); the VBlank that takes the frame applies it right after
; the drain, and main code then keeps it for lag frames (wRasterKept).
; Both blocks are RS_SIZE bytes in RASTER_APPLY's order, which the
; lowering places (ldh-lower raster.rs ▸ HANDLER_WORDS). Fields an axis
; or the camera does not use are skipped.

DEF RS_LYC EQU 0        ; LYC: the next entry's line
DEF RS_STAT EQU 1       ; STAT's source: LYC, or HBlank for lines
DEF RS_NX EQU 2         ; hRasterNX, hRasterNY: line 1's values
DEF RS_NY EQU 3
DEF RS_JUMP EQU 4       ; hRasterJump's target, low byte first
DEF RS_PX EQU 6         ; hRasterPX, hRasterPY: the pages shown
DEF RS_PY EQU 7
IF DEF(RASTER_S)
; A `show` band's fields, from line 1's LCDC byte on: hRasterNS, the byte
; a line's HBlank writes for the next line, and hRasterPS, the page shown.
; Line 0's LCDC is the last field, written by the VBlank with line 0's
; scroll (raster.rs ▸ head; raster_show.rs).
DEF RS_NS EQU 8
DEF RS_PS EQU 9
DEF RS_S EQU 2
ELSE
DEF RS_S EQU 0
ENDC
DEF RS_IDX EQU 8 + RS_S ; wRasterIdx: the lines' next and end
DEF RS_AFTER EQU 10 + RS_S ; wRasterAfter: the entry after the lines
DEF RS_CAM EQU 12 + RS_S ; wRasterCam: the camera's scroll
DEF RS_L0 EQU 14 + RS_S ; line 0's SCX and SCY
IF DEF(RASTER_S)
DEF RS_L0S EQU 16 + RS_S ; line 0's LCDC
DEF RS_SIZE EQU 19
ELSE
DEF RS_SIZE EQU 16
ENDC

; The staged head at HL armed: the STAT source first, its spurious
; request cleared, so the arming lands as soon after the drain as it can,
; then what the handlers read. It runs with interrupts off, so no handler
; sees it half done, and the first runs after the VBlank's reti. A and
; HL die.
MACRO RASTER_APPLY
	ld a, [hl+]
	ldh [rLYC], a
	ld a, [hl+]
	ldh [rSTAT], a          ; a DMG STAT write raises a spurious request
	ldh a, [rIF]
	res 1, a
	ldh [rIF], a
	ld a, [hl+]
	ldh [hRasterNX], a
	ld a, [hl+]
	ldh [hRasterNY], a
	ld a, [hl+]
	ldh [hRasterJump + 1], a
	ld a, [hl+]
	ldh [hRasterJump + 2], a
IF DEF(RASTER_X)
	ld a, [hl+]
	ldh [hRasterPX], a
ELSE
	inc hl
ENDC
IF DEF(RASTER_Y)
	ld a, [hl+]
	ldh [hRasterPY], a
ELSE
	inc hl
ENDC
IF DEF(RASTER_S)
	ld a, [hl+]
	ldh [hRasterNS], a
	ld a, [hl+]
	ldh [hRasterPS], a
ENDC
	ld a, [hl+]
	ld [wRasterIdx], a
	ld a, [hl+]
	ld [wRasterIdx + 1], a
	ld a, [hl+]
	ld [wRasterAfter], a
	ld a, [hl+]
	ld [wRasterAfter + 1], a
IF DEF(CAMERA)
	ld a, [hl+]
	ld [wRasterCam], a
	ld a, [hl]
	ld [wRasterCam + 1], a
ENDC
ENDM
