; Spike S12: the music app's band view, moving (project/2026-11-10-spike-s12-band-view.md).
;
; The background holds the banner and the four piano rolls; every creature is
; eight 8x16 sprites, so it can drop a pixel on the beat. A sprite has three
; shades and a transparent one: a creature's lightest shade is left
; transparent and shows the row's ground, which is that shade, except in the
; selected row, whose ground is darker; there eight more sprites (OAM 0-7)
; lay the lightest shade back over it. All data is in gen.inc, made by
; convert.py.

include "hardware.inc"
include "gen.inc"                     ; made by convert.py; opens its own section

DEF STEP_LEN EQU 1911           ; a step in 1/256 frames: 59.7275 fps / (120 bpm x 4 steps / 60 s) = 7.466 frames
DEF NO_COL EQU $FF              ; wLitCol before the playhead is first drawn
DEF Q_NONE EQU 0                ; wQueue: what the next VBlank writes to VRAM
DEF Q_POINTS EQU 1              ;   wPointCount (address, tile) pairs from wPoints
DEF Q_ROW EQU 2                 ;   one row's 4 x 20 tiles from wRowBuf
DEF MAX_POINTS EQU 40
DEF ROW_Y0 EQU 16               ; the first row's top line
DEF MAP_ROW0 EQU 2              ; the first row's first tile row
DEF ROLL_COL EQU 4              ; the roll's first tile column
DEF CREATURE_OAM EQU 8          ; OAM 0-7 are the selected creature's overlay


SECTION "Restart vectors", ROM0[$0000]
	ds $40, $FF

SECTION "VBlank vector", ROM0[$0040]
	jp VBlank

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "Start", ROM0

Start:
	di
	ld sp, $E000
.waitVBlank
	ldh a, [rLY]
	cp LY_VBLANK
	jr c, .waitVBlank
	xor a
	ldh [rLCDC], a

	ld hl, $C000                ; WRAM holds garbage at power-on
	ld bc, $2000 - $100          ; not the stack's page: ClearMem's own return address is there
	call ClearMem
	call CopyOAMDMA

	ld hl, $8000
	ld de, SpriteTiles
	ld bc, SpriteTiles_end - SpriteTiles
	call CopyMem
	ld hl, $9000                ; BG tiles 0-127 at $9000, 128-255 at $8800 (LCDC_BLOCK21)
	ld de, BgTiles
IF BG_TILE_COUNT > 128
	ld bc, 128 * 16
	call CopyMem
	ld hl, $8800
	ld bc, (BG_TILE_COUNT - 128) * 16
ELSE
	ld bc, BG_TILE_COUNT * 16
ENDC
	call CopyMem

	ld a, %0010                 ; Bun sits out, as in the mockup
	ld [wMuted], a
	ld a, NO_COL
	ld [wLitCol], a
	ld a, 1
	ld [wStepNew], a            ; sound step 0 and draw its playhead on the first frame

	ld hl, TILEMAP0             ; the banner
	ld de, BannerMaps
	ld bc, 20
	call CopyMem
	ld hl, TILEMAP0 + 32
	ld bc, 20
	call CopyMem
	xor a
.rows
	push af
	call BuildRow
	call CopyRowBuf
	pop af
	inc a
	cp 4
	jr nz, .rows

	ld a, %11_10_01_00
	ldh [rBGP], a
	ldh [rOBP0], a
	xor a                       ; OBP1, the overlay: its one color is the lightest shade
	ldh [rOBP1], a
	ldh [rSCX], a
	ldh [rSCY], a
	call SoundInit

	ld a, LCDC_ON | LCDC_BG_ON | LCDC_OBJ_ON | LCDC_OBJ_16 | LCDC_BLOCK21 | LCDC_BG_9800
	ldh [rLCDC], a
	ld a, IE_VBLANK
	ldh [rIE], a
	xor a
	ldh [rIF], a
	ei

MainLoop:
	ld a, [wFrame]
	ld b, a
.wait
	halt
	nop
	ld a, [wFrame]
	cp b
	jr z, .wait
MainWork::
	call ReadPad
	call HandleButtons
	call AdvanceTime
	call BuildSprites
	call QueueVram
MainDone::
	jr MainLoop

; ---------------------------------------------------------------------------
; VBlank: shadow OAM to OAM, then the one queued VRAM job, then count the frame.

VBlank:
	push af
	push bc
	push de
	push hl
	ld a, HIGH(wShadowOAM)
	call hOAMDMA
	ld a, [wQueue]
	cp Q_POINTS
	jr z, .points
	cp Q_ROW
	jr nz, .count
	call CopyRowBuf
	jr .clear
.points
	ld a, [wPointCount]
	and a
	jr z, .clear
	ld b, a
	ld hl, wPoints
.point
	ld a, [hli]
	ld e, a
	ld a, [hli]
	ld d, a
	ld a, [hli]
	ld [de], a
	dec b
	jr nz, .point
.clear
	xor a
	ld [wQueue], a
.count
	ld hl, wFrame
	inc [hl]
	jr nz, .done
	inc hl
	inc [hl]
.done
VBlankDone::
	pop hl
	pop de
	pop bc
	pop af
	reti

; ---------------------------------------------------------------------------
; Input

; wPad: buttons held (A, B, Select, Start in bits 0-3; Right, Left, Up, Down
; in 4-7); wPressed: those newly pressed this frame.
ReadPad:
	ld a, JOYP_GET_CTRL_PAD
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	swap a
	ld b, a
	ld a, JOYP_GET_BUTTONS
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	or b
	ld b, a
	ld a, JOYP_GET_NONE
	ldh [rP1], a
	ld a, [wPad]
	cpl
	and b
	ld [wPressed], a
	ld a, b
	ld [wPad], a
	ret

HandleButtons:
	ld a, [wPressed]
	bit B_PAD_START, a
	call nz, TogglePause
	ld a, [wPressed]
	bit B_PAD_UP, a
	jr z, .notUp
	ld a, [wSel]
	and a
	jr z, .notUp
	call MarkDirty
	dec a
	ld [wSel], a
	call MarkDirty
.notUp
	ld a, [wPressed]
	bit B_PAD_DOWN, a
	jr z, .notDown
	ld a, [wSel]
	cp 3
	jr z, .notDown
	call MarkDirty
	inc a
	ld [wSel], a
	call MarkDirty
.notDown
	ld a, [wPressed]
	bit B_PAD_A, a
	jr z, .notA
	ld a, [wSel]                ; bring it in: it sounds from its next note
	call BitOf
	cpl
	ld b, a
	ld a, [wMuted]
	and b
	ld [wMuted], a
	ld a, [wSel]
	call MarkDirty
.notA
	ld a, [wPressed]
	bit B_PAD_B, a
	ret z
	ld a, [wSel]                ; sit it out
	call BitOf
	ld b, a
	ld a, [wMuted]
	or b
	ld [wMuted], a
	ld a, [wSel]
	call MarkDirty
	jp SilenceVoice

TogglePause:
	ld a, 1
	ld [wBannerDirty], a
	ld a, [wPaused]
	xor 1
	ld [wPaused], a
	jp nz, SilenceAll
	xor a                       ; resume: start the current step over
	ld [wAcc], a
	ld [wAcc + 1], a
	inc a
	ld [wStepNew], a
	ret

; Marks row A for redrawing; keeps A.
MarkDirty:
	push af
	call BitOf
	ld b, a
	ld a, [wDirty]
	or b
	ld [wDirty], a
	pop af
	ret

; A = 0-7 -> A = 1 << A; keeps BC, DE, HL.
BitOf:
	push hl
	ld hl, Bits
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	pop hl
	ret

Bits:
	db 1, 2, 4, 8, 16, 32, 64, 128

; ---------------------------------------------------------------------------
; Time: a step every STEP_LEN/256 frames while playing.

AdvanceTime:
	ld a, [wPaused]
	and a
	ret nz
	ld a, [wStepNew]
	and a
	jp nz, PlayStep             ; the first step, or a resume
	ld hl, wAcc
	ld a, [hli]
	ld h, [hl]
	ld l, a
	inc h                       ; one frame more
	ld a, l
	sub LOW(STEP_LEN)
	ld e, a
	ld a, h
	sbc HIGH(STEP_LEN)
	ld d, a
	jr c, .store
	ld h, d
	ld l, e
	ld a, [wStep]
	inc a
	and 15
	ld [wStep], a
	ld a, 1
	ld [wStepNew], a
.store
	ld a, l
	ld [wAcc], a
	ld a, h
	ld [wAcc + 1], a
	ld a, [wStepNew]
	and a
	ret z
	jp PlayStep

; ---------------------------------------------------------------------------
; Sprites: each creature's eight, then the selected one's overlay in OAM 0-7.

BuildSprites:
	ld hl, wShadowOAM + CREATURE_OAM * 4
	xor a
	ld [wI], a
.creature
	call IsPlaying
	ld [wPlaying], a
	and a
	jr z, .rest
	push hl
	ld a, [wI]                  ; sing on the steps its SingMasks bit is set
	add a
	ld e, a
	ld d, 0
	ld hl, SingMasks
	add hl, de
	ld a, [wStep]
	cp 8
	jr c, .low
	inc hl
	sub 8
.low
	ld c, [hl]
	and a
	jr z, .shifted
.shift
	srl c
	dec a
	jr nz, .shift
.shifted
	ld a, c
	and 1
	pop hl
	jr .pose
.rest
	xor a
.pose
	ld b, a                     ; DE = CreatureTiles + (creature * 2 + pose) * 16
	ld a, [wI]
	add a
	add b
	swap a
	ld e, a
	ld d, 0
	push hl
	ld hl, CreatureTiles
	add hl, de
	ld d, h
	ld e, l
	pop hl
	ld a, [wPlaying]            ; the bop: one pixel down for the first half of each beat
	and a
	jr z, .up
	ld a, [wStep]
	and 2
	jr nz, .up
	ld b, 1
	jr .top
.up
	ld b, 0
.top
	ld a, [wI]                  ; B = OAM Y of the top sprites
	swap a
	add a
	add ROW_Y0 + OAM_Y_OFS
	add b
	ld b, a
	ld c, 0
.sprite
	ld a, c
	and 4
	add a
	add a
	add b
	ld [hli], a
	ld a, c
	and 3
	add a
	add a
	add a
	add OAM_X_OFS
	ld [hli], a
	ld a, [de]
	inc de
	ld [hli], a
	xor a
	ld [hli], a
	inc c
	ld a, c
	cp 8
	jr nz, .sprite
	ld a, [wSel]
	ld c, a
	ld a, [wI]
	cp c
	jr nz, .next
	push hl
	ld hl, wShadowOAM
	ld c, 0
.overlay
	ld a, [de]
	inc de
	cp $FF
	jr nz, .show
	xor a                       ; no lightest shade in this 8x16 cell: hide the sprite
	ld [hli], a
	ld [hli], a
	ld [hli], a
	ld [hli], a
	jr .nextOverlay
.show
	push af
	ld a, c
	and 4
	add a
	add a
	add b
	ld [hli], a
	ld a, c
	and 3
	add a
	add a
	add a
	add OAM_X_OFS
	ld [hli], a
	pop af
	ld [hli], a
	ld a, OAM_PAL1
	ld [hli], a
.nextOverlay
	inc c
	ld a, c
	cp 8
	jr nz, .overlay
	pop hl
.next
	ld a, [wI]
	inc a
	ld [wI], a
	cp 4
	jp nz, .creature
	ret

; A = 1 if creature wI is playing (not paused, not sitting out), else 0.
IsPlaying:
	ld a, [wPaused]
	and a
	jr nz, .no
	ld a, [wI]
	call BitOf
	ld b, a
	ld a, [wMuted]
	and b
	jr nz, .no
	ld a, 1
	ret
.no
	xor a
	ret

; ---------------------------------------------------------------------------
; VRAM jobs, one a frame: the playhead's move, else one dirty row, else the
; play mark.

QueueVram:
	ld a, [wStepNew]
	and a
	jr z, .notStep
	xor a
	ld [wStepNew], a
	ld [wPointCount], a
	ld a, [wLitCol]
	cp NO_COL
	jr z, .light
	ld [wCol], a
	ld c, 0
	call AddColumnPoints
.light
	ld a, [wStep]
	ld [wCol], a
	ld [wLitCol], a
	ld c, 1
	call AddColumnPoints
	ld a, Q_POINTS
	ld [wQueue], a
	ret
.notStep
	ld a, [wDirty]
	and a
	jr z, .notRow
	ld b, 0
.find
	rrca
	jr c, .found
	inc b
	jr .find
.found
	ld a, b
	call BitOf
	cpl
	ld c, a
	ld a, [wDirty]
	and c
	ld [wDirty], a
	ld a, b
	call BuildRow
	ld a, Q_ROW
	ld [wQueue], a
	ret
.notRow
	ld a, [wBannerDirty]
	and a
	ret z
	xor a
	ld [wBannerDirty], a
	ld [wPointCount], a
	ld hl, BannerMaps + 16      ; the play mark: banner tile columns 16-17, rows 0-1
	ld a, [wPaused]
	and a
	jr z, .mark
	ld hl, BannerMaps + 40 + 16
.mark
	ld de, TILEMAP0 + 16
	call .two
	ld a, l
	add 18
	ld l, a
	adc h
	sub l
	ld h, a
	ld de, TILEMAP0 + 32 + 16
	call .two
	ld a, Q_POINTS
	ld [wQueue], a
	ret
.two
	ld a, [hli]
	call AddPoint
	inc de
	ld a, [hli]
	jp AddPoint

; A = row, C = lit (0 or 1) -> HL = that row's 4 x 20 map in RowMaps for its
; current state. Keeps C.
RowMapPtr:
	ld [wTmpRow], a
	add a
	add a
	add a
	or c
	ld b, a
	ld a, [wSel]
	ld d, a
	ld a, [wTmpRow]
	cp d
	jr nz, .notSel
	set 2, b
.notSel
	call BitOf
	ld d, a
	ld a, [wMuted]
	and d
	jr z, .notMuted
	set 1, b
.notMuted
	ld l, b                     ; HL = RowMaps + B * 80
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld d, h
	ld e, l
	add hl, hl
	add hl, hl
	add hl, de
	ld de, RowMaps
	add hl, de
	ret

; C = lit: queues the 16 tiles of playhead column wCol, all four rows.
AddColumnPoints:
	xor a
	ld [wRow], a
.row
	ld a, [wRow]
	call RowMapPtr
	ld a, [wCol]
	add ROLL_COL
	ld e, a
	ld d, 0
	add hl, de
	push hl
	ld a, [wRow]                ; DE = TILEMAP0 + (MAP_ROW0 + 4 * row) * 32 + ROLL_COL + col
	add a
	add a
	add MAP_ROW0
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld d, 0
	ld a, [wCol]
	add ROLL_COL
	ld e, a
	add hl, de
	ld de, TILEMAP0
	add hl, de
	ld d, h
	ld e, l
	pop hl
	ld b, 4
.tileRow
	ld a, [hl]
	call AddPoint
	ld a, l
	add 20
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, e
	add 32
	ld e, a
	adc d
	sub e
	ld d, a
	dec b
	jr nz, .tileRow
	ld a, [wRow]
	inc a
	ld [wRow], a
	cp 4
	jr nz, .row
	ret

; DE = VRAM address, A = tile: appends a point. Keeps BC, DE, HL.
AddPoint:
	push hl
	push bc
	ld c, a
	ld a, [wPointCount]
	ld b, a
	inc a
	ld [wPointCount], a
	ld a, b
	add a
	add b
	ld hl, wPoints
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, e
	ld [hli], a
	ld a, d
	ld [hli], a
	ld [hl], c
	pop bc
	pop hl
	ret

; A = row: fills wRowBuf with its tiles, the playhead's column lit, and
; wRowDest with where they go.
BuildRow:
	ld [wBuildRow], a
	ld c, 0
	call RowMapPtr
	ld de, wRowBuf
	ld b, 80
.copy
	ld a, [hli]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	ld a, [wLitCol]
	cp NO_COL
	jr z, .dest
	ld a, [wBuildRow]
	ld c, 1
	call RowMapPtr
	ld a, [wLitCol]
	add ROLL_COL
	ld e, a
	ld d, 0
	add hl, de
	push hl
	ld hl, wRowBuf
	add hl, de
	ld d, h
	ld e, l
	pop hl
	ld b, 4
.lit
	ld a, [hl]
	ld [de], a
	ld a, l
	add 20
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, e
	add 20
	ld e, a
	adc d
	sub e
	ld d, a
	dec b
	jr nz, .lit
.dest
	ld a, [wBuildRow]
	add a
	add a
	add MAP_ROW0
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld de, TILEMAP0
	add hl, de
	ld a, l
	ld [wRowDest], a
	ld a, h
	ld [wRowDest + 1], a
	ret

; Writes wRowBuf to the map at wRowDest: VBlank or LCD off only.
CopyRowBuf:
	ld a, [wRowDest]
	ld e, a
	ld a, [wRowDest + 1]
	ld d, a
	ld hl, wRowBuf
	ld c, 4
.tileRow
	REPT 20                     ; unrolled: this runs in VBlank
	ld a, [hli]
	ld [de], a
	inc e                       ; a map row starts 32-aligned, so E never carries here
	ENDR
	ld a, e
	add 12
	ld e, a
	adc d
	sub e
	ld d, a
	dec c
	jr nz, .tileRow
	ret

; ---------------------------------------------------------------------------
; Memory helpers

; Writes BC zero bytes from HL.
ClearMem:
	xor a
	ld [hli], a
	dec bc
	ld a, b
	or c
	jr nz, ClearMem
	ret

; Copies BC bytes from DE to HL.
CopyMem:
	ld a, [de]
	ld [hli], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, CopyMem
	ret


; ---------------------------------------------------------------------------

SECTION "Variables", WRAM0

wFrame:: dw                     ; VBlanks since the LCD came on
wPad: db
wPressed: db
wStep:: db                      ; the playhead's step, 0-15
wStepNew: db                    ; nonzero: the step just began (sound it, move the playhead)
wAcc: dw                        ; 1/256 frames into the step
wPaused:: db
wSel:: db                       ; the selected row
wMuted:: db                     ; a bit per row: sitting out
wDirty: db                      ; a bit per row: redraw it
wBannerDirty: db
wLitCol:: db                    ; the step whose column is lit on screen
wQueue: db
wPointCount: db
wPoints: ds 3 * MAX_POINTS
wRowDest: dw
wRowBuf: ds 80
wI: db
wPlaying: db
wRow: db
wCol: db
wTmpRow: db
wBuildRow: db

SECTION "Shadow OAM", WRAM0, ALIGN[8]

wShadowOAM:: ds OAM_SIZE
