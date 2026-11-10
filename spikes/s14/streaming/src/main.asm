; Spike S14: a streamed screen change and a change of flair by parts, on spike
; S12's band view, while the song plays (project/2026-11-10-spike-s14-streaming.md).
;
; Every VRAM write goes through the write queue (queue.asm). A tick reads the
; buttons, steps the song, appends its writes under the budget, builds shadow
; OAM and the palette shadows, and publishes; the VBlank handler then copies
; OAM, applies the palettes and drains the queue.
;
; Select fades out over 4 ticks, streams the other screen's tiles and then its
; map with the LCD on, and fades in over 4 ticks; the song steps every tick
; throughout. A, B and Start change Froggy's hat, trick and who: the tiles
; whose version changed are queued and land in VBlank. All data is in gen.inc,
; made by convert.py.

include "hardware.inc"
include "gen.inc"                     ; made by convert.py; opens its own sections

DEF STEP_LEN EQU 1911           ; a step in 1/256 frames (spike S12): 7.466 frames
DEF NO_COL EQU $FF
DEF ROW_Y0 EQU 16
DEF MAP_ROW0 EQU 2
DEF ROLL_COL EQU 4
DEF CREATURE_OAM EQU 8

DEF MODE_BAND EQU 0             ; the band view shows
DEF MODE_OPT EQU 1              ; Song Options shows
DEF MODE_FADEOUT EQU 2
DEF MODE_STREAM EQU 3           ; tiles, then the map, through the queue; the screen is blank
DEF MODE_FADEIN EQU 4
DEF SCREEN_BAND EQU 0
DEF SCREEN_OPT EQU 1
DEF FADE_TICKS EQU 4
DEF PAL_NORMAL EQU %11_10_01_00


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

	ld hl, $C000
	ld bc, $2000 - $100
	call ClearMem
	call CopyOAMDMA

	ld hl, $8000 + FROGGY_TILES * 16    ; the other creatures' sprite tiles
	ld de, SpriteTiles
	ld bc, SpriteTiles_end - SpriteTiles
	call CopyMem
	call FlairInit                      ; Froggy's tiles for his first look
	ld hl, $9000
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
	ld hl, TILEMAP0
	ld de, BandMap
	ld b, 18
.mapRow
	push bc
	ld bc, 20
	call CopyMem
	ld bc, 12
	add hl, bc
	pop bc
	dec b
	jr nz, .mapRow

	ld a, MUTED_MASK
	ld [wMuted], a
	ld a, SEL_ROW
	ld [wSel], a
	ld a, NO_COL
	ld [wLitCol], a
	ld [wClearCol], a
	ld a, 1
	ld [wStepNew], a            ; sound step 0 on the first tick
	ld a, PAL_NORMAL
	ld [wBGP], a
	ld [wOBP0], a
	ldh [rBGP], a
	ldh [rOBP0], a
	xor a
	ldh [rOBP1], a              ; the selected creature's overlay: the lightest shade
	ldh [rSCX], a
	ldh [rSCY], a
	ldh [hReady], a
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
	call AdvanceTime            ; first, so the song's writes fall at the same point of every tick
	xor a
	ld [wStepNew], a
	call QBegin
	call HandleButtons
	call Playhead
	call ScreenChange
	call FlairStep
	call BuildSprites
MainDone::
	ld a, 1
	ldh [hReady], a             ; publish the tick
	jr MainLoop

; ---------------------------------------------------------------------------
; VBlank: for a published tick, shadow OAM to OAM, the palettes, the queue.

VBlank:
	push af
	push bc
	push de
	push hl
	ldh a, [hReady]
	and a
	jr z, VBlankCount
	ld a, HIGH(wShadowOAM)
	call hOAMDMA
	ld a, [wBGP]
	ldh [rBGP], a
	ld a, [wOBP0]
	ldh [rOBP0], a
	call QDrain
VBlankDrained::
	xor a
	ldh [hReady], a
VBlankCount:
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
	bit B_PAD_SELECT, a
	call nz, StartChange
	ld a, [wMode]
	cp MODE_BAND
	ret nz
	ld a, [wPressed]
	and PAD_A | PAD_B | PAD_START
	ret z
	ld c, a
	bit B_PAD_A, c
	jr z, .notA
	ld hl, wHat
	ld b, N_HAT
	call Cycle
	ld hl, PartTilesHat
	call FlairMark
.notA
	bit B_PAD_B, c
	jr z, .notB
	ld hl, wTrick
	ld b, N_TRICK
	call Cycle
	ld hl, PartTilesTrick
	call FlairMark
.notB
	bit B_PAD_START, c
	jr z, .notStart
	ld hl, wWho
	ld b, N_WHO
	call Cycle
	ld hl, PartTilesWho
	call FlairMark
.notStart
	ld a, 1                     ; a new look: queue what changed, from this tick
	ld [wFlairDirty], a
	xor a
	ld [wFlairCount], a
	ld [wFlairDone], a
	ld [wFlairDone + 1], a
	ld a, [wFrame]
	ld [wFlairStart], a
	ld a, [wFrame + 1]
	ld [wFlairStart + 1], a
	ret

; [HL] = ([HL] + 1) mod B. Keeps C.
Cycle:
	ld a, [hl]
	inc a
	cp b
	jr c, .store
	xor a
.store
	ld [hl], a
	ret

StartChange:
	ld a, [wMode]
	cp MODE_BAND
	ld b, SCREEN_OPT
	jr z, .go
	cp MODE_OPT
	ret nz                      ; a change is under way
	ld b, SCREEN_BAND
.go
	ld a, b
	ld [wTarget], a
	ld a, MODE_FADEOUT
	ld [wMode], a
	xor a
	ld [wFadeStep], a
	ld [wChangeDone], a
	ld [wChangeDone + 1], a
	ld a, [wFrame]
	ld [wChangeStart], a
	ld a, [wFrame + 1]
	ld [wChangeStart + 1], a
	ret

; ---------------------------------------------------------------------------
; Time: a step every STEP_LEN/256 frames (spike S12).

AdvanceTime:
	ld a, [wStepNew]
	and a
	jp nz, PlayStep             ; the first step
	ld hl, wAcc
	ld a, [hli]
	ld h, [hl]
	ld l, a
	inc h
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
; The screen change

ScreenChange:
	ld a, [wMode]
	cp MODE_FADEOUT
	jr z, .fadeOut
	cp MODE_STREAM
	jp z, StreamStep
	cp MODE_FADEIN
	ret nz
	ld hl, FadeIn
	call FadeTick
	ret nz
	ld a, [wTarget]             ; whole: the new screen shows from the next frame
	and a
	ld a, MODE_BAND
	jr z, .mode
	ld a, MODE_OPT
.mode
	ld [wMode], a
	ld hl, wFrame
	ld a, [hli]
	ld h, [hl]
	ld l, a
	inc hl
	ld a, l
	ld [wChangeDone], a
	ld a, h
	ld [wChangeDone + 1], a
	ret
.fadeOut
	ld hl, FadeOut
	call FadeTick
	ret nz
	ld a, MODE_STREAM           ; blank: the new screen's first tick is the next
	ld [wMode], a
	ld a, NO_COL
	ld [wLitCol], a
	ld [wClearCol], a
	xor a
	ld [wMapRow], a
	ld a, [wTarget]
	ld [wShown], a
	and a
	jr nz, .toOpt
	ld hl, ToBand
	ld a, TO_BAND_COUNT
	ld de, BandMap
	jr .set
.toOpt
	ld hl, ToOpt
	ld a, TO_OPT_COUNT
	ld de, OptMap
.set
	ld [wStreamLeft], a
	ld a, l
	ld [wStreamPtr], a
	ld a, h
	ld [wStreamPtr + 1], a
	ld a, e
	ld [wMapSrc], a
	ld a, d
	ld [wMapSrc + 1], a
	ret

; HL = a fade table: the next step's palette into the shadows; Z after the last.
FadeTick:
	ld a, [wFadeStep]
	ld e, a
	inc a
	ld [wFadeStep], a
	ld d, 0
	add hl, de
	ld a, [hl]
	ld [wBGP], a
	ld [wOBP0], a
	ld a, [wFadeStep]
	cp FADE_TICKS
	ret

; Queues as many of the new screen's tiles, then map rows, as fit this tick.
StreamStep:
	ld a, [wStreamLeft]
	and a
	jr z, .map
.tile
	ld hl, wStreamPtr
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld a, [hli]
	ld e, a
	ld a, [hli]
	ld d, a
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld c, 16
	call QAppend
	ret c                       ; this tick's budget is spent
	ld hl, wStreamPtr
	ld a, [hl]
	add 4
	ld [hli], a
	ld a, [hl]
	adc 0
	ld [hl], a
	ld hl, wStreamTiles
	inc [hl]
	jr nz, .counted
	inc hl
	inc [hl]
.counted
	ld hl, wStreamLeft
	dec [hl]
	jr nz, .tile
.map
	ld a, [wMapRow]
	cp 18
	jr z, .done
	ld l, a                     ; DE = TILEMAP0 + row * 32
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ld de, TILEMAP0
	add hl, de
	push hl
	ld a, [wMapRow]             ; HL = map + row * 20
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	ld d, h
	ld e, l
	add hl, hl
	add hl, hl
	add hl, de
	ld a, [wMapSrc]
	ld e, a
	ld a, [wMapSrc + 1]
	ld d, a
	add hl, de
	pop de
	ld c, 20
	call QAppend
	ret c
	ld hl, wMapRow
	inc [hl]
	jr .map
.done
	ld a, MODE_FADEIN
	ld [wMode], a
	xor a
	ld [wFadeStep], a
	ret

; ---------------------------------------------------------------------------
; The playhead: the new column lit in one tick, the old one cleared in the
; next, 16 one-byte entries (96 charged) each (spike S13 ▸ What the write
; budget says).

Playhead:
	ld a, [wShown]
	cp SCREEN_BAND
	ret nz
	ld a, [wMode]
	cp MODE_STREAM
	ret z
	ld a, [wClearCol]
	cp NO_COL
	jr z, .light
	ld [wCol], a
	ld c, 0
	call AddColumnPoints
	ld a, NO_COL
	ld [wClearCol], a
	ret
.light
	ld a, [wStep]
	ld b, a
	ld a, [wLitCol]
	cp b
	ret z
	ld [wClearCol], a
	ld a, b
	ld [wLitCol], a
	ld [wCol], a
	ld c, 1
	jp AddColumnPoints

; A = row, C = lit -> HL = that row's 4 x 20 map in RowMaps. Keeps C.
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
	ld l, b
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

; C = lit: queues the 16 cells of column wCol, all four rows.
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
	ld a, [wRow]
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
	call QAppendByte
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
; Flair: Froggy's row's tiles by parts

; wT = tile -> HL = its version for the current look (FlairTable: dw versions;
; db who, hat and trick strides).
FlairPtr:
	ld a, [wT]
	ld l, a
	ld h, 0
	ld d, h
	ld e, l
	add hl, hl
	add hl, hl
	add hl, de
	ld de, FlairTable
	add hl, de
	ld a, [hli]
	ld e, a
	ld a, [hli]
	ld d, a
	push de
	ld c, 0
	ld a, [hli]
	ld b, a
	ld a, [wWho]
	call MulAdd
	ld a, [hli]
	ld b, a
	ld a, [wHat]
	call MulAdd
	ld a, [hl]
	ld b, a
	ld a, [wTrick]
	call MulAdd
	ld l, c
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	pop de
	add hl, de
	ret

; C += A * B. Trashes A, D.
MulAdd:
	and a
	ret z
.add
	ld d, a
	ld a, c
	add b
	ld c, a
	ld a, d
	dec a
	jr nz, .add
	ret

; wT = tile -> HL = its byte in wFlairPend.
FlairPendPtr:
	ld a, [wT]
	add LOW(wFlairPend)
	ld l, a
	ld a, 0
	adc HIGH(wFlairPend)
	ld h, a
	ret

; wT = tile -> HL = its VRAM address, $8000 + t * 16. Keeps DE.
FlairDest:
	ld a, [wT]
	ld l, a
	ld h, $80 >> 4
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ret

; HL = a part's tile list (PartTiles*: a count, then tiles): those tiles are
; the ones whose version changes with the part, so mark them pending. Keeps C.
FlairMark::
	ld a, [hli]
	and a
	jr z, FlairMarkDone
	ld b, a
.tile
	ld a, [hli]
	add LOW(wFlairPend)
	ld e, a
	ld a, 0
	adc HIGH(wFlairPend)
	ld d, a
	ld a, 1
	ld [de], a
	dec b
	jr nz, .tile
FlairMarkDone::
	ret

; LCD off: every tile of Froggy's row for the first look, straight to VRAM.
FlairInit:
	xor a
	ld [wT], a
.tile
	call FlairPtr
	ld d, h
	ld e, l
	call FlairDest
	ld bc, 16
	call CopyMem
	ld hl, wT
	inc [hl]
	ld a, [hl]
	cp FROGGY_TILES
	jr nz, .tile
	ret

; Queues each pending tile's version for the current look while the budget
; lasts; once none is pending, the look is whole after this tick's VBlank.
FlairStep:
	ld a, [wMode]
	cp MODE_BAND
	ret nz
	ld a, [wFlairDirty]
	and a
	ret z
FlairScan::
	xor a
	ld [wT], a
.tile
	call FlairPendPtr
	ld a, [hl]
	and a
	jr z, .next
	call FlairPtr
	push hl
	call FlairDest
	ld d, h
	ld e, l
	pop hl
	ld c, 16
	call QAppend
	jr c, FlairScanDone         ; the budget is spent: the rest next tick
	call FlairPendPtr
	ld [hl], 0
	ld hl, wFlairCount
	inc [hl]
.next
	ld hl, wT
	inc [hl]
	ld a, [hl]
	cp FROGGY_TILES
	jr nz, .tile
	xor a                       ; all queued: on screen after this tick's VBlank
	ld [wFlairDirty], a
	ld hl, wFrame
	ld a, [hli]
	ld h, [hl]
	ld l, a
	inc hl
	ld a, l
	ld [wFlairDone], a
	ld a, h
	ld [wFlairDone + 1], a
FlairScanDone::
	ret

; ---------------------------------------------------------------------------
; Sprites: each creature's eight, then the selected one's overlay in OAM 0-7
; (spike S12); none while the band view is not on screen.

BuildSprites:
	ld a, [wShown]
	cp SCREEN_BAND
	jr nz, .hide
	ld a, [wMode]
	cp MODE_STREAM
	jr nz, .show
.hide
	ld hl, wShadowOAM
	ld bc, OAM_SIZE
	jp ClearMem
.show
	ld hl, wShadowOAM + CREATURE_OAM * 4
	xor a
	ld [wI], a
.creature
	call IsPlaying
	ld [wPlaying], a
	and a
	jr z, .rest
	push hl
	ld a, [wI]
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
	ld b, a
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
	ld a, [wPlaying]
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
	ld a, [wI]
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
	jr nz, .showOverlay
	xor a
	ld [hli], a
	ld [hli], a
	ld [hli], a
	ld [hli], a
	jr .nextOverlay
.showOverlay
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

; A = 1 if creature wI is playing (not sitting out), else 0.
IsPlaying:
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


SECTION "Variables", WRAM0

wFrame:: dw                     ; VBlanks since the LCD came on
wPad: db
wPressed: db
wStep:: db
wStepNew: db
wAcc: dw
wPaused:: db                    ; sound.asm's; never set here
wSel:: db
wMuted:: db
wLitCol:: db                    ; the column lit on screen (or queued)
wClearCol: db                   ; the column to clear next tick
wMode:: db
wTarget:: db
wShown:: db                     ; the screen whose map is in VRAM, or streaming in
wFadeStep:: db
wStreamPtr: dw
wStreamLeft:: db
wStreamTiles:: dw               ; tiles streamed since boot
wMapRow:: db
wMapSrc: dw
wChangeStart:: dw               ; wFrame on the tick Select was read
wChangeDone:: dw                ; the first frame the new screen shows whole
wBGP:: db
wOBP0:: db
wWho:: db
wHat:: db
wTrick:: db
wFlairDirty:: db
wFlairCount:: db                ; tiles queued for the latest change of look
wFlairStart:: dw                ; wFrame on the tick the change was read
wFlairDone:: dw                 ; the first frame the new look shows whole
wFlairPend: ds FROGGY_TILES      ; a tile whose version changed and is not yet queued
wT: db
wI: db
wPlaying: db
wRow: db
wCol: db
wTmpRow: db

SECTION "Shadow OAM", WRAM0, ALIGN[8]

wShadowOAM:: ds OAM_SIZE

SECTION "Ready", HRAM

hReady:: db                     ; the tick has published
