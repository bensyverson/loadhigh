; The hardware layer every program links (06 ▸ Stages 5, ▸ Interrupts),
; ported from spike S2's order runtime (S2's retired include/order.inc,
; r13.inc, r19.inc, r19_scenes.inc) and S1's cw.inc (S1's retired include).
; ldh-gb puts it after the program's state, whose labels it reads, and
; before the program's code, which defines what it calls: ProgramInit
; (start-up's program part), TickScene (phases 3 and 4 of the current
; scene) and Phase5. Each SECTION's name is `runtime.asm:<line>:<part>`;
; the emitter writes the line.

DEF rP1 EQU $FF00
DEF rIF EQU $FF0F
DEF rLCDC EQU $FF40
DEF rLY EQU $FF44
DEF rBGP EQU $FF47
DEF rIE EQU $FFFF
DEF RST_JPHL EQU $08

; The ROM header (06 ▸ Banking): the layout and save RAM ldh-gb's
; cartridge.rs gives as CART_TYPE and CART_RAM, and the title's 15 bytes
; as CART_TITLE. rgbfix, which gbcli's build runs with -v, writes the
; logo and both checksums.
SECTION "runtime.asm:@LINE@:header", ROM0[$0100]
	nop
	jp Start
	ds $0134 - @, 0
	db {CART_TITLE}
	ds $0147 - @, 0
	db CART_TYPE    ; cartridge type: ROM only, MBC5, or MBC5+RAM+BATTERY
	db $00          ; ROM size: 32 KB (rgbfix -p pads to it)
	db CART_RAM     ; cartridge RAM: none, 8 KiB or 32 KiB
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
IF DEF(RASTER)
SECTION "runtime.asm:@LINE@:guard 2", ROM0[$0043]
	ds $48 - $43, 0
; The STAT vector's first three instructions write the next line's SCX
; (raster.asm); the eight bytes reach timer.asm's vector at $0050.
SECTION "runtime.asm:@LINE@:stat vector", ROM0[$0048]
	push af
	ldh a, [hRasterNX]
	ldh [rSCX], a
	jp hRasterJump
IF DEF(TIMER)
ELSE
SECTION "runtime.asm:@LINE@:guard 3", ROM0[$50]
	ds $100 - $50, 0
ENDC
ELIF DEF(HUD)
SECTION "runtime.asm:@LINE@:guard 2", ROM0[$0043]
	ds $48 - $43, 0
SECTION "runtime.asm:@LINE@:stat vector", ROM0[$0048]
	jp HudSplit
IF DEF(TIMER)
SECTION "runtime.asm:@LINE@:guard 3", ROM0[$004B]
	ds $50 - $4B, 0
ELSE
SECTION "runtime.asm:@LINE@:guard 3", ROM0[$004B]
	ds $100 - $4B, 0
ENDC
ELIF DEF(TIMER)
SECTION "runtime.asm:@LINE@:guard 2", ROM0[$0043]
	ds $50 - $43, 0
ELSE
SECTION "runtime.asm:@LINE@:guard 2", ROM0[$0043]
	ds $100 - $43, 0
ENDC
IF DEF(TIMER)
; timer.asm's vector is at $0050
SECTION "runtime.asm:@LINE@:guard 4", ROM0[$0053]
	ds $100 - $53, 0
ENDC

SECTION "runtime.asm:@LINE@:hram", HRAM
hHeld:: db              ; phase 1's latch (patterns.md K14, §10)
hPressed:: db
hReleased:: db
hTickReady:: db         ; the VBlank handler's step 4: 1 a tick, 2 the display off (MainLoop)
hT0:: ds 8              ; expression temporaries, hT0-hT7 (patterns.md §1)
hWide:: ds 4            ; a wide compare's or sum's first operand (patterns.md C11, W3; Errata 11, 12)
hOther:: dw             ; phase 4: the other slot of an `on hit` (patterns.md §10, Errata 12)
hRejoin:: db            ; a later `race` branch won: the walk goes back to the parent's turn (patterns.md Errata 35)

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
	; Video memory starts blank (the boot ROM leaves its logo there), and
	; BGP shows each color index as its shade (09 ▸ Palettes), in every
	; program: the interpreter draws a cell nothing wrote blank. The LCD
	; is turned off only in VBlank. A program with a write queue keeps it
	; off, since the start scene's tick 0 runs with it off (04 §7 ▸ Scene
	; start); another turns it back on once ProgramInit has copied its
	; tiles, as the boot ROM left it: video memory drops writes in mode 3.
.vblank
	ldh a, [rLY]
	cp 144
	jr c, .vblank
	xor a
	ldh [rLCDC], a
	ld hl, $8000
	ld bc, $2000
.clrv
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .clrv
	ld a, $E4
	ldh [rBGP], a
IF DEF(FADE)
	ldh [hPal], a   ; the palettes' shadow, unshifted (fade.asm)
ENDC
IF DEF(QUEUE)
IF DEF(SPRITES)
	call SpritesInit
ENDC
IF DEF(PICTURES)
	call PicturesInit
ENDC
IF DEF(RASTER)
	call RasterInit
ENDC
	ld a, 1
	ldh [hLcdOff], a
	inc a
	ldh [hTickReady], a     ; 2: the display off, as MainLoop reads it
	call QTickBegin
ENDC
	call ProgramInit        ; copies the tiles with the display off in every program
IF !DEF(QUEUE)
	ld a, $81               ; LCD on, BG on, BG tile data at $8800 (bit 4 clear: objects keep $8000)
	ldh [rLCDC], a
ENDC
IF DEF(SOUND)
	call SoundInit
ENDC
	ld a, 1
	ld [wReady], a
	xor a
	ldh [rIF], a
IF DEF(HUD)
	ld a, $40
	ldh [rSTAT], a  ; the HUD's split on LYC (hud.asm)
	ld a, 3
ELIF DEF(RASTER)
	ld a, $40
	ldh [rSTAT], a  ; a band's entry on LYC (raster.asm)
	ld a, 3
ELSE
	inc a
ENDC
	ldh [rIE], a    ; VBlank, and STAT for a HUD (06 ▸ Interrupts ▸ Enabled sources)
	jr MainLoop     ; IME stays off: MainLoop's test is made with it off

; One tick per frame (04 §3): phase 1 latches input, TickScene runs phases
; 3 and 4, Phase5 the lifecycle; then wTicks += 1, the tick's last write,
; the boundary the oracle stops on (project/design/trace.md). With a write
; queue the tick then publishes its frame (queue.asm); with the LCD off
; (a scene's first tick, 04 §7 ▸ Scene start) no VBlank comes, so main
; code stands in for steps 2 and 3, landing the published frame
; unbudgeted before the tick and after it, then turns the LCD on (06 ▸
; Interrupts step 1). With a write queue, Publish clears hTickReady, so a
; tick starts only on a VBlank since its predecessor ended, which took
; that tick's published frame: a tick never starts while a frame is
; untaken (04 §7, the tick-locked drain), though a HUD's split also
; wakes the halt, and a VBlank during a tick that overran is forgotten,
; as the interpreter's lag frame is (review rv141 F1). Without a queue
; the tick's end clears the flag, for the same reason.
;
; The wait tests the flags with interrupts off and halts with them still
; off (leaf WcEyHo): with IME on, a VBlank between the test and the
; `halt` would set hTickReady, or (a cut) turn the display off, and the
; `halt` would then sleep to the next VBlank (a lag frame only the ROM
; has) or, the display off, for ever. With IME off, `halt` ends as soon
; as an enabled interrupt is pending without dispatching it, and the
; `ei` lets it in one instruction later, before the next test. If one is
; already pending at the `halt`, the halt bug runs the `ei` twice, which
; is harmless. The test is one byte, so the window from the `di` to the
; dispatch is 10 M, under the shortest band HBlank's 12.75 M of slack
; (06 ▸ VBlank handler, Revision 1031): hTickReady is 1 for a tick with
; the display on, set by a VBlank, and 2 while hLcdOff is set, written
; where the display goes off (start-up, a cut's step 1) and cleared by
; LcdOn; Publish clears only its 1, so a cut during the tick keeps the 2.
MainSleep:
	halt
	ei
	nop             ; the instruction `ei` waits for; the interrupt runs after it
MainLoop:
	di
	ldh a, [hTickReady]
	and a
	jr z, MainSleep
IF DEF(QUEUE)
	dec a
	jr z, .tick             ; 1: a tick, the display on; 2: the display off
	call FlushPublished     ; turns IME on
IF DEF(PARTS)
	call PartsReload        ; parted sprites loaded whole with the display off (parts.asm)
ENDC
IF DEF(CUT)
	ld a, [wCutBody]
	and a
	jr z, .picture
	call CutBetween         ; a cut's body, between ticks (cut.asm)
	jr MainLoop
.picture
ENDC
IF DEF(HUD)
	call HudBlank           ; the new scene's window rows blanked (hud.asm)
ENDC
IF DEF(MAPS)
	call ScenePicture       ; the scene's map, unqueued (patterns.md Errata 20)
ENDC
	ld a, 1
	jr .begin
.tick
	ei
IF DEF(RASTER)
	nop                     ; the instruction `ei` waits for, so IME is on before the call: the window ends at 12 M, not 17
	call RasterSettle       ; the take's bookkeeping, VBlank's step 3 (raster.asm)
ENDC
	xor a
.begin
	ldh [hTickOff], a
	call QTickBegin
IF DEF(PARTS)
IF !DEF(SEAMLESS)
	call StreamDue  ; a starved stream's frame, before the tick (starve.asm)
ENDC
ENDC
IF DEF(CANVASES)
	xor a
	ld [wCvFresh], a        ; no scene started in this tick yet (canvas.asm)
ENDC
IF DEF(ANIMTILES)
	xor a
	ld [wAnimFresh], a      ; likewise for the tile animation (animtiles.asm)
ENDC
IF DEF(SEAMLESS)
	call SeamTick   ; a seamless change moved on, or its map draw queued (seamless.asm)
ENDC
ELSE
	ei
ENDC
IF DEF(FADE)
	call FadeStep   ; the palette shadows' step for this tick's frame (fade.asm)
ENDC
	call Phase1
IF DEF(CUT)
	call CutTick    ; a cut's lift at the start of phase 3, or a fade-in tick (cut.asm)
	jr c, .frozen
	call TickScene
.frozen
ELSE
	call TickScene
ENDC
	call Phase5
IF DEF(ANIMS)
	call AnimStep   ; phase 6's animation step (patterns.md Errata 22)
ENDC
IF DEF(ANIMTILES)
	call AnimTilesStep      ; the tile animation's step, ahead of the streamer (animtiles.asm)
ENDC
IF DEF(STREAM)
	call StreamStep ; the camera streamer, last of the tick's writes (stream.asm)
ENDC
IF DEF(CANVASES)
	call CanvasTrickle      ; the canvases' dirty tiles, in the room left (canvas_trickle.asm)
ENDC
IF DEF(TSTREAM)
	call TilesStep  ; a seamless change's tilesets, in the room left, ahead of the parts' (tile_scopes.asm)
ENDC
IF DEF(PARTS)
	call PartsStep  ; parted sprites' tiles, in the room left (parts.asm)
ENDC
IF DEF(SPRITES)
	call Phase6     ; the shadow OAM (04 §7 ▸ Sprites), which no state reads
ENDC
IF DEF(RASTER)
	call RasterFill ; the bands' pages, when what they read changed (raster.asm)
ENDC
IF DEF(SOUND)
	call SoundPublish       ; the effect player, then the marks to the latch (04 §7a)
ENDC
IF DEF(MUSIC)
	call MusicPublish       ; the mask, a start, the driver's state (music.rs)
ENDC
	ld hl, wTicks
IF DEF(QUEUE)
	inc [hl]
	jr nz, .ticked
	inc hl
	inc [hl]
	jr nz, .ticked
	inc hl
	inc [hl]
	jr nz, .ticked
	inc hl
	inc [hl]
.ticked
	call Publish
	ldh a, [hTickOff]
	and a
	jr z, MainLoop
	call FlushPublished
IF DEF(CUT)
	ld a, [wCutBody]
	and a
	jr z, .on
	xor a                   ; a cut armed in a display-off tick: its body runs
	ldh [hCutPending], a    ; with the LCD still off (cut.asm; Errata 87)
	call CutBetween
	jp MainLoop
.on
ENDC
	call LcdOn
IF DEF(ANIMTILES)
	jp MainLoop             ; the tile animation's call put the loop out of a jr's reach in a program with every kernel
ELSE
	jr MainLoop
ENDC
ELSE
	inc [hl]
	jr nz, .ticked
	inc hl
	inc [hl]
	jr nz, .ticked
	inc hl
	inc [hl]
	jr nz, .ticked
	inc hl
	inc [hl]
.ticked
IF DEF(SOUND)
	; The latch handed to step 5a after the wTicks write, as one step with
	; the clear (MainLoop's test runs with interrupts off as well), so the
	; next VBlank both steps it and starts the next tick (Revision 1029).
	ld a, 1
	di
	ldh [hSndSet], a
ENDC
IF DEF(MUSIC)
	ld a, 1                 ; the next VBlank takes the tick's music (music.rs)
	di
	ld [wMusTake], a
ENDC
	xor a
	ldh [hTickReady], a     ; a VBlank during the tick is forgotten, as with a queue
	jr MainLoop
ENDC

; 06 ▸ Interrupts ▸ VBlank handler, fixed order. With a write queue:
; step 1, a scene change's cut turns the LCD off and skips to the end;
; step 2, a published frame is taken, its shadow OAM copied by DMA in a
; program that draws sprites, and the register shadows in one that has them (shadows.asm: SCX and SCY with a camera); step 3, the budgeted drain, only when step 2 ran (the
; drain is tick-locked, 04 §7), or on a frame that publishes nothing when
; a blocked append asked for one (04 §7 ▸ A full queue stalls the tick). Then step 4, the tick-ready flag; in a
; program with sound, step 5 and 5a, the sound step, which a cut's step 1
; goes to as well; step 6, the music driver, in a program with a song
; (music.rs: the take beside a taken frame, else the driver's tick); and
; step 7.
; With a write queue step 5a runs only beside a published frame (the take,
; or a cut's step 1 with one waiting), so a tick's latch goes out with its
; frame and never before its wTicks write: SoundPublish hands the latch
; over before that write (06 ▸ VBlank handler, Revision 1029). Without a
; queue the tick's end hands it over (MainLoop ▸ .ticked).
SECTION "runtime.asm:@LINE@:vblank", ROM0
VBlank:
	push af
IF DEF(QUEUE)
	ldh a, [hCutPending]
	and a
	jr z, .published
	ldh a, [rLCDC]
	res 7, a
	ldh [rLCDC], a
	xor a
	ldh [hCutPending], a
	inc a
	ldh [hLcdOff], a
	inc a
	ldh [hTickReady], a     ; 2: the display off, in the byte MainLoop and QBlock test
IF DEF(TIMER)
	call TimerStart         ; the timer paces the sound until the next VBlank (timer.asm)
ENDC
IF DEF(SOUND)
	ldh a, [hFrameReady]    ; step 5a only with a frame published: one cut
	and a                   ; mid-tick leaves the latch to FlushPublished
	jr z, .cut
	ei
	call SoundStep
.cut
ENDC
IF DEF(MUSIC)
	ei
	call MusicTick          ; step 6, the frame the cut turns off (music.rs)
ENDC
	pop af
	reti
.published
IF DEF(TIMER)
	ldh a, [rTAC]
	bit 2, a        ; TAC_4096's enable bit: the LCD was off since the last VBlank
	call nz, TimerStop
ENDC
	ldh a, [hFrameReady]
	and a
	jr z, .request
IF DEF(RASTER)
; A frame taken beside bands keeps only AF: main code holds no register
; while a frame waits to be taken (from Publish's `reti` it only returns to
; MainLoop's wait, queue.asm ▸ Publish), and every M-cycle before the
; reti delays line 0's HBlank handler (patterns.md Errata 328). The
; backlog's charge is added in main code too (raster.asm ▸ RasterSettle).
	ldh a, [hCommitCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
ELSE
	push bc
	push de
	push hl
	ldh a, [hCommitCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
	ld hl, hCommitCharge
	ldh a, [hBacklog]
	add [hl]
	ldh [hBacklog], a
	inc l
	ldh a, [hBacklog + 1]
	adc [hl]
	ldh [hBacklog + 1], a
ENDC
	xor a
	ldh [hFrameReady], a
IF DEF(SPRITES)
	call hDMA       ; the published frame's shadow OAM
ENDC
IF DEF(SHADOWS)
	call ShadowsPublish     ; the published frame's register shadows (shadows.asm)
ENDC
IF DEF(RASTER)
	ld a, [wRasterStage + RS_L0]   ; its line 0 scroll, staged (raster.asm
	ldh [rSCX], a                  ; ▸ RasterShow, inline)
	ld a, [wRasterStage + RS_L0 + 1]
	ldh [rSCY], a
IF DEF(HUD)
	ld a, [wHudNext + 1]   ; its line 0 window (hud.asm ▸ HudShow, inline)
	ldh [rWY], a
	ld a, WX_SHOWN
	ldh [rWX], a
	ld a, [wHudNext + 2]
	ldh [rLCDC], a
ENDC
IF DEF(RASTER_S)
	ld a, [wRasterStage + RS_L0S]  ; its line 0 LCDC, a `show` band's
	ldh [rLCDC], a
ENDC
	ld b, DRAIN_B           ; step 3, whose bookkeeping main code does
	call DrainCore          ; (raster.asm ▸ RasterSettle)
	ld d, a
	ld hl, wRasterStage     ; armed at once: line 0's HBlank may be near
	RASTER_APPLY            ; its staged head (raster_stage.asm)
	ld hl, wTakeDrain
	ld [hl], d              ; the stop class and budget left, to settle
	inc hl
	ld [hl], e
	ld a, 1                 ; step 4 and on, as below, with no register to pop
	ldh [hTickReady], a
IF DEF(SOUND)
	ei
	call SoundStep
ENDC
IF DEF(MUSIC)
	ei
	call MusicFrame         ; step 6, the taken frame's music (music.rs)
ENDC
	pop af
	reti
ELSE
IF DEF(HUD)
	call HudShow            ; its line 0 window (hud.asm)
ENDC
	call DrainVisible
IF DEF(HUD)
	call HudTakeArm         ; its window's scene and first split (hud.asm)
ENDC
	pop hl
	pop de
	pop bc
	ld a, 1                 ; step 4
	ldh [hTickReady], a
IF DEF(SOUND)
	ei
	call SoundStep          ; step 5a, with the frame taken
ENDC
IF DEF(MUSIC)
	ei
	call MusicFrame         ; step 6, the taken frame's music (music.rs)
ENDC
	pop af
	reti
ENDC
.request
IF DEF(FRAME_REGS)
	push bc
	push de
	push hl
	call .line0             ; a lag frame shows the window and bands again
	ldh a, [hDrainReq]      ; a blocked append's drain, on a frame that
	and a                   ; publishes nothing (queue.asm ▸ QBlock)
	jr z, .arm
ELSE
	ldh a, [hDrainReq]
	and a
	jr z, .ready
	push bc
	push de
	push hl
ENDC
	xor a
	ldh [hDrainReq], a
	ld hl, hBlocked         ; the request served: `display.blocked` (question 813)
	inc [hl]
	jr nz, .drain
	inc hl
	inc [hl]
.drain
	call DrainVisible
.arm
IF DEF(RASTER)
	ld hl, wRasterKept      ; the bands' and splits' schedule the last
	call RasterApply        ; frame taken showed (raster.asm)
ELIF DEF(HUD)
	call HudArm             ; the first split (hud.asm)
ENDC
	pop hl
	pop de
	pop bc
.ready
ENDC
	ld a, 1
	ldh [hTickReady], a
IF DEF(SOUND)
IF !DEF(QUEUE)
	ei
	call SoundStep  ; step 5a (06 ▸ Interrupts)
ENDC
ENDC
IF DEF(MUSIC)
	ei
IF DEF(QUEUE)
	call MusicTick  ; step 6, a frame that takes nothing (music.rs)
ELSE
	call MusicTaken ; step 6, the ended tick's music if one ended (music.rs)
ENDC
ENDC
	pop af
	reti
IF DEF(FRAME_REGS)
; A lag frame's line 0 window and scroll registers, those the last frame
; taken showed (a frame taken writes its own: RasterShow, HudShow), before
; the drain. Only line 0's registers go ahead of the drain, which B was
; measured to fit beside; the STAT schedule's arming follows it, and a
; frame taken leaves its bookkeeping to main code (patterns.md Errata 303
; and 328; 06 ▸ VBlank handler). A dies.
.line0
IF DEF(HUD)
	call HudFrame           ; WY and WX, and A = the frame's LCDC
	ldh [rLCDC], a
ENDC
IF DEF(RASTER)
	jp RasterFrame          ; line 0's scroll (raster.asm)
ELSE
	ret
ENDC
ENDC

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
