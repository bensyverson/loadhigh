; The hardware layer every program links (06 ▸ Stages 5, ▸ Interrupts),
; ported from spike S2's order runtime (spikes/s2/include/order.inc,
; r13.inc, r19.inc, r19_scenes.inc) and S1's cw.inc (spikes/s1/include).
; ldh-gb puts it after the program's state, whose labels it reads, and
; before the program's code, which defines what it calls: ProgramInit
; (start-up's program part), TickScene (phases 3 and 4 of the current
; scene) and Phase5. Each SECTION's name is `runtime.asm:<line>:<part>`;
; the emitter writes the line.

DEF rP1 EQU $FF00
DEF rIF EQU $FF0F
DEF rIE EQU $FFFF
DEF RST_JPHL EQU $08

; The ROM header (06 ▸ Banking: MBC5). rgbfix, which gbcli's build runs
; with -v, writes the logo and both checksums.
SECTION "runtime.asm:@LINE@:header", ROM0[$0100]
	nop
	jp Start
	ds $0147 - @, 0
	db $19          ; cartridge type: MBC5
	db $00          ; ROM size: 32 KB (rgbfix -p pads to it)
	db $00          ; no cartridge RAM
	ds $0150 - @, 0

; Nothing is placed in $0000-$00FF but the vectors (06 ▸ Stages 5): a
; resume label there has high byte 0, the null trail, and the linker
; raised no error when S1 hit it.
SECTION "runtime.asm:@LINE@:guard 0", ROM0[$0000]
	ds $08, 0
SECTION "runtime.asm:@LINE@:rst08 jp hl", ROM0[$0008]
	jp hl           ; RST_JPHL: the compiled walk's resume (patterns.md §9)
SECTION "runtime.asm:@LINE@:guard 1", ROM0[$0009]
	ds $40 - $09, 0
SECTION "runtime.asm:@LINE@:vblank vector", ROM0[$0040]
	jp VBlank
SECTION "runtime.asm:@LINE@:guard 2", ROM0[$0043]
	ds $100 - $43, 0

SECTION "runtime.asm:@LINE@:hram", HRAM
hHeld:: db              ; phase 1's latch (patterns.md K14, §10)
hPressed:: db
hReleased:: db
hTickReady:: db         ; the VBlank handler's step 4
hT0:: ds 8              ; expression temporaries, hT0-hT7 (patterns.md §1)
hWide:: ds 4            ; a wide compare's or sum's first operand (patterns.md C11, W3; Errata 11, 12)
hOther:: dw             ; phase 4: the other slot of an `on hit` (patterns.md §10, Errata 12)

SECTION "runtime.asm:@LINE@:start-up", ROM0
Start:
	di
	ld sp, $E000
	; power-on WRAM is random: zero the program's state, and every byte
	; the hardware layer keeps, before ProgramInit writes start values
	ld hl, $C000
	ld bc, $DF00 - $C000
.clr
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .clr
	ld hl, $FF80
	ld b, $FFFE - $FF80
.clrh
	ld [hl+], a
	dec b
	jr nz, .clrh
	ld a, 1                 ; 04 §6's rand stream, seed 1
	ld [wRng], a
	call ProgramInit
	ld a, 1
	ld [wReady], a
	xor a
	ldh [rIF], a
	inc a
	ldh [rIE], a    ; VBlank only (06 ▸ Interrupts ▸ Enabled sources)
	ei

; One tick per frame (04 §3): phase 1 latches input, TickScene runs phases
; 3 and 4, Phase5 the lifecycle; then wTicks += 1, the tick's last write,
; the boundary the oracle stops on (spikes/s2/trace.md).
MainLoop:
	halt
	ldh a, [hTickReady]
	and a
	jr z, MainLoop
	xor a
	ldh [hTickReady], a
	call Phase1
	call TickScene
	call Phase5
	ld hl, wTicks
	inc [hl]
	jr nz, MainLoop
	inc hl
	inc [hl]
	jr nz, MainLoop
	inc hl
	inc [hl]
	jr nz, MainLoop
	inc hl
	inc [hl]
	jr MainLoop

; 06 ▸ Interrupts ▸ VBlank handler, fixed order. Steps 1 to 3 (the cut,
; the frame's publication and the drain) and 5a and 6 (sound) have nothing
; to do in a program with no display, no cut and no sound, so this is
; step 4, the tick-ready flag, and step 7.
SECTION "runtime.asm:@LINE@:vblank", ROM0
VBlank:
	push af
	ld a, 1
	ldh [hTickReady], a
	pop af
	reti

; Phase 1 (04 §3): held, pressed = held & ~previous, released = previous &
; ~held. Bits 0-3 A B Select Start, bits 4-7 Right Left Up Down. Opposing
; directions held together read as neither (rulings ▸ Twelfth round 16).
SECTION "runtime.asm:@LINE@:phase 1", ROM0
Phase1:
	ld a, $20       ; the d-pad
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	swap a
	ld b, a
	ld a, $10       ; the buttons
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	or b
	ld b, a
	ld a, $30
	ldh [rP1], a
	ld a, b
	and $30         ; Right and Left
	cp $30
	jr nz, .lr
	ld a, b
	and $CF
	ld b, a
.lr
	ld a, b
	and $C0         ; Up and Down
	cp $C0
	jr nz, .ud
	ld a, b
	and $3F
	ld b, a
.ud
	ldh a, [hHeld]
	ld c, a
	cpl
	and b
	ldh [hPressed], a
	ld a, b
	cpl
	and c
	ldh [hReleased], a
	ld a, b
	ldh [hHeld], a
	ret

; The `ret` a vector holds in a scene with no entry for its event (K8).
SECTION "runtime.asm:@LINE@:no dispatch", ROM0
NoDispatch:
	ret

IF DEF(wRaisedH)
; K8 raise's RAISE_UNMARK_ROUTINE (patterns.md §7, cw.inc): zero each link
; of the tick's chain and empty it.
SECTION "runtime.asm:@LINE@:raise unmark", ROM0
RaiseUnmark:
	ld hl, wRaisedH
	ld a, [hl+]
	ld b, [hl]
	ld [hl], $FF
	ld l, a
	ld h, b
.loop
	ld a, [hl]
	ld [hl], 0
	inc l
	ld b, [hl]
	ld [hl], 0
	ld l, a
	ld h, b
	inc b
	jr nz, .loop
	ret
ENDC

; K12 (patterns.md §7): Rand0, one xorshift16 (7, 9, 8) step of the default
; stream (04 §6), HL = next(), A = its low byte, BC and DE kept; Range,
; A = C + HL mod B by 16 restoring steps (B = count, 0 meaning 256), DE
; kept. Ported from spike S1's rt.inc.
SECTION "runtime.asm:@LINE@:rand", ROM0
Rand0:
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

Range:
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
