; S3 test harness: boot, tiles, the base map, and a tick that moves two
; objects a pixel, advances SCX one and steps the palettes every 8 ticks, so
; a frame mixed from two ticks is visible (10 ▸ S3(b)). The test supplies:
;   TestInit      after the base map is drawn, LCD off
;   TestTick      once per tick, before the harness's own writes; t = wTicks
;   TestCutBody   the body of a cut the tick armed (wCutArm), LCD off
; LAG_BURN makes every odd tick overrun its frame (forced lag frames).
; s3.py parses the tiles, ColPat and Palettes below; keep their formats.

INCLUDE "hardware.inc"
INCLUDE "hwlayer.inc"

DEF LCDC_BASE EQU LCDC_ON | LCDC_BG_ON | LCDC_OBJ_ON | LCDC_OBJ_16 | LCDC_BLOCK01
DEF OBJ_TILE EQU 12
DEF OBJ0_Y EQU 40
DEF OBJ1_Y EQU 90

SECTION "Header", ROM0[$0100]
	nop
	jp Start
IF DEF(CART_MBC5)
	ds $0147 - @, 0
	db $19                  ; MBC5 (rgbfix sets the ROM size)
ENDC
	ds $0150 - @, 0

SECTION "harness wram", WRAM0
wTicks:: dw
wCutArm:: db           ; set by TestTick: arm a cut after this tick publishes
wGotoFirstTick:: db    ; set by TestCutBody: run the new scene's first tick LCD off
wFadeK:: db            ; 0..4: palette shades lowered by this, floor white
wProbe:: ds 16         ; TestCutBody / first-tick VRAM probes
wProbeN:: db

SECTION "harness", ROM0

Start:
	di
	ld sp, $E000
.waitVBlank
	ldh a, [rLY]
	cp 144
	jr c, .waitVBlank
	xor a
	ldh [rLCDC], a
	ldh [rNR52], a
	; clear WRAM $C000-$DFFF
	ld hl, $C000
	ld bc, $2000
.clrw
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .clrw
	xor a
	ldh [hFrameReady], a
	ldh [hDrainCount], a
	ldh [hMapSelect], a
	ldh [hApplied], a
	ld a, $9C
	ldh [hHiddenHi], a
	ld a, LOW(wQueue)
	ld [wQHead], a
	ld [wQTail], a
	ld a, HIGH(wQueue)
	ld [wQHead + 1], a
	ld [wQTail + 1], a
	call CopyDMARoutine
	; OAM and VRAM
	ld hl, $FE00
	ld b, OAM_SIZE
	xor a
.clro
	ld [hl+], a
	dec b
	jr nz, .clro
	ld hl, $8000
	ld bc, $2000
.clrv
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .clrv
	ld hl, $8000
	ld de, Tiles
	ld bc, Tiles.end - Tiles
.tiles
	ld a, [de]
	inc de
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .tiles
	ld hl, $9800
	call DrawBaseMap
	ld hl, $9C00
	call DrawBaseMap
IF DEF(LANES)
	call LanesInit
ENDC
	call TestInit
IF DEF(STAT_SCHED)
	call StatInit
	ld a, IE_VBLANK | IE_STAT
ELSE
	ld a, IE_VBLANK
ENDC
	ldh [rIE], a
	xor a
	ldh [rIF], a
	ei
	; the start scene's tick 0 runs with the LCD off (04 §7)
	call QTickBegin
	call RunTick
	call Publish
	call FlushPublished
	call LcdOn

MainLoop:
	ld a, [wTickReady]
	and a
	jr z, .sleep
	ldh a, [hFrameReady]
	and a
	jr z, .go
.sleep
IF DEF(IDLE_BANKSWITCH)
	call BankSpin           ; S3(d): a bank switch in every main-loop iteration
ELSE
	halt
ENDC
	jr MainLoop
.go
	xor a
	ld [wTickReady], a
	call QTickBegin
	call RunTick
	ld a, [wCutArm]
	and a
	jr z, .publish
	xor a
	ld [wCutArm], a
	inc a
	ld [wCutPending], a
	call Publish
	; the VBlank after the armed tick turns the LCD off
.waitOff
	halt
	ld a, [wLcdOff]
	and a
	jr z, .waitOff
IF !DEF(MUT_NO_CUT_FLUSH)
	call FlushPublished     ; the armed tick's writes land before the body
ENDC
	call TestCutBody
	ld a, [wGotoFirstTick]
	and a
	jr z, .lcdOn
	xor a
	ld [wGotoFirstTick], a
	call QTickBegin
	call RunTick            ; the new scene's first tick, LCD off
	call Publish
	call FlushPublished
.lcdOn
	call LcdOn
	xor a
	ld [wTickReady], a
	jr MainLoop
.publish
	call Publish
	jr MainLoop

; One tick: the test's part, then objects, scroll and palettes from t.
RunTick:
	call TestTick
	ld a, [wTicks]
	and 127
	ld b, a
	ld hl, wShadowOAM
	ld a, OBJ0_Y + OAM_Y_OFS
	ld [hl+], a
	ld a, b
	add 8 + OAM_X_OFS
	ld [hl+], a
	ld a, OBJ_TILE
	ld [hl+], a
	xor a
	ld [hl+], a
	ld a, OBJ1_Y + OAM_Y_OFS
	ld [hl+], a
	ld a, 135 + OAM_X_OFS
	sub b
	ld [hl+], a
	ld a, OBJ_TILE
	ld [hl+], a
	xor a
	ld [hl+], a
	ld a, [wTicks]
	ld [wShSCX], a
	xor a
	ld [wShSCY], a
	ld [wShOBP1], a
	ld [wShWY], a
	ld [wShLYC], a
	ld a, 7
	ld [wShWX], a
	ld a, LCDC_BASE
	ld [wShLCDC], a
IF DEF(TEST_TICK_POST)
	call TestTickPost       ; the test overrides the harness's shadows
ENDC
	; palette step p = (t >> 3) & 3: BGP = Palettes[p], OBP0 = Palettes[p+1]
	ld a, [wTicks]
	srl a
	srl a
	srl a
	and 3
	ld c, a
	ld b, 0
	ld hl, Palettes
	add hl, bc
	ld a, [wFadeK]
	ld c, a
	ld a, [hl+]
	push hl
	call ApplyFade
	ld [wShBGP], a
	pop hl
	ld a, [hl]
	call ApplyFade
	ld [wShOBP0], a
IF DEF(LAG_BURN)
	; forced lag (rec-double-flip probe (ii)): every odd tick burns about
	; 26,000 M (1.5 frames) before it publishes, so a lag frame follows it
	ld a, [wTicks]
	and 1
	ret z
	ld bc, 3700
.burn
	dec bc
	ld a, b
	or c
	jr nz, .burn
ENDC
	ret

; A = palette, C = k: every shade lowered by k, floor 0 (white).
ApplyFade:
	ld b, a
	ld e, 0
	ld d, 4
.field
	ld a, b
	and 3
	sub c
	jr nc, .ok
	xor a
.ok
	rrca
	rrca
	ld h, a
	ld a, e
	srl a
	srl a
	or h
	ld e, a
	srl b
	srl b
	dec d
	jr nz, .field
	ld a, e
	ret

; HL = a map base: cell (r, c) = ColPat[(c + 3r) & 31], 32 x 32.
DrawBaseMap:
	ld d, 0                 ; r
.row
	ld a, d
	add a
	add d                   ; 3r
	ld e, a
	ld c, 32
.col
	ld a, e
	and 31
	push hl
	ld hl, ColPat
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	pop hl
	ld [hl+], a
	inc e
	dec c
	jr nz, .col
	inc d
	ld a, d
	cp 32
	jr nz, .row
	ret

; Copies C bytes of value A to HL (direct VRAM, LCD off only).
FillDirect::
	ld [hl+], a
	dec c
	jr nz, FillDirect
	ret

Palettes:
	db $E4, $93, $4E, $39, $E4

ColPat:
	db 1, 3, 2, 5, 4, 1, 1, 4, 2, 3, 5, 5, 2, 1, 3, 4
	db 2, 2, 5, 1, 4, 3, 3, 1, 5, 2, 4, 4, 1, 5, 3, 2

; Constant fill sources for the tests' entries.
FillSrc::
	ds 128, 0

Tiles:
; tile 0: blank
	dw `00000000
	dw `00000000
	dw `00000000
	dw `00000000
	dw `00000000
	dw `00000000
	dw `00000000
	dw `00000000
; tile 1
	dw `30000000
	dw `31000000
	dw `31200000
	dw `31230000
	dw `31200000
	dw `31000000
	dw `30000000
	dw `11111111
; tile 2
	dw `22220000
	dw `22220000
	dw `00113333
	dw `00113333
	dw `12300000
	dw `12300000
	dw `00000321
	dw `00000321
; tile 3
	dw `01230123
	dw `12301230
	dw `23012301
	dw `30123012
	dw `00000000
	dw `33333333
	dw `00000000
	dw `21212121
; tile 4
	dw `33000011
	dw `33000011
	dw `00220000
	dw `00220000
	dw `11000033
	dw `11000033
	dw `00002200
	dw `00002200
; tile 5
	dw `32100000
	dw `03210000
	dw `00321000
	dw `00032100
	dw `00003210
	dw `00000321
	dw `10000032
	dw `21000003
; tile 6: redraw A / run 1
	dw `33333333
	dw `30000003
	dw `30222203
	dw `30211203
	dw `30211203
	dw `30222203
	dw `30000003
	dw `33333333
; tile 7
	dw `11111111
	dw `10000001
	dw `10333301
	dw `10322301
	dw `10322301
	dw `10333301
	dw `10000001
	dw `11111111
; tile 8: redraw B
	dw `22222222
	dw `20000002
	dw `20330002
	dw `20330002
	dw `20003302
	dw `20003302
	dw `20000002
	dw `22222222
; tile 9
	dw `33330000
	dw `33330000
	dw `33330000
	dw `33330000
	dw `00001111
	dw `00001111
	dw `00001111
	dw `00001111
; tile 10: queued settile / text / over-B
	dw `12121212
	dw `21212121
	dw `12121212
	dw `21212121
	dw `33333333
	dw `00000000
	dw `33333333
	dw `00000000
; tile 11
	dw `00033000
	dw `00333300
	dw `03322330
	dw `33211233
	dw `33211233
	dw `03322330
	dw `00333300
	dw `00033000
; tiles 12-13: the object, 8 x 16
	dw `33333333
	dw `32222223
	dw `32111123
	dw `32100123
	dw `32100123
	dw `32111123
	dw `32222223
	dw `33333333
	dw `00300300
	dw `00300300
	dw `03333330
	dw `00300300
	dw `00300300
	dw `03333330
	dw `00300300
	dw `00300300
.end
