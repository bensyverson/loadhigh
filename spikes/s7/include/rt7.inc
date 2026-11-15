; S7 runtime: S1's spikes/s1/include/rt.inc, copied (S1's tree is not to be
; edited) with these changes, each named in the S7 finding:
;  - DRAIN_B 170 (rulings ▸ Tenth round 3; S1 used 176), DRAIN_E 5;
;  - the retired runtime walk (SchedWalk, WALK_POOL) dropped: phase 3 is the
;    compiled walk (cw.inc), entered through SceneWalkTbl as S1's harness did;
;  - measurement labels around the whole tick and each phase;
;  - the tick's commit group opened lazily on its first queued write (04 §7);
;  - the S7 runtime routines: PropsAt (PG-1), SetTile, the phase-5 pool pass
;    with kills, and the phase-6 16x16 actor draw at 24-bit px with a camera.
; Rand0/Range are S1's (S2's xorshift16), unchanged. ReadJoy calls S1's
; MaskOpposing (copied below, 2026-11-09), as rt.inc's does.

DEF DRAIN_B EQU 170
DEF DRAIN_E EQU 5
INCLUDE "hardware.inc"
INCLUDE "hwlayer.inc"
INCLUDE "rows.inc"
INCLUDE "rows2.inc"
INCLUDE "cw.inc"
INCLUDE "rows7.inc"

DEF J_RIGHT EQU $10
DEF J_LEFT  EQU $20
DEF J_UP    EQU $40
DEF J_DOWN  EQU $80
DEF J_A     EQU $01
DEF J_B     EQU $02
DEF J_SEL   EQU $04
DEF J_START EQU $08
DEF NO_SCENE  EQU $FF

; TileProps flag bits (PG-1: one flag byte per tile kind).
DEF PF_SOLID  EQU $01
DEF PF_ONEWAY EQU $02
DEF PF_HAZARD EQU $04
DEF PF_PICKUP EQU $08
DEF PF_EXIT   EQU $10
DEF PF_GOAL   EQU $20

SECTION "rst08 jp hl", ROM0[$08]
RstJpHl::
	jp hl
DEF RST_JPHL EQU $08

; Reserve $0000-$00FF (S1 finding ▸ R16: a resume label there reads as null).
SECTION "low guard 0", ROM0[$0000]
	ds 8, 0
SECTION "low guard 1", ROM0[$0009]
	ds $40 - $09, 0
SECTION "low guard 2", ROM0[$0043]
	ds $100 - $43, 0

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "rt wram", WRAM0
wTicks:: dw
wScene:: db
wNextScene:: db
wSuspend:: db
wSfxReq:: db
wSfxLast:: db
wRng:: dw
wOamPtr:: db
wTextPtr:: dw
wGroupOpen:: db        ; this tick's commit group header is in the queue
wOamLast:: db          ; RT_OAMTAIL: the end of the entries the last tick drew
wCamX:: dw             ; camera, screen-space origin in pixels
wCamY:: dw
wTextBuf:: ds 32

SECTION "rt hram", HRAM
hHeld:: db
hPressed:: db
hReleased:: db
SECTION "rt temps", HRAM[$FFF0]
hTemps:: ds 8
DEF hT0 EQU $FFF0
DEF hT1 EQU hT0 + 1
DEF hT2 EQU hT0 + 2
DEF hT3 EQU hT0 + 3
DEF hT4 EQU hT0 + 4
DEF hT5 EQU hT0 + 5
DEF hT6 EQU hT0 + 6
DEF hT7 EQU hT0 + 7

SECTION "rt code", ROM0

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
	ld hl, $C000
	ld bc, $2000
.clrw
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .clrw
	ld hl, $8000
	ld bc, $2000
	call Zero
	xor a
	ldh [hFrameReady], a
	ldh [hDrainCount], a
	ldh [hMapSelect], a
	ldh [hApplied], a
	ldh [hHeld], a
	ld a, $9C
	ldh [hHiddenHi], a
	ld a, LOW(wQueue)
	ld [wQHead], a
	ld [wQTail], a
	ld a, HIGH(wQueue)
	ld [wQHead + 1], a
	ld [wQTail + 1], a
	call CopyDMARoutine
	call MakeTiles
	ld a, $E4
	ld [wShBGP], a
	ld [wShOBP0], a
	ldh [rBGP], a
	ldh [rOBP0], a
	ld a, 7
	ld [wShWX], a
	ld a, LCDC_ON | LCDC_BG_ON | LCDC_OBJ_ON | LCDC_OBJ_16 | LCDC_BLOCK01
	ld [wShLCDC], a
	ld a, 1
	ld [wRng], a
	xor a
	ld [wRng + 1], a
	call ProgInit           ; the program's `var` initializers
	ld a, START_SCENE
	ld [wNextScene], a
	call ApplyScene
	xor a                   ; the boot screen: drop the init's queued writes
	ld [wPendingCount], a
	ld [wGroupOpen], a
	ld a, LOW(wQueue)
	ld [wQTail], a
	ld a, HIGH(wQueue)
	ld [wQTail + 1], a
	ld a, IE_VBLANK
	ldh [rIE], a
	xor a
	ldh [rIF], a
	call LcdOn
	ei
MainLoop::
	ld a, [wTickReady]
	and a
	jr z, .sleep
	ldh a, [hFrameReady]
	and a
	jr z, TickBegin
.sleep
	halt
	jr MainLoop
; The whole tick in main code: TickBegin..TickDone (the VBlank handler is
; measured on its own; finding ▸ Method).
TickBegin::
	xor a
	ld [wTickReady], a
	ld [wGroupOpen], a
	call QTickBegin
	call RunTick
	call Publish
TickDone::
	jr MainLoop

Zero:
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, Zero
	ret

; Tiles: 0 blank; 1..31 solid; 33..95 a glyph per ASCII code (S1's).
MakeTiles:
	ld hl, $8010
	ld bc, 16 * 31
.solid
	ld a, $FF
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .solid
	ld hl, $8000 + 33 * 16
	ld c, 33
.glyph
	ld b, 16
.row
	ld a, c
	ld [hl+], a
	dec b
	jr nz, .row
	inc c
	ld a, c
	cp 96
	jr nz, .glyph
	ret

; ---------------------------------------------------------------------------
; One tick: phases 1, 3, 4, 5, 6 (phase 2's timers count in the walk, §9).
; The phase labels are measurement spans: Ph1..Ph3 is phase 1, and so on.

RunTick:
Ph1::
	call ReadJoy
	ld a, [wSfxReq]
	ld [wSfxLast], a
	xor a
	ld [wSfxReq], a
Ph3::
	ld hl, SceneWalkTbl
	call CallScene
Ph4::
	ld hl, SceneCollideTbl
	call CallScene
Ph5::
	call ProgLifecycle
	ld a, [wNextScene]
	cp NO_SCENE
	call nz, ApplyScene
Ph6::
IF DEF(RT_OAMTAIL)
	; A runtime lever S7 measures: draw from entry 0, then hide only the
	; entries the last tick used beyond this tick's (Y = 0).
	xor a
	ld [wOamPtr], a
	ld hl, SceneDrawTbl
	call CallScene
	ld a, [wOamPtr]
	ld l, a
	ld a, [wOamLast]
	ld b, a
	ld a, l
	ld [wOamLast], a
	ld h, HIGH(wShadowOAM)
.tail
	ld a, l
	cp b
	jr nc, PhEnd
	ld [hl], 0
	add 4
	ld l, a
	jr .tail
ELSE
	ld hl, wShadowOAM
	ld b, OAM_SIZE
	xor a
.clr
	ld [hl+], a
	dec b
	jr nz, .clr
	ld [wOamPtr], a
	ld hl, SceneDrawTbl
	call CallScene
ENDC
PhEnd::
	ret

CallScene:
	ld a, [wScene]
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

ReadJoy:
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
	call MaskOpposing
	ld b, a
	ld a, JOYP_GET_NONE
	ldh [rP1], a
	ldh a, [hHeld]
	cpl
	and b
	ldh [hPressed], a
	ldh a, [hHeld]
	ld c, a
	ld a, b
	cpl
	and c
	ldh [hReleased], a
	ld a, b
	ldh [hHeld], a
	ret

; Phase 1's mask, S1's rt.inc MaskOpposing copied (04 §3; rulings ▸ Twelfth
; round 16, Fourteenth round 5): Up with Down, or Left with Right, held
; together reads as neither, applied to the raw sample before any edge is
; computed. In and out in a (Down $80, Up $40, Left $20, Right $10); clobbers
; b and c. Branchless, so constant time: 20 M with its call (call 6, body 10,
; ret 4).
MaskOpposing::
	ld b, a         ; 1  the sample
	rrca            ; 1  Down -> bit 6, Left -> bit 4 (bit 0, A, lands in bit 7)
	and b           ; 1  bit 6 = Up & Down, bit 4 = Right & Left
	and J_UP | J_RIGHT ; 2
	ld c, a         ; 1
	add a           ; 1  the same pairs at bits 7 and 5
	or c            ; 1  both bits of each pair held together
	cpl             ; 1
	and b           ; 1  cleared from the sample
	ret             ; 4

ApplyScene:
	ld a, [wNextScene]
	ld [wScene], a
	ld a, NO_SCENE
	ld [wNextScene], a
	xor a
	ld [wSuspend], a
	ld hl, UNION_BASE
	ld bc, UNION_PAGES * 256
	call Zero
	ld hl, SceneInitTbl
	jp CallScene

; ---------------------------------------------------------------------------
; §10 routines (S1's, unchanged unless marked).

; __spawn (S1's). In: HL = pool descriptor (db capacity, stride, kind, size;
; dw slot0, template). Out: HL = slot base, A = index; HL = 0 when full.
Spawn::
	push de
	call .go
	pop de
	ret
.go
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ldh [hT7], a
	ld a, [hl+]
	ldh [hT6], a
	ld a, [hl+]
	ldh [hT5], a
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	push hl
	ld h, a
	ld l, c
	ld c, 0
.find
	ld a, [hl]
	and a
	jr z, .found
	ldh a, [hT7]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	inc c
	dec b
	jr nz, .find
	pop hl
	ld hl, 0
	ret
.found
	ldh a, [hT6]
	or $80
	ld [hl+], a
	inc hl
	ld d, h
	ld e, l
	pop hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ldh a, [hT5]
	sub 2
	ld b, a
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	ldh a, [hT5]
	cpl
	inc a
	add e
	ld l, a
	ld a, d
	adc $FF
	ld h, a
	ld a, c
	ret

; Phase 5 for one pool (S7: kills too). Pending kills are freed with gen + 1,
; reserved slots become live. HL = slot0, B = capacity, C = stride.
PoolLife::
.slot
	ld a, [hl]
	bit 6, a
	jr z, .nokill
	ld [hl], 0
	inc l
	inc [hl]
	dec l
	jr .next
.nokill
	res 7, [hl]
.next
	ld a, l
	add c
	ld l, a
	adc h
	sub l
	ld h, a
	dec b
	jr nz, .slot
	ret

Rand0::
	push bc
	push de
	ld hl, wRng
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld d, h
	ld e, l
	ld b, 7
.s7
	sla e
	rl d
	dec b
	jr nz, .s7
	ld a, l
	xor e
	ld l, a
	ld a, h
	xor d
	ld h, a
	ld a, h
	srl a
	xor l
	ld l, a
	ld a, l
	xor h
	ld h, a
	ld a, l
	ld [wRng], a
	ld a, h
	ld [wRng + 1], a
	ld a, l
	pop de
	pop bc
	ret

Range::
	ld a, b
	and a
	jr z, .whole
	push de
	xor a
	ld d, 16
.bit
	add hl, hl
	rla
	jr c, .sub
	cp b
	jr c, .keep
.sub
	sub b
.keep
	dec d
	jr nz, .bit
	pop de
	add c
	ret
.whole
	ld a, l
	add c
	ret

TextStart::
	ld a, LOW(wTextBuf)
	ld [wTextPtr], a
	ld a, HIGH(wTextBuf)
	ld [wTextPtr + 1], a
	ret
TextStr::
	push de
	ld a, [wTextPtr]
	ld e, a
	ld a, [wTextPtr + 1]
	ld d, a
.c
	ld a, [hl+]
	and a
	jr z, .e
	ld [de], a
	inc de
	jr .c
.e
	ld a, e
	ld [wTextPtr], a
	ld a, d
	ld [wTextPtr + 1], a
	pop de
	ret
TextU8::
	ld hl, wTextBuf + 28
	ld [hl], 0
	ld b, a
.d
	ld a, b
	ld c, 0
.div
	cp 10
	jr c, .r
	sub 10
	inc c
	jr .div
.r
	add '0'
	dec hl
	ld [hl], a
	ld b, c
	ld a, c
	and a
	jr nz, .d
	jr TextStr
; Queue the buffer at BG map address BC (S7: through QWrite, the lazy group).
TextQueue::
	push de
	ld a, [wTextPtr]
	sub LOW(wTextBuf)
	ld e, c
	ld d, b
	ld c, a
	ld hl, wTextBuf
	call QWrite
	pop de
	ret

; S7: every visible write of a tick goes through here, so the tick's commit
; group header (04 §7) is appended once, before its first entry. DE = VRAM
; destination, HL = source, C = length. DE is not kept (as QAppendCopy).
QWrite::
	ld a, [wGroupOpen]
	and a
	jr nz, .open
	push hl
	push de
	push bc
	xor a
	call QAppendGroup
	pop bc
	pop de
	pop hl
	ld a, 1
	ld [wGroupOpen], a
.open
	jp QAppendCopy

; ---------------------------------------------------------------------------
; props_at(m, cx, cy) -> TileProps (gap PG-1, unruled; recommended form). A
; runtime routine, like __spawn: the table has no row for it.
; In: hT0..1 = cx (i16), hT2..3 = cy (i16), HL = the map handle: a ROM
; descriptor { db width, height, flag table page; dw row table } whose row
; table holds each row's first cell in the map's current cells (a `ram` map's
; shadow). Out: A = the flag byte. A column off the map is solid; a row off it
; (column in range) has no properties. BC, DE kept.
PropsAt::
	ldh a, [hT1]
	and a
	jr nz, .outx            ; cx < 0 or cx >= 256
	ldh a, [hT0]
	cp [hl]
	jr nc, .outx            ; cx >= width
	inc hl
	ldh a, [hT3]
	and a
	jr nz, .outy
	ldh a, [hT2]
	cp [hl]
	jr nc, .outy
	inc hl
	ld a, [hl+]
	ldh [hT7], a            ; the flag table's page
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; row table
	ldh a, [hT2]
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; the row's first cell
	ldh a, [hT0]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld l, [hl]              ; the tile kind
	ldh a, [hT7]
	ld h, a
	ld a, [hl]
	ret
.outx
	ld a, PF_SOLID
	ret
.outy
	xor a
	ret

; settile(m, cx, cy, tile): the map's current cell and the screen, through the
; queue (K10). In: hT0 = cx, hT2 = cy (in range, u8), hT4 = tile, HL = the map
; handle, and the descriptor's +5..6 = the map's VRAM origin. DE kept.
SetTile::
	push de
	inc hl
	inc hl
	inc hl
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a                 ; row table
	ld a, [hl+]
	ld e, a
	ld d, [hl]              ; VRAM origin
	ld h, b
	ld l, c
	ldh a, [hT2]
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ldh a, [hT0]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ldh a, [hT4]
	ld [hl], a              ; the shadow cell: the source of the queued byte
	push hl
	ldh a, [hT2]            ; VRAM: origin + 32 cy + cx
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl
	ldh a, [hT0]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	add hl, de
	ld d, h
	ld e, l
	pop hl
	ld c, 1
	call QWrite
	pop de
	ret

; Phase 6: one 16x16 actor as two 8x16 objects, at 24-bit px less the camera.
; DE = the slot base, A = its first tile. Hidden when `visible` is false or
; the box is wholly off screen. Advances `anim` (two frames every 8 ticks:
; frame = anim - 1 + (anim_t >> 3 & 1)) with S7's counter: a u8 that a new
; `anim` never resets and that steps while the actor is frozen. The scroll
; and sokoban ROMs keep it; the platformer steps 04 §7 ▸ Animation's ruled
; counter itself (PlatDraw16) and enters at DrawActor16Box. DE kept.
DrawActor16::
	ldh [hT6], a
	ld h, d
	ld a, e
	add 11
	ld l, a
	ld a, [hl+]             ; visible
	and a
	ret z
	ld a, [hl]              ; anim
	and a
	jr z, DrawActor16Box
	ld b, a
	inc l
	inc [hl]                ; anim_t
	ld a, [hl]
	rrca
	rrca
	rrca
	and 1
	add b
	dec a
	ld b, a
	ld a, l
	sub 5
	ld l, a
	ld [hl], b              ; frame
; The draw alone, with no animation step: DE = the slot base, hT6 = its first
; tile, `visible` already found true. DE kept.
DrawActor16Box::
	; screen x + 8 = pos.x int - camx + 8, as 16 bits; on screen if < 168
	ld h, d
	ld a, e
	add 3
	ld l, a
	ld a, [wCamX]
	ld c, a
	ld a, [wCamX + 1]
	ld b, a
	ld a, [hl+]
	sub c
	ld c, a
	ld a, [hl]
	sbc b
	ld b, a
	ld a, c
	add 8
	ld c, a
	jr nc, .xc
	inc b
.xc
	ld a, b
	and a
	jr nz, .xneg            ; x + 8 < 0 or >= 256
	ld a, c
	cp 168
	ret nc
	jr .xok
.xneg
	inc a                   ; b = $FF: x + 8 in -256..-1: visible if > -16
	ret nz
	ld a, c
	cp $F1
	ret c
.xok
	ldh a, [hT6]
	ldh [hT5], a
	ld a, c
	ldh [hT4], a            ; screen x + 8, low byte
	; screen y + 16 = pos.y int - camy + 16
	ld h, d
	ld a, e
	add 6
	ld l, a
	ld a, [wCamY]
	ld c, a
	ld a, [wCamY + 1]
	ld b, a
	ld a, [hl+]
	sub c
	ld c, a
	ld a, [hl]
	sbc b
	ld b, a
	ld a, c
	add 16
	ld c, a
	jr nc, .yc
	inc b
.yc
	ld a, b
	and a
	ret nz
	ld a, c
	cp 160
	ret nc
	ld b, c                 ; B = y + 16
	ld h, d
	ld a, e
	add 8
	ld l, a
	ld a, [hl+]             ; frame
	add a
	add a
	ld c, a
	ldh a, [hT6]
	add c
	ldh [hT5], a            ; tile
	ld a, [hl]              ; flip
	and a
	ld a, [wOamPtr]
	ld l, a
	ld h, HIGH(wShadowOAM)
	ldh a, [hT4]
	ld c, a
	jr nz, .flipped
	ld [hl], b
	inc l
	ld [hl], c
	inc l
	ldh a, [hT5]
	ld [hl+], a
	ld [hl], 0
	inc l
	ld [hl], b
	inc l
	ld a, c
	add 8
	ld [hl+], a
	ldh a, [hT5]
	add 2
	ld [hl+], a
	ld [hl], 0
	inc l
	jr .done
.flipped
	ld [hl], b
	inc l
	ld a, c
	add 8
	ld [hl+], a
	ldh a, [hT5]
	ld [hl+], a
	ld [hl], OAM_XFLIP
	inc l
	ld [hl], b
	inc l
	ld [hl], c
	inc l
	ldh a, [hT5]
	add 2
	ld [hl+], a
	ld [hl], OAM_XFLIP
	inc l
.done
	ld a, l
	ld [wOamPtr], a
	ret

; Boot only (LCD off): copy a w x h map of tile ids from HL to the BG map at
; DE, 32 per row.
MapToVram::
.row
	push bc
.cell
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .cell
	pop bc
	ld a, 32
	sub b
	add e
	ld e, a
	adc d
	sub e
	ld d, a
	dec c
	jr nz, .row
	ret
