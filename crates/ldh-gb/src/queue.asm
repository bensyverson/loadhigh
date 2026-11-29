; The write queue's visible lane (04 §7; 06 ▸ Memory layout, ▸ Interrupts
; steps 1 to 3), ported from spike S3's hardware layer
; (fixtures/roms/s7/include/hwlayer.inc, where B = 170 and E = 5 were measured)
; without its `double` lane and its register shadows, which no construct
; the backend lowers needs yet; the shadow OAM is sprites.asm's. ldh-gb appends it to
; runtime.asm in a program that writes, after defining QUEUE, DRAIN_B,
; DRAIN_E, GROUP_CHARGE, QUEUE_END and the REC_ record sizes (and TEXT_U8
; when a text has a u8 hole) from the LIR's write queue, the profile's
; figures.
;
; Records are word-aligned so the drain pops them with SP, and each begins
; with the address of the routine that handles it, so `ret` dispatches
; (S3's threaded code). The queue is a ring of whole records: a WrapRec
; sends the drain back to its start (QFits; review rv119 F1). Layouts,
; low byte first:
;   group  dw GroupRec   ; db charge (H), flags
;   entry  dw EntryCheck ; db charge (length + E), padlen ; dw dest
;          dw copier ; data, padded to even
;   unit   dw UnitCheck ; db charge (PART_CHARGE), bank ; dw dest ; dw src
;          (a parted sprite's unit, copied from the store in ROM by the
;          drain; 04 §7 ▸ Sprite parts, parts.asm)
;   fill   dw EntryCheck ; db charge (length + E), byte ; dw dest
;          dw FillEnd - 2 * length (no data: one byte repeated; question 812)
; A tick's group header is appended with its first entry, so a tick that
; writes nothing queues nothing (04 §7). `hBacklog` is the charges still
; queued in published groups, the record's `display.backlog.visible`.
; The interpreter places its records in the same ring through ldh-target's
; QueueRing, whose sizes the REC_ figures carry: an append that finds no
; room blocks on both sides alike (QBlock; 04 §7 ▸ A full queue stalls the
; tick).
	ASSERT REC_HEADER == 4  ; the group layout above
	ASSERT REC_ENTRY == 8   ; the entry layout above, before its data
	ASSERT REC_COLUMN == 6  ; stream.asm's ColumnRec
	ASSERT REC_UNIT == 8    ; the unit layout above
	ASSERT REC_FILL == 8    ; the fill layout above
	ASSERT FILL_MAX * 2 < 256 ; QAppendFill's copier arithmetic in a byte
	ASSERT REC_WRAP == 2    ; dw WrapRec: QFits keeps it past every record

DEF STOP_NONE EQU 0
DEF STOP_ENTRY EQU 1
DEF STOP_GROUP EQU 2
DEF GROUP_ALLOW_TEAR EQU 1
DEF GROUP_EXEMPT EQU 2  ; a seamless start's first tick: never a tear (seamless.asm)
IF DEF(SPRITES)
DEF LCDC_SHOWN EQU $87  ; LCD on, BG tile data at $8800 (bit 4 clear), BG map $9800, 8x16 objects on, BG on
ELSE
DEF LCDC_SHOWN EQU $81  ; LCD on, BG tile data at $8800 (bit 4 clear), BG map $9800, BG on
ENDC

SECTION "queue.asm:@LINE@:hram", HRAM
hFrameReady:: db        ; the one byte that publishes a frame (04 §7)
hDrainCount:: db        ; published records not yet drained
hLcdOff:: db            ; the VBlank's cut turned the LCD off
hTickOff:: db           ; this tick began with the LCD off
hCutPending:: db        ; a scene change armed the implicit cut
hHdrDone:: db           ; this tick's group header is queued
hTickFlags:: db         ; this tick's group flags
hGroupFlags:: db        ; the drained group's flags
hPendingCount:: db      ; records this tick queued
hCommitCount:: db       ; records the published frame adds
hQHead:: dw
hQTail:: dw
hPendingCharge:: dw
hCommitCharge:: dw
hBacklog:: dw
hTear:: dw
hTearUnallowed:: dw
hGroupFirst:: dw        ; the record after the drained group's header
hStopPos:: dw
hSavedSP:: dw
hTextPtr:: dw
hAppendGroup:: dw       ; the queued header's flags byte
hRoomNeed:: db          ; the entry QReserve makes room for
hRoom:: db              ; the queue's room this tick, saturated at 255
hDrainReq:: db          ; a blocked append's one-shot request for a drain (QBlock)
; wShownBacklog, wShownTear and wShownBlocked (2 bytes each, in a row),
; hBacklog, hTear and hBlocked at the tick's start, the trace's
; `display` after the drain of the frame before (QTickBegin), are WRAM's,
; which ldh-lower places (ldh-ir lir::Kernel::Queue; patterns.md Errata
; 402): only the trace reads them.
hBlocked:: dw           ; the drain requests VBlank has served (question 813)
IF DEF(EMIT_TEAR)
hEmitTear:: db          ; an `emit` inside an `allow tear` block is dispatching
ENDC

SECTION "queue.asm:@LINE@:drain", ROM0
; The budgeted drain of step 3: B = DRAIN_B, then the backlog and a tear,
; a stop at an entry when an entry of its group was applied, in this
; drain or an earlier one (04 §7 ▸ A group over B).
DrainVisible:
	ld b, DRAIN_B
	call DrainCore
; A = the stop class, E = the budget left: the backlog less what landed,
; and the tear. A frame taken beside raster bands runs this in main code
; after its VBlank (raster.asm ▸ RasterSettle). A, B, C, H and L die.
DrainSettle:
	ld b, a
	ld a, DRAIN_B
	sub e
	ld c, a
	ldh a, [hBacklog]
	sub c
	ldh [hBacklog], a
	ldh a, [hBacklog + 1]
	sbc 0
	ldh [hBacklog + 1], a
	ld a, b
	cp STOP_ENTRY
	ret nz
	ldh a, [hStopPos]
	ld c, a
	ldh a, [hGroupFirst]
	cp c
	jr nz, .tear
	ldh a, [hStopPos + 1]
	ld c, a
	ldh a, [hGroupFirst + 1]
	cp c
	ret z
.tear
IF DEF(SEAMLESS)
	ldh a, [hGroupFlags]
	and GROUP_EXEMPT
	ret nz
ENDC
	ld hl, hTear
	call Inc16
	ldh a, [hGroupFlags]
	and GROUP_ALLOW_TEAR
	ret nz
	ld hl, hTearUnallowed
Inc16:
	inc [hl]
	ret nz
	inc hl
	inc [hl]
	ret

; In: B = the budget. Out: A = the stop class, E = the budget left.
; Runs with interrupts off: SP walks the queue.
DrainCore:
	ldh a, [hDrainCount]
	inc a
	ld d, a                 ; D = records left + 1
	ld e, b                 ; E = budget left
	ld [hSavedSP], sp
	ld hl, hQHead
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld sp, hl
DrainNext:
	dec d
	jr z, DrainDone
	ret                     ; dispatch through the record's first word

DrainDone:
	ld [hQHead], sp
	ld c, STOP_NONE
DrainExit:
IF DEF(PARTS_BANKED)
	ldh a, [hUnitBank]      ; a unit left the store's bank mapped
	and a
	jr z, .unbanked
	xor a
	ldh [hUnitBank], a
	ldh a, [hUnitSave]
	ldh [hCurBank], a
	ld [rROMB0], a
.unbanked
ENDC
	ld hl, hSavedSP
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld sp, hl
	ld a, d
	ldh [hDrainCount], a
	ld a, c
	ret

StopEntry:
	ld c, STOP_ENTRY
	jr DrainStop
StopGroup:
	ld c, STOP_GROUP
DrainStop:
	add sp, -4              ; un-pop the record's target and charge words
	ld [hQHead], sp
	ld [hStopPos], sp
	jr DrainExit

; An entry: charge it, load its destination, jump into its copier.
EntryCheck:
	pop bc
	ld a, e
	sub c
	jr c, StopEntry
	ld e, a
	pop hl
	ret

GroupRec:
	pop bc
	ld a, e
	sub c
	jr c, StopGroup
	ld e, a
	ld a, b
	ldh [hGroupFlags], a
	ld [hGroupFirst], sp
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

; The end of the queue's used bytes: the next record is at its start
; (QFits writes it where a record would not fit before the end).
WrapRec:
	ld sp, wQueue
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

; The copiers: pop two bytes, store two, 4.5 M-cycles a byte. An entry
; jumps in 5 bytes of code per pair above the end. An entry never crosses
; a 256-byte page (TextQueue splits it there), so `inc l` suffices.
CopyEvenTop:
REPT 64
	pop bc
	ld [hl], c
	inc l
	ld [hl], b
	inc l
ENDR
CopyEven0:
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

IF DEF(QUEUE_FILL)
; A fill's copier: EntryCheck popped the record's byte into B with its
; charge, and HL is the destination; an entry jumps in 2 bytes of code
; per byte above the end, 3 M-cycles a byte, so a fill drains faster than
; a copy of its length, which its charge (length + E) prices.
FillTop:
REPT FILL_MAX
	ld [hl], b
	inc l
ENDR
FillEnd:
	dec d
	jr z, .done
	ret
.done
	jp DrainDone
ENDC

CopyOddTop:
REPT 63
	pop bc
	ld [hl], c
	inc l
	ld [hl], b
	inc l
ENDR
CopyOdd0:
	pop bc
	ld [hl], c
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

SECTION "queue.asm:@LINE@:main side", ROM0
; Main code, the LCD off (06 ▸ Interrupts step 1's stand-in): a published
; frame is consumed and everything queued lands, unbudgeted, so the
; backlog empties and nothing tears (04 §7 ▸ Scene start).
FlushPublished:
IF DEF(TIMER)
	di                      ; the timer's step nests in neither this step nor the OAM DMA (timer.asm)
ENDC
IF DEF(SOUND)
	call SoundStep          ; step 5a, which no VBlank runs with the LCD off
ENDC
IF DEF(MUSIC)
	call MusicTake          ; step 6's take; the timer ticks the driver (music.rs)
ENDC
	ldh a, [hFrameReady]
	and a
	jr z, .drain
	ldh a, [hCommitCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
	xor a
	ldh [hFrameReady], a
IF DEF(SPRITES)
	call hDMA               ; the frame's shadow OAM, as step 2 copies it
ENDC
IF DEF(SHADOWS)
	call ShadowsPublish     ; step 2's register shadows (shadows.asm)
ENDC
IF DEF(RASTER)
	call RasterShow         ; step 2's line 0 scroll and bands (raster.asm)
	ld hl, wRasterStage     ; armed, though LcdOn quiets the arming
	call RasterApply
	call RasterKeep
ENDC
IF DEF(HUD)
	call HudTake            ; step 2's window (hud.asm)
ENDC
.drain
	di
.again
	ldh a, [hDrainCount]
	and a
	jr z, .done
	ld b, 255
	call DrainCore
	jr .again
.done
	xor a
	ldh [hBacklog], a
	ldh [hBacklog + 1], a
	ei
	ret

; The display on. Its first frame, which the hardware draws blank, runs
; no band entry (the last scene's would read the new scene's pages), and
; a HUD's splits as before.
LcdOn:
IF DEF(RASTER)
	call RasterQuiet        ; raster.asm
ENDC
IF DEF(HUD)
	call HudFrame           ; A = the frame's LCDC
IF !DEF(RASTER)
	push af
	call HudArm
	pop af
ENDC
ELSE
	ld a, LCDC_SHOWN
ENDC
	ldh [rLCDC], a
	xor a
	ldh [hLcdOff], a
	ldh [hTickReady], a     ; its 2 with hLcdOff: the next tick waits for a VBlank
	ret

; A tick's start: an empty queue starts over at its first byte (S3's
; QTickBegin), so a queue the drains keep emptying never wraps; no drain
; runs while nothing is published. hRoom is the tick's room, the bytes an
; append may use without a wrap record: from an empty queue, all of it;
; from a backlog, what lies between the tail and the queue's end or the
; head, whichever is nearer. A drain during the tick only ever moves the
; head on, so this is a lower bound the appends may subtract from
; (QReserve), and QFits is left for the append that needs a wrap record.
; First the backlog and the tears are kept as the trace reads them, after
; the drain that applied the frame before and before any drain a blocked
; append of this tick asks for (06 ▸ Trace format ▸ `display`).
QTickBegin:
	ld hl, wShownBacklog    ; then wShownTear and wShownBlocked
	ldh a, [hBacklog]
	ld [hl+], a
	ldh a, [hBacklog + 1]
	ld [hl+], a
	ldh a, [hTear]
	ld [hl+], a
	ldh a, [hTear + 1]
	ld [hl+], a
	ldh a, [hBlocked]
	ld [hl+], a
	ldh a, [hBlocked + 1]
	ld [hl], a
	ldh a, [hDrainCount]
	and a
	jr nz, .room
	ld a, LOW(wQueue)
	ldh [hQHead], a
	ldh [hQTail], a
	ld a, HIGH(wQueue)
	ldh [hQHead + 1], a
	ldh [hQTail + 1], a
	ld a, 255
	ldh [hRoom], a
	ret
.room
	ldh a, [hQHead + 1]     ; the drain moves the head in VBlank: read it
	ld d, a                 ; until its high byte holds still
	ldh a, [hQHead]
	ld e, a
	ldh a, [hQHead + 1]
	cp d
	jr nz, .room
	ldh a, [hQTail]
	ld l, a
	ldh a, [hQTail + 1]
	ld h, a
	ld a, h
	cp d
	jr nz, .order
	ld a, l
	cp e
.order
	jr c, .below
	ld a, LOW(QUEUE_END - 2) ; the tail at or past the head: to the end
	sub l
	ld c, a
	ld a, HIGH(QUEUE_END - 2)
	sbc h
	ld b, a
	jr .sat
.below
	ld a, e                 ; the tail below the head: up to it
	sub l
	ld c, a
	ld a, d
	sbc h
	ld b, a
	dec bc
.sat
	ld a, b
	and a
	ld a, c
	jr z, .put
	ld a, 255
.put
	ldh [hRoom], a
	ret

; The tick's end: its records and charges become the published frame's,
; and `hFrameReady` is set last (04 §7 ▸ Commit groups). With it,
; hTickReady's 1 is cleared (its 2, the display turned off by a cut
; during the tick, stays for MainLoop), so only a VBlank after both, which takes this
; frame, starts the next tick (runtime.asm ▸ MainLoop). The two stores
; are one step, interrupts off (IME is on here: main code turns it off
; only in short windows, its own drains, SoundPublish's merge of a latch
; not yet taken and MainLoop's test before its halt): cleared first, a VBlank between them would
; set it with the frame untaken; cleared after, a VBlank between them
; would take the frame and set it, and the clear would lose that frame,
; a lag the interpreter does not have. From the `reti` until a VBlank takes
; the frame, main code keeps no register (it returns to MainLoop's wait,
; or with the LCD off to FlushPublished): a VBlank taking a frame beside
; raster bands saves only AF (runtime.asm ▸ VBlank).
Publish:
IF DEF(SEAMLESS)
	call SeamPublish        ; the seamless draw's group counted (seamless.asm)
ENDC
IF DEF(TEXT_WAITS)
	call TextMarks          ; the tick's records counted, its writes' marks set (textwait.asm)
ENDC
IF DEF(CAMERA)
	ld a, [wCamera + 1]     ; the frame's scroll: the camera's whole pixels' low bytes
	ldh [hCamScx], a
	ld a, [wCamera + 4]
	ldh [hCamScy], a
ENDC
IF DEF(RASTER)
	call RasterStage        ; line 0's scroll for the take (raster.asm)
ENDC
IF DEF(BGPAL) && DEF(FADE)
	call BgPalCompose       ; the frame's BGP, wBgPal through the fade (bg_pal.asm)
ENDC
	ldh a, [hPendingCount]
	ldh [hCommitCount], a
	ldh a, [hPendingCharge]
	ldh [hCommitCharge], a
	ldh a, [hPendingCharge + 1]
	ldh [hCommitCharge + 1], a
	xor a
	ldh [hPendingCount], a
	ldh [hPendingCharge], a
	ldh [hPendingCharge + 1], a
	ldh [hHdrDone], a
	ldh [hTickFlags], a
	ld hl, hTickReady       ; so the window is 11 M, under the shortest band HBlank's
	inc a                   ; 12.75 M of slack (06 ▸ VBlank handler ▸ IME discipline)
	di
	ldh [hFrameReady], a
	res 0, [hl]             ; a VBlank's 1 cleared; a cut's 2 (the display off) kept
	reti                    ; `ei` and `ret` with no M between them

; K9 (patterns.md Errata 13): TextStart, then each piece into wTextBuf,
; then TextQueue. DE is kept throughout.
TextStart:
	ld a, LOW(wTextBuf)
	ldh [hTextPtr], a
	ld a, HIGH(wTextBuf)
	ldh [hTextPtr + 1], a
	ret

; HL = a literal: its length, then its glyph numbers.
TextLit:
	push de
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a
	ld a, [hl+]
	and a
	jr z, .end
	ld b, a
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
.end
	ld a, e
	ldh [hTextPtr], a
	ld a, d
	ldh [hTextPtr + 1], a
	pop de
	ret

IF DEF(TEXT_U8)
; A in decimal, no padding, as the game font's digit glyphs. Each digit
; is found in a fixed number of steps (0..2 hundreds; 50 then 20 twice
; then 10 for the tens) rather than a subtraction a count.
TextU8:
	push de
	ld b, a
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a
	ld c, 0                 ; C = 1 once a digit is shown
	ld h, 0
	ld a, b
	cp 100
	jr c, .tens
	sub 100
	ld b, a
	ld h, 1
	cp 100
	jr c, .hundreds
	sub 100
	ld b, a
	ld h, 2
.hundreds
	ld a, h
	call .put
	ld h, 0
.tens
	ld a, b
	cp 50
	jr c, .t20
	sub 50
	ld h, 5
.t20
	cp 20
	jr c, .t20b
	sub 20
	inc h
	inc h
.t20b
	cp 20
	jr c, .t10
	sub 20
	inc h
	inc h
.t10
	cp 10
	jr c, .t
	sub 10
	inc h
.t
	ld b, a                 ; the units digit
	ld a, h
	or c
	ld a, h
	call nz, .put
	ld a, b
	call .put
	ld a, e
	ldh [hTextPtr], a
	ld a, d
	ldh [hTextPtr + 1], a
	pop de
	ret
; A = a digit, stored as its glyph at DE; A, HL and C clobbered.
.put
	ld hl, GlyphDigits
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	ld [de], a
	inc de
	ld c, 1
	ret
ENDC

; Queues wTextBuf's glyphs as a write from BC in video memory: one entry,
; or two where it would cross a 256-byte page (ldh-target's
; WriteBudget::shape); nothing for an empty text.
TextQueue:
	push de
	ld d, b
	ld e, c
	ldh a, [hTextPtr]
	sub LOW(wTextBuf)
	jr z, .done
	ld c, a                 ; C = glyphs left
	ld hl, wTextBuf
.piece
	ld a, e
	cpl
	inc a                   ; the room left in the page; 0 is all 256
	jr z, .whole
	cp c
	jr nc, .whole
	ld b, a
	jr .append
.whole
	ld b, c
.append
	push bc
	call QAppendEntry
	pop bc
	ld a, c
	sub b
	ld c, a
	jr nz, .piece
.done
	pop de
	ret

; A tick's write opted in to tearing opts in its whole group (question
; 451): this tick's flags, and the header if it is queued already.
TearOptIn:
	ldh a, [hTickFlags]
	or GROUP_ALLOW_TEAR     ; kept beside GROUP_EXEMPT, which a seamless
	ldh [hTickFlags], a     ; start's first tick sets (review rv166 F3)
	ldh a, [hHdrDone]
	and a
	ret z
	ldh a, [hAppendGroup]
	ld l, a
	ldh a, [hAppendGroup + 1]
	ld h, a
	set 0, [hl]
	ret

; A one-byte entry — every `settile` — without the general path's copier
; arithmetic and copy loop; the record is QAppendEntry's for length 1, but
; for its pad byte, which the copier pops and never stores. In: A = the
; byte, DE = its destination. Out: A, BC, DE and HL clobbered.
QAppendTile:
	push de
	ld c, a                 ; the data
	ld a, REC_ENTRY + 2
	call QReserve           ; HL = the tail
	ld a, LOW(EntryCheck)
	ld [hl+], a
	ld a, HIGH(EntryCheck)
	ld [hl+], a
	ld a, 1 + DRAIN_E
	ld [hl+], a             ; the charge
	ldh a, [hPendingCharge]
	add 1 + DRAIN_E
	ldh [hPendingCharge], a
	jr nc, .noCarry
	ldh a, [hPendingCharge + 1]
	inc a
	ldh [hPendingCharge + 1], a
.noCarry
	ld a, 2
	ld [hl+], a             ; padlen
	pop de
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; the destination
	ld a, LOW(CopyOdd0)
	ld [hl+], a
	ld a, HIGH(CopyOdd0)
	ld [hl+], a             ; the copier, which copies this one byte
	ld a, c
	ld [hl+], a             ; the byte, then the pad it never copies
	ld [hl+], a
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ret

IF DEF(SETTILE16) || DEF(STREAM16) || DEF(EDITS16) || DEF(RINGRAM16)
; A two-byte entry — a `cell 16` settile's tile row — as QAppendEntry
; queues one of length 2, without its copier arithmetic and copy loop.
; In: B = the byte for DE, C = the byte after it, DE = the destination
; (within one page). Out: A and HL clobbered; BC and DE kept.
QAppendPair:
	ld a, REC_ENTRY + 2
	call QReserve           ; HL = the tail
	ld a, LOW(EntryCheck)
	ld [hl+], a
	ld a, HIGH(EntryCheck)
	ld [hl+], a
	ld a, 2 + DRAIN_E
	ld [hl+], a             ; the charge
	call AddCharge
	ld a, 2
	ld [hl+], a             ; padlen
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; the destination
	ld a, LOW(CopyEven0 - 5)
	ld [hl+], a
	ld a, HIGH(CopyEven0 - 5)
	ld [hl+], a             ; the copier's last pair
	ld a, b
	ld [hl+], a
	ld a, c
	ld [hl+], a             ; the two bytes
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ret
ENDC

IF DEF(QUEUE_FILL)
; A fill entry — a `clear`'s row — one byte repeated, whatever its length
; 8 bytes of the ring (ldh-target's QueueRing::fill; question 812 (b)).
; In: A = the byte, DE = the destination, B = the length (1 to FILL_MAX,
; within one page). Out: DE past the run; A, C and HL clobbered; B kept.
QAppendFill:
	ld c, a                 ; the byte
	ld a, REC_FILL
	call QReserve           ; HL = the tail
	ld a, LOW(EntryCheck)
	ld [hl+], a
	ld a, HIGH(EntryCheck)
	ld [hl+], a
	ld a, b
	add DRAIN_E
	ld [hl+], a             ; the charge
	call AddCharge
	ld a, c
	ld [hl+], a             ; the byte, where a copy has its padlen
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; the destination
	ld a, b
	add a
	ld c, a                 ; the copier: FillEnd - 2 * length
	ld a, LOW(FillEnd)
	sub c
	ld [hl+], a
	ld a, HIGH(FillEnd)
	sbc 0
	ld [hl+], a
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ld a, e
	add b
	ld e, a
	adc d
	sub e
	ld d, a
	ret
ENDC

; In: DE = destination, HL = source, B = length (1 to 128, within one
; page). Out: DE and HL past the bytes queued; B kept.
; textvar.asm's VtTile writes this record for a 16-byte tile itself, so a
; change to the record's layout changes it too.
QAppendEntry:
	push hl                 ; the source
	ld a, b
	inc a
	and $FE
	ld c, a                 ; C = padlen
	add REC_ENTRY
	call QReserve           ; HL = the tail
	ld a, LOW(EntryCheck)
	ld [hl+], a
	ld a, HIGH(EntryCheck)
	ld [hl+], a
	ld a, b
	add DRAIN_E
	ld [hl+], a             ; the charge
	call AddCharge
	ld a, c
	ld [hl+], a
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; the destination
	push de
	push hl
	; the copier: (CopyEven0 or CopyOdd0) - 5 * (length / 2)
	ld a, b
	srl a
	ld e, a
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, hl
	add hl, de
	ld de, CopyEven0
	bit 0, b
	jr z, .even
	ld de, CopyOdd0
.even
	ld a, e
	sub l
	ld e, a
	ld a, d
	sbc h
	ld d, a
	pop hl
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a
	pop de                  ; the destination; the stack holds the source
	push de
	ld d, h
	ld e, l                 ; DE = where the data goes
	ld hl, sp + 2
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the source
	push bc
	ld a, c
	srl a
	ld c, a                 ; padlen is even: copy it a pair at a time
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	ld a, [hl+]
	ld [de], a
	inc de
	dec c
	jr nz, .copy
	pop bc
	ld a, e
	ldh [hQTail], a
	ld a, d
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	pop de                  ; the destination
	pop hl                  ; the source
	ld a, l
	add b
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, e
	add b
	ld e, a
	adc d
	sub e
	ld d, a
	ret

; The tick's group header, before its first entry; BC and DE kept.
; In: HL = the tail QReserve left. QReserve has already made room for
; the header and the entry it precedes, so this only writes it; HL is
; clobbered, and QReserve reads hQTail after.
AppendHeader:
	ld a, LOW(GroupRec)
	ld [hl+], a
	ld a, HIGH(GroupRec)
	ld [hl+], a
	ld a, GROUP_CHARGE
	ld [hl+], a
	ldh a, [hPendingCharge]
	add GROUP_CHARGE
	ldh [hPendingCharge], a
	jr nc, .noCharge
	ldh a, [hPendingCharge + 1]
	inc a
	ldh [hPendingCharge + 1], a
.noCharge
	ld a, l
	ldh [hAppendGroup], a
	ld a, h
	ldh [hAppendGroup + 1], a
	ldh a, [hTickFlags]
	ld [hl+], a
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ld a, 1
	ldh [hHdrDone], a
	ret

; A = a charge, added to this tick's; BC, DE and HL kept.
AddCharge:
	push hl
	ld hl, hPendingCharge
	add [hl]
	ld [hl+], a
	jr nc, .n
	inc [hl]
.n
	pop hl
	ret

; In: A = an entry's bytes. Makes room for the entry, and for the tick's
; group header before it when the tick has none queued yet, the two
; together, so a group's first entry follows its header (the drain's
; tear test), and appends the header. A full queue blocks the append
; until a drain makes room (QBlock). Out: HL = the tail. BC and DE kept.
QReserve:
IF DEF(EMIT_TEAR)
	push af
	ldh a, [hEmitTear]      ; an `emit` inside an `allow tear` block is
	and a                   ; dispatching: its handlers' writes opt in
	call nz, TearOptIn      ; (ldh-gb code.rs, Op::Emit's `tear`)
	pop af
ENDC
	ldh [hRoomNeed], a
	ld l, a                 ; L = the room this append wants
	ldh a, [hHdrDone]
	and a
	jr nz, .need
	ld a, l
	add REC_HEADER          ; the tick's header, before its first entry
	ld l, a
.need
	ldh a, [hRoom]          ; the tick's room: enough for these, no wrap
	cp l
	jr c, .slow
	sub l
	ldh [hRoom], a
	ldh a, [hHdrDone]
	and a
	jr nz, .tail
	ldh a, [hQTail]
	ld l, a
	ldh a, [hQTail + 1]
	ld h, a
	call AppendHeader
.tail
	ldh a, [hQTail]
	ld l, a
	ldh a, [hQTail + 1]
	ld h, a
	ret
.slow
	ldh a, [hRoomNeed]
.try
	ldh a, [hHdrDone]
	and a
	ldh a, [hRoomNeed]
	jr nz, .room
	add REC_HEADER
.room
	call QFits
	jr c, .fits
	call QBlock             ; a drain, or with the LCD off a landing, made room
	jr .try
.fits
	xor a
	ldh [hRoom], a          ; this append may have wrapped
	ldh a, [hHdrDone]
	and a
	ret nz
	call AppendHeader
	ldh a, [hQTail]
	ld l, a
	ldh a, [hQTail + 1]
	ld h, a
	ret

; The queue is a ring of whole records (review rv119 F1: as a line that
; restarted only when empty, a backlog that never emptied grew it to
; QFull). In: A = a record's bytes. Out: carry and HL = the tail when the
; record fits there in one piece, short of the head (the head equal to the
; tail is an empty queue); where it would not fit before the queue's end
; but fits at its start short of the head, a WrapRec goes at the tail and
; the tail moves to the start first, so two bytes are kept for one. No
; carry, and nothing written, when it does not fit. BC and DE kept.
	ASSERT LOW(wQueue) == 0
	ASSERT LOW(QUEUE_END) == 0
QFits:
	push de
	push bc
	ld c, a
.head
	ldh a, [hQHead + 1]     ; the drain moves the head in VBlank: read it
	ld d, a                 ; until its high byte holds still
	ldh a, [hQHead]
	ld e, a
	ldh a, [hQHead + 1]
	cp d
	jr nz, .head
	ldh a, [hQTail]
	ld l, a
	ldh a, [hQTail + 1]
	ld h, a
	ld a, h
	cp d
	jr nz, .order
	ld a, l
	cp e
.order
	jr c, .below
	push hl                 ; the tail at or past the head: room to the end
	ld a, l
	add c
	ld l, a
	adc h
	sub l
	ld h, a
	inc hl
	inc hl
	ld a, h
	cp HIGH(QUEUE_END)
	jr c, .atEnd
	jr nz, .wrap
	ld a, l
	and a
	jr z, .atEnd
.wrap
	ld h, HIGH(wQueue)      ; the record at the start must end short of the
	ld l, c                 ; head, or no wrap is written yet (ldh-target's
	ld a, h                 ; QueueRing::fit): head and tail never meet
	cp d
	jr nz, .wcmp
	ld a, l
	cp e
.wcmp
	pop hl
	jr nc, .no
	ld a, LOW(WrapRec)
	ld [hl+], a
	ld [hl], HIGH(WrapRec)
	ld hl, hPendingCount
	inc [hl]
	ld hl, wQueue
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	jr .below
.atEnd
	pop hl
	jr .yes
.below
	push hl                 ; the tail below the head: room up to it
	ld a, l
	add c
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, h
	cp d
	jr nz, .cmp
	ld a, l
	cp e
.cmp
	pop hl
	jr nc, .no
.yes
	pop bc
	pop de
	scf
	ret
.no
	pop bc
	pop de
	and a
	ret

; The LCD off and the queue full: this tick's records so far land now,
; unbudgeted, as its end would land them, and the queue starts over, so
; the tick's later writes are a group of their own. BC, DE and HL kept.
FlushPending:
	push bc
	push de
	push hl
IF DEF(TEXT_WAITS)
	call TextMarks
ENDC
	ldh a, [hPendingCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
	xor a
	ldh [hPendingCount], a
	ldh [hPendingCharge], a
	ldh [hPendingCharge + 1], a
	ldh [hHdrDone], a
	call FlushPublished.drain
	call QTickBegin
	pop hl
	pop de
	pop bc
	ret

; A full queue (04 §7 ▸ A full queue stalls the tick). With the LCD off
; no VBlank comes, and the tick lands unbudgeted (04 §7 ▸ Scene start), so
; what the queue holds lands now (FlushPending). Otherwise the append
; sets the one-shot request and waits; the next VBlank, which publishes
; nothing while a tick runs, runs one budgeted drain and clears it
; (runtime.asm ▸ VBlank), a lag frame, and QReserve tries again. A cut
; armed this tick turns the LCD off at that VBlank instead, and what the
; queue holds lands then. With nothing published and no cut armed, no
; drain can make room: the tick's own records pass the ring, and the ROM
; stops at QFull (the interpreter's queue_full; question 549).
; The wait tests one byte, hTickReady, so its window is 9 M (06 ▸ VBlank
; handler, Revision 1031): its 1, cleared before the ask (Publish clears
; it anyway), comes back with the next VBlank, which serves a request
; set by then; its 2 is a cut's step 1. BC, DE and HL kept.
QBlock:
	ldh a, [hLcdOff]
	and a
	jp nz, FlushPending
	ldh a, [hCutPending]
	and a
	jr nz, .ask
	ldh a, [hDrainCount]
	and a
	jr z, QFull
.ask
	push hl
	ld hl, hTickReady
	res 0, [hl]             ; one instruction, so a cut's 2 is never lost
	pop hl
	ld a, 1
	ldh [hDrainReq], a
.wait
	di                      ; tested and halted with IME off, as MainLoop does
	ldh a, [hTickReady]
	and a
	jr nz, .woke
	halt
	ei
	nop
	jr .wait
.woke
	ei
	dec a
	ret z                   ; 1: a VBlank since the clear (QReserve tries again)
	xor a                   ; 2: a cut's step 1 turned the display off
	ldh [hDrainReq], a
	jp FlushPending

QFull:
	ld b, b
	jr QFull
