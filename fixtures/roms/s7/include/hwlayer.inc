; LoadHigh hardware layer, spike S3(a)(b): the VBlank handler, the write
; queue's drain, the LCD-off flush, and the append API main code uses.
; Built to design part 6 ▸ Interrupts (steps 1–7) and part 5 ▸ Sprites,
; Background, Cuts (main checkout, second-check fixes K1, K3, n2, n3).
;
; A test defines, before including this file (all optional):
;   QSIZE    queue bytes (multiple of 256), default 1024
;   DRAIN_B  the per-frame budget B, in charged bytes, default 150
;   DRAIN_E  the per-entry charge E, in byte-equivalents, default 5
;   GROUP_CHARGE, FLIP_CHARGE  a group header's and a flip's charge, default
;            DRAIN_E (04 §7 now says H = 8 and F = 11; tests opt in)
;   TICK_LOCK  the tick-locked drain (04 §7, 06 step 3, Revision 3): a frame
;            with nothing published runs no drain. There is no blocked-append
;            drain request, since this queue is linear and traps when full.
;   LANES    two lanes (04 §7): copies drain first; double entries, twins
;            and flips go to the double lane, which gets what is left of B;
;            each lane's group header is appended only when the lane gets an
;            entry in the tick; the read-only `pending` (PendingRead).
;            Implies TICK_LOCK.
;
; Queue records are word-aligned so the drain can pop them with SP, and each
; begins with the address of the routine that handles it, so `ret` dispatches
; (threaded code). Layouts, low byte first:
;   copy   dw EntryCheck ; db charge, padlen ; dw dest   ; dw copier ; data
;   double dw DblCheck   ; db charge, padlen ; dw offset ; dw copier ; data
;   twin   dw TwinCheck  ; same as double
;   group  dw GroupRec   ; db charge, flags
;   flip   dw FlipRec    ; db charge, 0
; charge = length + E for entries, E for a group header or a flip; padlen is
; the data length rounded up to even. A double/twin offset is 0..$3FF within
; a map; the drain resolves it against hHiddenHi (hMapSelect's complement).

IF !DEF(QSIZE)
DEF QSIZE EQU 1024
ENDC
IF !DEF(DRAIN_B)
DEF DRAIN_B EQU 150
ENDC
IF !DEF(DRAIN_E)
DEF DRAIN_E EQU 5
ENDC
IF !DEF(GROUP_CHARGE)
DEF GROUP_CHARGE EQU DRAIN_E
ENDC
IF !DEF(FLIP_CHARGE)
DEF FLIP_CHARGE EQU DRAIN_E
ENDC
IF DEF(LANES) && !DEF(TICK_LOCK)
DEF TICK_LOCK EQU 1
ENDC

DEF GROUP_ALLOW_TEAR EQU 1
DEF GROUP_HAS_VISIBLE EQU 2    ; set at append time by QAppendCopy

; Stop classes DrainCore returns in A.
DEF STOP_NONE EQU 0
DEF STOP_VIS  EQU 1
DEF STOP_DBL  EQU 2
DEF STOP_GRP  EQU 3
DEF STOP_FLIP EQU 4

SECTION "hw vblank vector", ROM0[$40]
	jp VBlankHandler

IF DEF(CUT_TIMER)
; S3(e): while a cut has the LCD off there is no VBlank, so the timer paces
; the audio tick (05 ▸ Cuts and the LCD): 4,096 Hz, TMA = 188, a tick every
; 68 counts = 69,632 T (a frame is 70,224 T). Each driver tick first writes a
; marker to NR52, whose bits 0-3 are read-only, so --audio-log shows which
; source ticked the driver.
DEF AMARK_VBLANK  EQU $80   ; a normal VBlank tick
DEF AMARK_TIMER   EQU $81   ; a timer tick
DEF AMARK_HANDOFF EQU $82   ; the first VBlank after LCD-on, ticking
DEF AMARK_OFF     EQU $83   ; the VBlank that turned the LCD off
DEF AMARK_SKIP    EQU $84   ; the first VBlank after LCD-on, skipping
DEF TIMER_TMA     EQU 188
DEF HANDOFF_HALF  EQU 34    ; half a timer period, in counts

SECTION "hw timer vector", ROM0[$50]
	jp TimerHandler
ENDC

IF DEF(STAT_SCHED)
INCLUDE "hwstat.inc"
ENDC

SECTION "hw state", WRAM0
wQHead:: dw            ; drain position, advanced only by the drain
wQTail:: dw            ; append position, owned by main code
wPendingCount:: db     ; records appended this tick, not yet published
wCommitCount:: db      ; records the published frame adds to the drain
wShadows::
wShLCDC:: db
wShSCX:: db
wShSCY:: db
wShBGP:: db
wShOBP0:: db
wShOBP1:: db
wShWX:: db
wShWY:: db
wShLYC:: db
wCutPending:: db
wLcdOff:: db
wTickReady:: db
wTear:: dw
wTearUnallowed:: dw
wGroupFlags:: db
wAppendGroup:: dw      ; the flags byte of the group main code is appending
wGroupFirst:: dw       ; first record after the last drained group header
wStopPos:: dw
wSavedSP:: dw
wTickPub:: dw          ; instrumentation: the tick number of the published frame
wShownTick:: dw        ; instrumentation: the tick whose frame step 2 applied last
wVBlanks:: dw          ; instrumentation: VBlank handler entries
wOverflow:: db         ; set if an append ran past the queue
IF DEF(MUSIC)
wCurBank:: db          ; the ROMX bank main code selected (06 ▸ Bank-switch protocol)
wAudioTicks:: dw       ; instrumentation: driver ticks
ENDC
IF DEF(CUT_TIMER)
wTimerOn:: db          ; the timer paces audio: set at LCD-off, cleared at the handoff
wCutTimerTicks:: db    ; timer ticks in this cut
wCutCounts:: dw        ; C: whole timer counts from LCD-off to LCD-on
wCutLcdOff:: db        ; LcdOffLog for this cut (the finding states the rule)
wHandoff:: db          ; 0 skipped, 1 ticked (>= half a period), 2 ticked (overflow pending)
wCutN:: db             ; records in wCutLog
wCutLog:: ds 16 * 8    ; per cut: armed tick (dw), C (dw), LcdOffLog, timer ticks, handoff, 0
ENDC

SECTION "hw queue", WRAM0, ALIGN[8]
wQueue:: ds QSIZE
wQueueEnd::
	ds 256                 ; slack: an overflowing append lands here, then traps

IF DEF(LANES)
IF !DEF(QSIZE_D)
DEF QSIZE_D EQU 2048
ENDC
; The double lane. Its head, tail, counts and end swap with the visible
; lane's canonical slots (wQHead, hDrainCount, ...) around each use, so the
; drain core and the append code serve both lanes unchanged.
SECTION "hw lane state", WRAM0
wQHeadD:: dw
wQTailD:: dw
wPendingCountD:: db
wCommitCountD:: db
wQEndHi:: db           ; the canonical lane's end page (StoreTail's trap)
wQEndHiD:: db
wLaneHdr:: db          ; bit 0: the visible lane needs this tick's header, bit 1: the double lane
wTickFlags:: db        ; this tick's group flags (QAppendGroup)
wFlipsQueued:: db      ; flips appended, main code only
wPendLast:: db         ; instrumentation: `pending` at the last Publish
wQHeadV:: dw           ; the visible lane's head while the double lane drains
wStopPosV:: dw         ; the visible lane's stop position, likewise
SECTION "hw queue d", WRAMX, ALIGN[8]
wQueueD:: ds QSIZE_D
wQueueDEnd::
	ds 256
SECTION "hw lane hram", HRAM
hDrainCountD:: db      ; the double lane's drain limit
hFlipsShown:: db       ; flips the drain executed; `pending` = queued != shown
hLane:: db             ; 0 while the walk is in the visible lane, 1 in the double
hCountV:: db           ; the visible lane's records left, saved at the switch
hStopV:: db            ; the visible lane's stop class, likewise
ENDC

SECTION "hw shadow oam", WRAM0, ALIGN[8]
wShadowOAM:: ds OAM_SIZE

SECTION "hw hram", HRAM
hFrameReady:: db       ; the one byte that publishes a frame
hDrainCount:: db       ; published records not yet drained (the drain limit)
hMapSelect:: db        ; LCDC bit 3 ($00 or $08): owned by the drain's flip
hHiddenHi:: db         ; $9C when $9800 shows, $98 when $9C00 shows
hApplied:: db          ; instrumentation: step 2 ran this VBlank
hOAMDMA:: ds 8          ; DMARoutine's 8 bytes

SECTION "hw code", ROM0

; ---------------------------------------------------------------------------
; The VBlank handler, fixed order (06 ▸ Interrupts).

VBlankHandler:
	push af
	; (1) a pending cut: LCD off at once, skip DMA and the drain.
	ld a, [wCutPending]
	and a
IF DEF(STAT_SCHED) || DEF(CUT_TIMER)
	jp nz, .cut             ; out of jr range with the STAT or timer additions
ELSE
	jr nz, .cut
ENDC
	push bc
	push de
	push hl
	; (2) a published frame: take the drain limit, DMA, register restore.
	ldh a, [hFrameReady]
	and a
IF DEF(STAT_SCHED)
	jp z, StatLagRestore
ELIF DEF(TICK_LOCK)
	jp z, .notApplied       ; nothing published: no drain (04 §7)
ELSE
	jr z, .drain
ENDC
	ld a, [wCommitCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
IF DEF(LANES)
	ld a, [wCommitCountD]
	ld b, a
	ldh a, [hDrainCountD]
	add b
	ldh [hDrainCountD], a
ENDC
	ld a, HIGH(wShadowOAM)
	call hOAMDMA
	ld hl, wShLCDC
	ld a, [hl+]
	and ~LCDC_BG_9C00 & $FF
	ld b, a
IF !DEF(MUT_LCDC_FROM_SHADOW)
	ldh a, [hMapSelect]    ; bit 3 from the drain, never the shadow (K3)
	or b
ELSE
	ld a, [wShLCDC]
ENDC
	ldh [rLCDC], a
IF DEF(STAT_SCHED)
	ld a, b
	ldh [hApLCDC], a        ; LCDC as applied, bit 3 clear
ENDC
	ld a, [hl+]
	ldh [rSCX], a
IF DEF(STAT_SCHED)
	ldh [hNext], a          ; outside a band hNext is the SCX in effect
	ldh [hApSCX], a
ENDC
	ld a, [hl+]
	ldh [rSCY], a
	ld a, [hl+]
	ldh [rBGP], a
	ld a, [hl+]
	ldh [rOBP0], a
	ld a, [hl+]
	ldh [rOBP1], a
	ld a, [hl+]
	ldh [rWX], a
IF DEF(STAT_SCHED)
	ldh [hApWX], a
ENDC
	ld a, [hl+]
	ldh [rWY], a
	ld a, [hl+]
	ldh [rLYC], a
IF DEF(STAT_SCHED)
	ldh [hApLYC], a
ENDC
	xor a
IF DEF(STAT_SCHED)
	ldh [hSchedPtr], a      ; the STAT schedule at its first entry (06 step 2)
	ldh [hBandIdx], a
ENDC
	ldh [hFrameReady], a
	inc a
	ldh [hApplied], a
.drain
	; (3) the budgeted drain, then tear accounting on a stop.
	ld b, DRAIN_B
	call DrainCore          ; under LANES: the visible lane, then the double lane
IF DEF(LANES)
	call LanesFix
	ld a, b                 ; the visible lane's stop decides the tear
ENDC
	and a
	jr z, .noTear
	cp STOP_GRP
	jr z, .noTear
	call TearScan
.noTear
	; bookkeeping (instrumentation, not part of the design's handler)
	ldh a, [hApplied]
	and a
	jr z, .notApplied
	xor a
	ldh [hApplied], a
	ld a, [wTickPub]
	ld [wShownTick], a
	ld a, [wTickPub + 1]
	ld [wShownTick + 1], a
.notApplied
	ld hl, wVBlanks
	inc [hl]
	jr nz, .vbDone
	inc hl
	inc [hl]
.vbDone
	; (4) the tick may run.
	ld a, 1
	ld [wTickReady], a
	pop hl
	pop de
	pop bc
IF DEF(CUT_TIMER)
	ld a, [wTimerOn]
	and a
	jr nz, .handoff
	ld a, AMARK_VBLANK
ENDC
.audio
	ei                      ; (5)
	call AudioTick          ; (6)
	pop af
	reti                    ; (7)
.cut
	ldh a, [rLCDC]
	res B_LCDC_ENABLE, a
	ldh [rLCDC], a
	xor a
	ld [wCutPending], a
	inc a
	ld [wLcdOff], a
IF DEF(CUT_TIMER)
IF !DEF(MUT_NO_TIMER)
	call TimerStart
ENDC
	ld a, AMARK_OFF
ENDC
	jr .audio
IF DEF(CUT_TIMER)
; The first VBlank after LCD-on hands audio back from the timer. It ticks the
; driver only if half a timer period has passed since the last timer tick (or
; an overflow is pending), so the song stays within half a tick of real time.
.handoff
	xor a
	ldh [rTAC], a
	ld [wTimerOn], a
	ldh a, [rIE]
	and ~IE_TIMER & $FF
	ldh [rIE], a
	ldh a, [rIF]
	bit B_IE_TIMER, a
	jr nz, .hoPending
	ldh a, [rTIMA]
	sub TIMER_TMA
IF !DEF(MUT_NO_HANDOFF)
	cp HANDOFF_HALF
	jr c, .hoSkip
ENDC
	ld a, 1
	jr .hoTick
.hoPending
	res B_IE_TIMER, a
	ldh [rIF], a
	ld a, 2
.hoTick
	ld [wHandoff], a
	call CutRecord
	ld a, AMARK_HANDOFF
	jr .audio
.hoSkip
	xor a
	ld [wHandoff], a
	call CutRecord
	ld a, AMARK_SKIP
VBlankSkipMark::
	ldh [rNR52], a
	pop af
	reti
ENDC

IF DEF(CUT_TIMER)
; Called from the cut path of the VBlank handler, IME off; clobbers A only.
; DIV is written first so the prescaler starts from 0 and C is exact to a count.
TimerStart:
	xor a
	ldh [rTAC], a
	ldh [rDIV], a
	ld [wCutTimerTicks], a
	ld a, TIMER_TMA
	ldh [rTMA], a
	ldh [rTIMA], a
	ld a, TAC_START | TAC_4KHZ
	ldh [rTAC], a
	ldh a, [rIF]
	and ~IE_TIMER & $FF
	ldh [rIF], a
	ldh a, [rIE]
	or IE_TIMER
	ldh [rIE], a
	ld a, 1
	ld [wTimerOn], a
	ret

TimerHandler:
	push af
	ld a, [wCutTimerTicks]
	inc a
	ld [wCutTimerTicks], a
	ld a, AMARK_TIMER
	ei
	call AudioTick
	pop af
	reti

; Main code, just before the LCD-on write: C and LcdOffLog (rule in the
; finding: 1 + #{n >= 1 : C > 68.578 n}).
LcdOffMeasure:
	di
	ldh a, [rTIMA]
	sub TIMER_TMA
	ld l, a
	ld h, 0
	ldh a, [rIF]
	and IE_TIMER
	ld a, [wCutTimerTicks]
	jr z, .notPending
	inc a                   ; an overflow not yet serviced
.notPending
	ei
	ld de, 68
	and a
	jr z, .summed
.mul
	add hl, de
	dec a
	jr nz, .mul
.summed
	ld a, l
	ld [wCutCounts], a
	ld a, h
	ld [wCutCounts + 1], a
	ld b, 1
	ld de, LcdOffTh
.th
	ld a, [de]
	inc de
	ld c, a                 ; threshold low
	ld a, [de]
	inc de                  ; threshold high
	cp h
	jr c, .over             ; threshold high < C high
	jr nz, .stop
	ld a, c
	cp l
	jr nc, .stop            ; threshold >= C
.over
	inc b
	ld a, b
	cp 9
	jr nz, .th
.stop
	ld a, b
	ld [wCutLcdOff], a
	ret

; floor(68.578 n), n = 1..8: one frame (70,224 T) in timer counts (1,024 T).
LcdOffTh:
	dw 68, 137, 205, 274, 342, 411, 480, 548

; At the handoff, IME off: one wCutLog record. Keeps every register but A.
CutRecord:
	push hl
	push de
	ld a, [wCutN]
	cp 16
	jr nc, .full
	inc a
	ld [wCutN], a
	dec a
	add a
	add a
	add a
	ld e, a
	ld d, 0
	ld hl, wCutLog
	add hl, de
	ld a, [wTickPub]
	ld [hl+], a
	ld a, [wTickPub + 1]
	ld [hl+], a
	ld a, [wCutCounts]
	ld [hl+], a
	ld a, [wCutCounts + 1]
	ld [hl+], a
	ld a, [wCutLcdOff]
	ld [hl+], a
	ld a, [wCutTimerTicks]
	ld [hl+], a
	ld a, [wHandoff]
	ld [hl+], a
	xor a
	ld [hl], a
.full
	pop de
	pop hl
	ret
ENDC

IF DEF(MUSIC)
; (6) the audio tick, with interrupts enabled. The song is banked, so by 06's
; bank-switch protocol the handler switches to the song's bank and restores
; the bank from wCurBank, which main code writes before the MBC register.
AudioTick:
IF DEF(CUT_TIMER)
AudioMark::
	ldh [rNR52], a          ; A = the AMARK_* source marker
ENDC
	push bc
	push de
	push hl
AudioTickCall::
	ld a, BANK(song_theme)
	ld [$2000], a
	call hUGE_dosound
	ld a, [wCurBank]
	ld [$2000], a
	ld hl, wAudioTicks
	call Inc16
	pop hl
	pop de
	pop bc
AudioTickDone::
	ret
ELSE
; hUGE_dosound stands here; S3(a)(b) run without music (S3(d) adds it).
AudioTick:
	ret
ENDC

; ---------------------------------------------------------------------------
; The drain. In: B = budget for this call. Uses hDrainCount and wQHead.
; Out: A = stop class (STOP_NONE when every published record drained),
; hDrainCount = records left, wQHead advanced, wStopPos = the pending record.
; Runs with IME off: SP walks the queue.

DrainCore::
	ldh a, [hDrainCount]
	inc a
	ld d, a                 ; D = records left + 1
	ld e, b                 ; E = budget left
	ld [wSavedSP], sp
	ld hl, wQHead
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld sp, hl
DrainStart::
	ldh [rSB], a            ; raster marker: the drain starts
DrainNext::
	dec d
	jr z, DrainDone
	ret                     ; dispatch through the record's first word

DrainDone::
	ldh [rSB], a            ; raster marker: every published record drained
	ld [wQHead], sp
	ld c, STOP_NONE
IF DEF(LANES)
	jr LaneEnd
ENDC
DrainExit:
	ld hl, wSavedSP
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld sp, hl
	ld a, d
	ldh [hDrainCount], a
	ld a, c
	ret

StopVis:
	ld c, STOP_VIS
	jr DrainStop
StopDbl:
	ld c, STOP_DBL
	jr DrainStop
StopGrp:
	ld c, STOP_GRP
	jr DrainStop
StopFlip:
	ld c, STOP_FLIP
DrainStop:
	add sp, -4              ; un-pop the record's target and charge words
DrainStopMark::
	ldh [rSB], a            ; raster marker: stopped on the budget
	ld [wQHead], sp
	ld [wStopPos], sp
IF DEF(LANES)
; The end of a lane's walk, C = its stop class. After the visible lane the
; walk goes straight on into the double lane with the budget left in E;
; LanesFix sorts the two lanes' state out after the last VRAM write.
LaneEnd:
	ldh a, [hLane]
	and a
	jr nz, DrainExit        ; the double lane ended
	inc a
	ldh [hLane], a
	ld [wQHeadV], sp
	ld a, d
	ldh [hCountV], a
	ld a, c
	ldh [hStopV], a
	and a
	jr z, .noStop
	ld hl, wStopPos         ; the double lane's stop would overwrite it
	ld a, [hl+]
	ld [wStopPosV], a
	ld a, [hl]
	ld [wStopPosV + 1], a
.noStop
	ld hl, wQHeadD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld sp, hl
	ldh a, [hDrainCountD]
	inc a
	ld d, a
	jp DrainStart
ELSE
	jr DrainExit
ENDC

; A visible entry: charge it, load its destination, jump into the copier.
EntryCheck::
	pop bc
	ld a, e
	sub c
	jr c, StopVis
	ld e, a
	pop hl
	ret

; A double entry: its map is the hidden one at drain time (n2).
DblCheck::
	pop bc
	ld a, e
	sub c
	jr c, StopDbl
	ld e, a
	pop hl
	ldh a, [hHiddenHi]
	or h
	ld h, a
	ret

; A catch-up twin. Queued behind its group's flip, so at drain time the map
; it must reach is again the hidden one: it resolves exactly as DblCheck.
TwinCheck::
	pop bc
	ld a, e
	sub c
	jr c, StopDbl
	ld e, a
	pop hl
	ldh a, [hHiddenHi]
	or h
	ld h, a
	ret

GroupRec::
	pop bc
	ld a, e
	sub c
	jr c, StopGrp
	ld e, a
	ld a, b
	ld [wGroupFlags], a
	ld [wGroupFirst], sp
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

; The flip: hMapSelect and LCDC bit 3 together (K3).
FlipRec::
	pop bc
	ld a, e
	sub c
	jr c, StopFlip
	ld e, a
	ldh a, [hMapSelect]
	xor LCDC_BG_9C00
	ldh [hMapSelect], a
	ldh a, [rLCDC]
	xor LCDC_BG_9C00
	ldh [rLCDC], a
	ldh a, [hHiddenHi]
	xor $04
	ldh [hHiddenHi], a
IF DEF(LANES)
	ldh a, [hFlipsShown]
	inc a
	ldh [hFlipsShown], a
ENDC
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

IF DEF(LANES)
; The double lane's group header: charged, but it leaves the tear state
; (wGroupFlags, wGroupFirst) to the visible lane's header.
GroupRecD::
	pop bc
	ld a, e
	sub c
	jp c, StopGrp
	ld e, a
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

; After a drain walk: the double lane's head and count (left in the
; canonical slots by DrainExit) to their own, the visible lane's back.
; In: A = the double lane's stop class. Out: A = it, B = the visible lane's.
LanesFix:
	ld c, a
	ldh a, [hDrainCount]
	ldh [hDrainCountD], a
	ldh a, [hCountV]
	ldh [hDrainCount], a
	ld hl, wQHead
	ld a, [hl+]
	ld [wQHeadD], a
	ld a, [hl]
	ld [wQHeadD + 1], a
	ld hl, wQHeadV
	ld a, [hl+]
	ld [wQHead], a
	ld a, [hl]
	ld [wQHead + 1], a
	ld hl, wStopPosV
	ld a, [hl+]
	ld [wStopPos], a
	ld a, [hl]
	ld [wStopPos + 1], a
	xor a
	ldh [hLane], a
	ldh a, [hStopV]
	ld b, a
	ld a, c
	ret

; Swaps the double lane's append state into wQTail, wPendingCount and
; wQEndHi and back. Clobbers A, B, DE, HL.
SwapTails:
	ld hl, wQTail
	ld de, wQTailD
	call Swap2
	ld hl, wPendingCount
	ld de, wPendingCountD
	call Swap1
	ld hl, wQEndHi
	ld de, wQEndHiD
	jr Swap1
; Swaps two bytes at HL and DE.
Swap2:
	call Swap1
	inc hl
	inc de
Swap1:
	ld a, [de]
	ld b, [hl]
	ld [hl], a
	ld a, b
	ld [de], a
	ret
ENDC

; The copiers: pop two bytes, store two, 4.5 M-cycles a byte. An entry
; jumps in 5 bytes of code per pair above the end. Destinations never cross
; a 256-byte page (QAppend* traps if they would), so `inc l` suffices.
CopyEvenTop::
REPT 64
	pop bc
	ld [hl], c
	inc l
	ld [hl], b
	inc l
ENDR
CopyEven0::
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

CopyOddTop::
REPT 63
	pop bc
	ld [hl], c
	inc l
	ld [hl], b
	inc l
ENDR
CopyOdd0::
	pop bc
	ld [hl], c
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

; ---------------------------------------------------------------------------
; Tear accounting (after the drain's last write). A tear is a frame shown
; with a closed group's visible entries partly applied: some visible entry of
; the stopped group drained and some still pending (04 §7, 05 ▸ Background).

TearScan:
	; Only a group with a visible entry can tear. Without this early exit the
	; scan walks the stopped group's records with IME off: up to 2,224 M in
	; S3(b) run 3 under a HUD, which held the line-7 split up to 8 lines late.
	ld a, [wGroupFlags]
	and GROUP_HAS_VISIBLE
	ret z
	ld b, 0
	ld hl, wGroupFirst
	ld a, [hl+]
	ld h, [hl]
	ld l, a
.applied
	ld a, [wStopPos]
	cp l
	jr nz, .rec1
	ld a, [wStopPos + 1]
	cp h
	jr z, .pending
.rec1
	call RecClass
	cp STOP_VIS
	jr nz, .applied
	ld b, 1
	jr .applied
.pending
	ld a, b
	and a
	ret z
	ldh a, [hDrainCount]
	ld c, a
.rec2
	ld a, c
	and a
	ret z
	dec c
	call RecClass
	cp STOP_GRP
	ret z
	cp STOP_VIS
	jr nz, .rec2
	ld hl, wTear
	call Inc16
	ld a, [wGroupFlags]
	and GROUP_ALLOW_TEAR
	ret nz
	ld hl, wTearUnallowed
	; fall through
Inc16:
	inc [hl]
	ret nz
	inc hl
	inc [hl]
	ret

MACRO TARGET_IS ; label, branch-if-not
	ld a, d
	cp HIGH(\1)
	jr nz, \2
	ld a, e
	cp LOW(\1)
	jr nz, \2
ENDM

; In: HL = a record. Out: A = its class, HL = the next record.
RecClass:
	ld a, [hl+]
	ld e, a
	ld a, [hl-]
	ld d, a
	TARGET_IS EntryCheck, .n1
	ld a, STOP_VIS
	jr .sized
.n1
	TARGET_IS GroupRec, .n2
	ld a, 4
	call AddHL
	ld a, STOP_GRP
	ret
.n2
	TARGET_IS FlipRec, .n3
	ld a, 4
	call AddHL
	ld a, STOP_FLIP
	ret
.n3                         ; DblCheck or TwinCheck
	ld a, STOP_DBL
.sized
	push af
	inc hl
	inc hl
	inc hl
	ld a, [hl]              ; padlen
	add 5                   ; 8 bytes of header, 3 already passed
	call AddHL
	pop af
	ret

AddHL:
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ret

; ---------------------------------------------------------------------------
; The LCD-off flush (K1): with the LCD off, main code stands in for steps 2
; and 3: it applies a published frame and drains the whole queue, unbudgeted.

FlushPublished::
	ldh a, [hFrameReady]
	and a
	jr z, .drain
	ld a, [wCommitCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
IF DEF(LANES)
	ld a, [wCommitCountD]
	ld b, a
	ldh a, [hDrainCountD]
	add b
	ldh [hDrainCountD], a
ENDC
	ld hl, wShadowOAM
	ld de, $FE00
	ld b, OAM_SIZE
.oam
	ld a, [hl+]
	ld [de], a
	inc e
	dec b
	jr nz, .oam
	call WriteShadowsLcdOff
	ld a, [wTickPub]
	ld [wShownTick], a
	ld a, [wTickPub + 1]
	ld [wShownTick + 1], a
	xor a
	ldh [hFrameReady], a
.drain
	di
.again
	ld b, 255
	call DrainCore
	and a
IF DEF(LANES)
	call LanesFix
	or b
ENDC
	jr nz, .again
	ei
	ret

; The register shadows, LCDC with bit 3 from hMapSelect and the LCD left off.
WriteShadowsLcdOff:
	ld hl, wShLCDC
	ld a, [hl+]
	and ~(LCDC_BG_9C00 | LCDC_ON) & $FF
	ld b, a
IF DEF(STAT_SCHED)
	or LCDC_ON              ; as LcdOn will apply it
	ldh [hApLCDC], a
ENDC
	ldh a, [hMapSelect]
	or b
	ldh [rLCDC], a
	ld a, [hl+]
	ldh [rSCX], a
IF DEF(STAT_SCHED)
	ldh [hNext], a
	ldh [hApSCX], a
ENDC
	ld a, [hl+]
	ldh [rSCY], a
	ld a, [hl+]
	ldh [rBGP], a
	ld a, [hl+]
	ldh [rOBP0], a
	ld a, [hl+]
	ldh [rOBP1], a
	ld a, [hl+]
	ldh [rWX], a
IF DEF(STAT_SCHED)
	ldh [hApWX], a
ENDC
	ld a, [hl+]
	ldh [rWY], a
	ld a, [hl+]
	ldh [rLYC], a
IF DEF(STAT_SCHED)
	ldh [hApLYC], a
	xor a
	ldh [hSchedPtr], a
	ldh [hBandIdx], a
ENDC
	ret

; Turns the LCD on with the shadow's LCDC and hMapSelect's bit 3.
LcdOn::
IF DEF(CUT_TIMER)
	ld a, [wTimerOn]
	and a
	call nz, LcdOffMeasure
ENDC
	ld a, [wShLCDC]
	and ~LCDC_BG_9C00 & $FF
	ld b, a
	ldh a, [hMapSelect]
	or b
	or LCDC_ON
	ldh [rLCDC], a
	xor a
	ld [wLcdOff], a
	ret

; ---------------------------------------------------------------------------
; Main-code side: tick begin, append, publish.

; Resets the queue to its start when nothing is published or pending, so the
; spike's queue is linear (no wrap record); an append past the end traps.
QTickBegin::
	di
	ldh a, [hDrainCount]
	ld b, a
	ldh a, [hFrameReady]
	or b
	jr nz, .keep
	ld a, LOW(wQueue)
	ld [wQHead], a
	ld [wQTail], a
	ld a, HIGH(wQueue)
	ld [wQHead + 1], a
	ld [wQTail + 1], a
.keep
IF DEF(LANES)
	ldh a, [hDrainCountD]
	ld b, a
	ldh a, [hFrameReady]
	or b
	jr nz, .keepD
	ld a, LOW(wQueueD)
	ld [wQHeadD], a
	ld [wQTailD], a
	ld a, HIGH(wQueueD)
	ld [wQHeadD + 1], a
	ld [wQTailD + 1], a
.keepD
	xor a
	ld [wLaneHdr], a
ENDC
	ei
	ret

IF DEF(LANES)
; Once, before the first tick: the lanes' starts and ends.
LanesInit::
	ld a, LOW(wQueueD)
	ld [wQHeadD], a
	ld [wQTailD], a
	ld a, HIGH(wQueueD)
	ld [wQHeadD + 1], a
	ld [wQTailD + 1], a
	ld a, HIGH(wQueueEnd)
	ld [wQEndHi], a
	ld a, HIGH(wQueueDEnd)
	ld [wQEndHiD], a
	xor a
	ldh [hFlipsShown], a    ; HRAM: the harness clears only WRAM
	ldh [hDrainCountD], a
	ldh [hLane], a
	ret

; A = `pending` (1 while a flip is queued and not yet shown, 04 §7), main code.
PendingRead::
	ldh a, [hFlipsShown]
	ld b, a
	ld a, [wFlipsQueued]
	sub b
	ret z
	ld a, 1
	ret
ENDC

; Ends the tick: the record count, the instrumentation tick, wTicks + 1, then
; the flag.
; Main code starts a tick only while hFrameReady is clear, so the shadows,
; shadow OAM and wCommitCount are never written under a pending publication.
Publish::
	ld a, [wPendingCount]
	ld [wCommitCount], a
	xor a
	ld [wPendingCount], a
IF DEF(LANES)
	ld a, [wPendingCountD]
	ld [wCommitCountD], a
	xor a
	ld [wPendingCountD], a
	call PendingRead
	ld [wPendLast], a
ENDC
	ld a, [wTicks]
	ld [wTickPub], a
	ld a, [wTicks + 1]
	ld [wTickPub + 1], a
	ld hl, wTicks           ; the tick is over: ticks advances
	call Inc16
	ld a, 1
	ldh [hFrameReady], a
	ret

; HL = wQTail's value.
LoadTail:
	ld hl, wQTail
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ret

; Stores HL as the tail, counts the record, traps on overflow.
StoreTail:
	ld a, l
	ld [wQTail], a
	ld a, h
	ld [wQTail + 1], a
IF DEF(LANES)
	ld a, [wQEndHi]
	ld b, a
	ld a, h
	cp b
ELSE
	ld a, h
	cp HIGH(wQueueEnd)
ENDC
	jr c, .ok
	jr nz, QTrap
	ld a, l
	and a
	jr nz, QTrap
.ok
	ld hl, wPendingCount
	inc [hl]
	ret
QTrap:
	ld a, 1
	ld [wOverflow], a
	ld b, b
.hang
	jr .hang

IF DEF(LANES)
; In: A = group flags. Under lanes the headers come later, one per lane, with
; that lane's first entry of the tick (04 §7: no header for an empty lane).
QAppendGroup::
	ld [wTickFlags], a
	ld a, 3
	ld [wLaneHdr], a
	ret
ELSE
; In: A = group flags.
QAppendGroup::
ENDC
AppendGroupV:
	ld c, a
	call LoadTail
	ld a, LOW(GroupRec)
	ld [hl+], a
	ld a, HIGH(GroupRec)
	ld [hl+], a
	ld a, GROUP_CHARGE
	ld [hl+], a
	ld a, l
	ld [wAppendGroup], a
	ld a, h
	ld [wAppendGroup + 1], a
	ld a, c
	ld [hl+], a
	jr StoreTail

IF DEF(LANES)
QAppendFlip::
	call SwapTails
	call HeaderD
	call AppendFlipRec
	ld hl, wFlipsQueued
	inc [hl]
	jp SwapTails

; The double lane's header, if this tick has not appended it yet. The double
; lane's state must be swapped in.
HeaderD:
	ld a, [wLaneHdr]
	bit 1, a
	ret z
	res 1, a
	ld [wLaneHdr], a
	call LoadTail
	ld a, LOW(GroupRecD)
	ld [hl+], a
	ld a, HIGH(GroupRecD)
	ld [hl+], a
	ld a, GROUP_CHARGE
	ld [hl+], a
	ld a, [wTickFlags]
	ld [hl+], a
	jr StoreTail
ELSE
QAppendFlip::
ENDC
AppendFlipRec:
	call LoadTail
	ld a, LOW(FlipRec)
	ld [hl+], a
	ld a, HIGH(FlipRec)
	ld [hl+], a
	ld a, FLIP_CHARGE
	ld [hl+], a
	xor a
	ld [hl+], a
IF DEF(LANES)
	jp StoreTail            ; out of jr range with the lanes code
ELSE
	jr StoreTail
ENDC

; In: DE = VRAM destination, HL = source, C = length (1..128).
QAppendCopy::
IF DEF(LANES)
	ld a, [wLaneHdr]
	bit 0, a
	jr z, .hdrDone
	res 0, a
	ld [wLaneHdr], a
	push hl
	push de
	push bc
	ld a, [wTickFlags]
	call AppendGroupV
	pop bc
	pop de
	pop hl
.hdrDone
ENDC
	push hl
	ld hl, wAppendGroup
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	set 1, [hl]             ; GROUP_HAS_VISIBLE
	pop hl
	ld b, LOW(EntryCheck)
	ld a, HIGH(EntryCheck)
	jr QAppendEntry
IF DEF(LANES)
; In: DE = map offset 0..$3FF, HL = source, C = length.
QAppendDouble::
	ld b, LOW(DblCheck)
	ld a, HIGH(DblCheck)
	jr AppendD
QAppendTwin::
	ld b, LOW(TwinCheck)
	ld a, HIGH(TwinCheck)
AppendD:
	push af
	push bc
	push de
	push hl
	call SwapTails
	call HeaderD
	pop hl
	pop de
	pop bc
	pop af
	call QAppendEntry
	jp SwapTails
ELSE
; In: DE = map offset 0..$3FF, HL = source, C = length.
QAppendDouble::
	ld b, LOW(DblCheck)
	ld a, HIGH(DblCheck)
	jr QAppendEntry
QAppendTwin::
	ld b, LOW(TwinCheck)
	ld a, HIGH(TwinCheck)
	; fall through
ENDC
QAppendEntry:
	push hl                 ; source
	push af                 ; target high
	; the destination must not cross a page: e + c - 1 <= $FF
	ld a, c
	dec a
	add e
IF DEF(LANES)
	jp c, QTrap
ELSE
	jr c, QTrap
ENDC
	push de
	call LoadTail
	pop de
	ld a, b
	ld [hl+], a
	pop af
	ld [hl+], a
	ld a, c
	add DRAIN_E
	ld [hl+], a             ; charge
	ld a, c
	inc a
	and $FE
	ld b, a
	ld [hl+], a             ; padlen
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; destination
	; copier entry: (CopyEven0 or CopyOdd0) - 5 * (c / 2)
	push hl
	ld a, c
	srl a
	ld l, a
	ld h, 0
	ld d, h
	ld e, l
	add hl, hl
	add hl, hl
	add hl, de
	ld de, CopyEven0
	bit 0, c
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
	pop de                  ; source
.copy
	ld a, [de]
	inc de
	ld [hl+], a
	dec b
	jr nz, .copy
	jp StoreTail

; ---------------------------------------------------------------------------

DMARoutine:
	ldh [rDMA], a
	ld a, 40
.wait
	dec a
	jr nz, .wait
	ret
.end
	ASSERT DMARoutine.end - DMARoutine == 8

CopyDMARoutine::
	ld hl, DMARoutine
	ld b, DMARoutine.end - DMARoutine
	ld c, LOW(hOAMDMA)
.copy
	ld a, [hl+]
	ldh [c], a
	inc c
	dec b
	jr nz, .copy
	ret
