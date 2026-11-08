; LoadHigh hardware layer, spike S3(a)(b): the VBlank handler, the write
; queue's drain, the LCD-off flush, and the append API main code uses.
; Built to design part 6 ▸ Interrupts (steps 1–7) and part 5 ▸ Sprites,
; Background, Cuts (main checkout, second-check fixes K1, K3, n2, n3).
;
; A test defines, before including this file (all optional):
;   QSIZE    queue bytes (multiple of 256), default 1024
;   DRAIN_B  the per-frame budget B, in charged bytes, default 150
;   DRAIN_E  the per-entry charge E, in byte-equivalents, default 5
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

DEF GROUP_ALLOW_TEAR EQU 1

; Stop classes DrainCore returns in A.
DEF STOP_NONE EQU 0
DEF STOP_VIS  EQU 1
DEF STOP_DBL  EQU 2
DEF STOP_GRP  EQU 3
DEF STOP_FLIP EQU 4

SECTION "hw vblank vector", ROM0[$40]
	jp VBlankHandler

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
wGroupFirst:: dw       ; first record after the last drained group header
wStopPos:: dw
wSavedSP:: dw
wTickPub:: dw          ; instrumentation: the tick number of the published frame
wShownTick:: dw        ; instrumentation: the tick whose frame step 2 applied last
wVBlanks:: dw          ; instrumentation: VBlank handler entries
wOverflow:: db         ; set if an append ran past the queue

SECTION "hw queue", WRAM0, ALIGN[8]
wQueue:: ds QSIZE
wQueueEnd::
	ds 256                 ; slack: an overflowing append lands here, then traps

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
	jr nz, .cut
	push bc
	push de
	push hl
	; (2) a published frame: take the drain limit, DMA, register restore.
	ldh a, [hFrameReady]
	and a
	jr z, .drain
	ld a, [wCommitCount]
	ld b, a
	ldh a, [hDrainCount]
	add b
	ldh [hDrainCount], a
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
	ld a, [hl+]
	ldh [rSCX], a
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
	ld a, [hl+]
	ldh [rWY], a
	ld a, [hl+]
	ldh [rLYC], a
	; (the STAT schedule pointer reset goes here; S3(c)(d) add it)
	xor a
	ldh [hFrameReady], a
	inc a
	ldh [hApplied], a
.drain
	; (3) the budgeted drain, then tear accounting on a stop.
	ld b, DRAIN_B
	call DrainCore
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
	jr .audio

; hUGE_dosound stands here; S3(a)(b) run without music (S3(d) adds it).
AudioTick:
	ret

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
	jr DrainExit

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
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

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
	jr nz, .again
	ei
	ret

; The register shadows, LCDC with bit 3 from hMapSelect and the LCD left off.
WriteShadowsLcdOff:
	ld hl, wShLCDC
	ld a, [hl+]
	and ~(LCDC_BG_9C00 | LCDC_ON) & $FF
	ld b, a
	ldh a, [hMapSelect]
	or b
	ldh [rLCDC], a
	ld a, [hl+]
	ldh [rSCX], a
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
	ld a, [hl+]
	ldh [rWY], a
	ld a, [hl+]
	ldh [rLYC], a
	ret

; Turns the LCD on with the shadow's LCDC and hMapSelect's bit 3.
LcdOn::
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
	ei
	ret

; Ends the tick: the record count, the instrumentation tick, wTicks + 1, then
; the flag.
; Main code starts a tick only while hFrameReady is clear, so the shadows,
; shadow OAM and wCommitCount are never written under a pending publication.
Publish::
	ld a, [wPendingCount]
	ld [wCommitCount], a
	xor a
	ld [wPendingCount], a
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
	ld a, h
	cp HIGH(wQueueEnd)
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

; In: A = group flags.
QAppendGroup::
	ld c, a
	call LoadTail
	ld a, LOW(GroupRec)
	ld [hl+], a
	ld a, HIGH(GroupRec)
	ld [hl+], a
	ld a, DRAIN_E
	ld [hl+], a
	ld a, c
	ld [hl+], a
	jr StoreTail

QAppendFlip::
	call LoadTail
	ld a, LOW(FlipRec)
	ld [hl+], a
	ld a, HIGH(FlipRec)
	ld [hl+], a
	ld a, DRAIN_E
	ld [hl+], a
	xor a
	ld [hl+], a
	jr StoreTail

; In: DE = VRAM destination, HL = source, C = length (1..128).
QAppendCopy::
	ld b, LOW(EntryCheck)
	ld a, HIGH(EntryCheck)
	jr QAppendEntry
; In: DE = map offset 0..$3FF, HL = source, C = length.
QAppendDouble::
	ld b, LOW(DblCheck)
	ld a, HIGH(DblCheck)
	jr QAppendEntry
QAppendTwin::
	ld b, LOW(TwinCheck)
	ld a, HIGH(TwinCheck)
	; fall through
QAppendEntry:
	push hl                 ; source
	push af                 ; target high
	; the destination must not cross a page: e + c - 1 <= $FF
	ld a, c
	dec a
	add e
	jr c, QTrap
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
