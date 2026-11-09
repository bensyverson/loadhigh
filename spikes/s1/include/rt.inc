; S1 runtime: boot, the tick's six phases, the scheduler walk of
; spikes/patterns.md §9 (verbatim), and the §10 routines. Built on S3's
; hardware layer (spikes/s3/include/hwlayer.inc), included unchanged.
;
; The program supplies, per scene id: SceneInitTbl, SceneWalkTbl,
; SceneCollideTbl, SceneDrawTbl (dw each), ProgLifecycle, START_SCENE,
; and a "union" WRAMX-free layout at UNION_BASE (UNION_PAGES pages).
; A ROM measured at another drain budget (S3(b)'s 170) defines DRAIN_B or
; DRAIN_E before including this; S1's and S0's ROMs take the defaults.

IF !DEF(DRAIN_B)
DEF DRAIN_B EQU 176   ; S3(a)'s measured B
ENDC
IF !DEF(DRAIN_E)
DEF DRAIN_E EQU 5     ; S3(a)'s measured E
ENDC
INCLUDE "hardware.inc"
INCLUDE "hwlayer.inc"
INCLUDE "rows.inc"
INCLUDE "rows2.inc"

DEF J_RIGHT EQU $10
DEF J_LEFT  EQU $20
DEF J_UP    EQU $40
DEF J_DOWN  EQU $80
DEF J_A     EQU $01
DEF J_B     EQU $02
DEF J_SEL   EQU $04
DEF J_START EQU $08
DEF NO_SCENE  EQU $FF

SECTION "rst08 jp hl", ROM0[$08]
RstJpHl::
	jp hl
DEF RST_JPHL EQU $08

; Keep the linker from placing code below $0100: a resume label's high byte
; 0 is the null trail (patterns.md §8), so no resumable code may live there.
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
wSfxLast:: db          ; instrumentation: the last sfx requested (P4's played())
wRng:: dw              ; rand stream 0: 04 §6 xorshift16 (7, 9, 8), seed 1
wOamPtr:: db
wTextPtr:: dw
wTextBuf:: ds 32

SECTION "rt hram", HRAM
hHeld:: db
hPressed:: db
hReleased:: db
SECTION "rt temps", HRAM[$FFF0]
hTemps:: ds 8          ; expression temporaries hT0..hT7 (patterns.md §1)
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
	ld hl, $C000            ; inline: the stack is inside what is cleared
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
	ld a, 1                 ; 04's power-on seed (default 1)
	ld [wRng], a
	xor a
	ld [wRng + 1], a
	ld a, START_SCENE
	ld [wNextScene], a
	call ApplyScene
	xor a                   ; the boot screen is blank: drop the init's clears
	ld [wPendingCount], a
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
	jr z, .go
.sleep
	halt
	jr MainLoop
.go
	xor a
	ld [wTickReady], a
	call QTickBegin
	call RunTick
	call Publish
	jr MainLoop

Zero:
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, Zero
	ret

; Tiles: 0 and 32 blank; 1 solid; 2..3 an 8x16 solid object (paddle);
; 4 solid, 5 blank (an 8x8 ball in 8x16 mode); 33..95 a glyph per ASCII
; code whose every row is the code itself (legible to `read`, not to eyes).
MakeTiles:
	ld hl, $8010
	ld b, 16 * 4
.solid
	ld a, $FF
	ld [hl+], a
	dec b
	jr nz, .solid
	ld hl, $8050
	ld b, 16
	xor a
.blank5
	ld [hl+], a
	dec b
	jr nz, .blank5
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

RunTick:
	call ReadJoy
	ld a, [wSfxReq]
	ld [wSfxLast], a
	xor a
	ld [wSfxReq], a
SchedBegin::
	ld hl, SceneWalkTbl
	call CallScene
SchedEnd::
	ld hl, SceneCollideTbl
	call CallScene
	call ProgLifecycle
	ld a, [wNextScene]
	cp NO_SCENE
	call nz, ApplyScene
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
TickEnd::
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

; Phase 1: one joypad sample per tick (04 §3).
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

; Phase 1's mask (04 §3; rulings ▸ Twelfth round 16): Up with Down, or Left
; with Right, held together reads as neither, applied to the raw sample before
; any edge is computed, so the ROM agrees with the interpreter whatever the
; pad or emulator reports. In and out in a (Down $80, Up $40, Left $20,
; Right $10); clobbers b and c. Branchless, so constant time: 20 M with its
; call (call 6, body 10, ret 4).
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

; Phase 5's scene change: the old scene's union is cleared, its text rows
; blanked through the queue, and the new scene's records initialized.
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
; The scheduler walk, patterns.md §9, verbatim.
; In: HL -> first trail record (H = D), DE = owner base.

SchedWalk::
	ld a, [hl+]
	ld b, a
	add a
	jr z, SchedNull
	ret c
	ld c, [hl]
	inc l
	ld a, [hl+]
	or [hl]
	jr nz, SchedTimer
SchedResume:
	inc l
	push hl
	ld h, b
	ld l, c
	rst RST_JPHL
	pop hl
	jr SchedWalk
SchedNull:
	inc l
	inc l
	inc l
	jr SchedWalk
SchedTimer:
	dec l
	ld a, [hl]
	sub 1
	ld [hl+], a
	jr c, .borrow
	or [hl]
	jr z, SchedResume
	inc l
	jr SchedWalk
.borrow
	dec [hl]
	inc l
	jr SchedWalk

; The per-pool walk of §9, as a macro the scenes instantiate.
MACRO WALK_POOL ; slot0, capacity, trail offset, stride
	ld de, \1
	ld c, \2
.slot\@
	ld a, [de]
	add a
	jr z, .next\@
	jr c, .next\@
	push bc
	ld h, d
	ld a, e
	add \3
	ld l, a
	call SchedWalk
	pop bc
.next\@
	ld a, e
	add \4
	ld e, a
	jr nc, .nc\@
	inc d
.nc\@
	dec c
	jr nz, .slot\@
ENDM
MACRO WALK_OWNER ; record, trail offset
	ld de, \1
	ld hl, \1 + \2
	call SchedWalk
ENDM

; ---------------------------------------------------------------------------
; §10 routines.

; __spawn. In: HL = pool descriptor (db capacity, stride, kind, size;
; dw slot0, template). Out: HL = the reserved slot's base, A = its index;
; HL = 0 when the pool is full. The template is the record from +2 (fields
; at their defaults, trails idle, the sentinel, the frame zeroed).
Spawn::
	push de                 ; callee-saved (patterns.md §1)
	call .go
	pop de
	ret
.go
	ld a, [hl+]
	ld b, a                 ; capacity
	ld a, [hl+]
	ldh [hT7], a            ; stride
	ld a, [hl+]
	ldh [hT6], a            ; kind
	ld a, [hl+]
	ldh [hT5], a            ; size
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	push hl
	ld h, a
	ld l, c                 ; HL = slot0
	ld c, 0                 ; index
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
	ld [hl+], a             ; reserved
	inc hl                  ; gen kept
	ld d, h
	ld e, l
	pop hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; template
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
	ld h, a                 ; HL = DE - size = the slot base
	ld a, c
	ret

; Phase 5 for one pool: reserved slots become live. HL = slot0, B = cap, C = stride.
LivenPool::
.slot
	res 7, [hl]
	ld a, l
	add c
	ld l, a
	adc h
	sub l
	ld h, a
	dec b
	jr nz, .slot
	ret

; __rand_0: one xorshift16 (7, 9, 8) step (04 §6), S2's rom/num routine.
; Out: HL = next(), the new state; A = its low byte. BC and DE are kept.
Rand0::
	push bc
	push de
	ld hl, wRng
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	; x ^= x << 7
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
	; x ^= x >> 9
	ld a, h
	srl a
	xor l
	ld l, a
	; x ^= x << 8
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

; __range: HL = r (Rand0's next()), B = count (b - a + 1; 0 means 256),
; C = lo -> A = lo + r mod count (04 §6). DE is kept; HL is clobbered.
Range::
	ld a, b
	and a
	jr z, .whole
	push de
	xor a                   ; A = the remainder, 16 restoring steps
	ld d, 16
.bit
	add hl, hl
	rla                     ; carry out: the partial remainder passed 255 > count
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

; Text: start a buffer, append pieces, queue it.
TextStart::
	ld a, LOW(wTextBuf)
	ld [wTextPtr], a
	ld a, HIGH(wTextBuf)
	ld [wTextPtr + 1], a
	ret
; __strcpy: HL = a 0-terminated string.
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
; __fmt_u8: A in decimal, no padding.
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
; Queue the buffer at BG map address BC.
TextQueue::
	push de
	ld a, [wTextPtr]
	sub LOW(wTextBuf)
	ld e, c
	ld d, b
	ld c, a
	ld hl, wTextBuf
	call QAppendCopy
	pop de
	ret

; Phase 6: one object. B = y (screen + 16), C = x (screen + 8), A = tile.
ObjAt::
	push af
	ld a, [wOamPtr]
	ld l, a
	ld h, HIGH(wShadowOAM)
	ld [hl], b
	inc l
	ld [hl], c
	inc l
	pop af
	ld [hl+], a
	ld [hl], 0
	inc l
	ld a, l
	ld [wOamPtr], a
	ret
