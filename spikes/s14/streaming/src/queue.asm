; The write queue (design part 04 section 7): during a tick the main loop
; appends entries (VRAM address, length, bytes), each charged length + E
; against the budget B; the tick then publishes, and the VBlank handler drains
; what was published. The main loop appends only what fits B, so a drain never
; stops on the budget (wDrainStops counts it if one did).
;
; A record is threaded code, as in spike S3's drain: the drain points SP at the
; queue and `ret` dispatches through each record's first word.
;   dw EntryCheck ; db charge, 0 ; dw VRAM address ; dw copier ; data, padded to a word
; The copier is an entry point into an unrolled pop-and-store run, 4.5 M-cycles
; a byte. A destination never crosses a 256-byte page (a tile's 16 bytes and a
; map row's 20 do not), so `inc l` suffices.

include "hardware.inc"

DEF DRAIN_E EQU 5               ; the design's E, in byte-equivalents
IF !DEF(DRAIN_B)
DEF DRAIN_B EQU 170             ; the design's B
ENDC
DEF QUEUE_SIZE EQU 512
DEF MAX_ENTRY EQU 32

SECTION "Queue budget", ROM0
; B, read by the main loop and by the drain. A byte in ROM so that a run can
; patch it (gbcli run --patch DrainBudget=N) to find what the drain can do.
DrainBudget:: db DRAIN_B

SECTION "Queue", ROM0

; Starts a tick's queue: empty, the whole budget left.
QBegin::
	ld a, LOW(wQueue)
	ld [wQTail], a
	ld a, HIGH(wQueue)
	ld [wQTail + 1], a
	xor a
	ld [wQCount], a
	ld a, [DrainBudget]
	ld [wQLeft], a
	ret

; DE = VRAM address, HL = source, C = length (1 to MAX_ENTRY). Appends the
; entry; if its charge does not fit what is left of B, sets carry and appends
; nothing.
QAppend::
	ld a, c
	add DRAIN_E
	ld b, a
	ld a, [wQLeft]
	sub b
	ret c
	ld [wQLeft], a
	push hl
	ld hl, wQTail
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld a, LOW(EntryCheck)
	ld [hli], a
	ld a, HIGH(EntryCheck)
	ld [hli], a
	ld a, b
	ld [hli], a
	ld [hli], a
	ld a, e
	ld [hli], a
	ld a, d
	ld [hli], a
	push hl
	ld a, c                     ; copier = (odd ? CopyOdd0 : CopyEven0) - 5 * (C / 2)
	srl a
	ld b, a
	ld hl, CopyEven0
	jr nc, .even
	ld hl, CopyOdd0
.even
	ld a, b
	add a
	add a
	add b
	ld e, a
	ld a, l
	sub e
	ld e, a
	ld a, h
	sbc 0
	ld d, a
	pop hl
	ld a, e
	ld [hli], a
	ld a, d
	ld [hli], a
	pop de
	ld b, c
.copy
	ld a, [de]
	inc de
	ld [hli], a
	dec b
	jr nz, .copy
	bit 0, c
	jr z, .whole
	inc hl
.whole
	ld a, l
	ld [wQTail], a
	ld a, h
	ld [wQTail + 1], a
	ld hl, wQCount
	inc [hl]
	and a
	ret

; DE = VRAM address, A = byte: appends a one-byte entry (a map cell), or sets
; carry if it does not fit. Keeps BC, DE, HL.
QAppendByte::
	push hl
	push bc
	ld c, a
	ld a, [wQLeft]
	sub 1 + DRAIN_E
	jr c, .out
	ld [wQLeft], a
	ld hl, wQTail
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld a, LOW(EntryCheck)
	ld [hli], a
	ld a, HIGH(EntryCheck)
	ld [hli], a
	ld a, 1 + DRAIN_E
	ld [hli], a
	ld [hli], a
	ld a, e
	ld [hli], a
	ld a, d
	ld [hli], a
	ld a, LOW(CopyOdd0)
	ld [hli], a
	ld a, HIGH(CopyOdd0)
	ld [hli], a
	ld a, c
	ld [hli], a
	inc hl
	ld a, l
	ld [wQTail], a
	ld a, h
	ld [wQTail + 1], a
	ld hl, wQCount
	inc [hl]
	and a
.out
	pop bc
	pop hl
	ret

; The drain: VBlank only, interrupts off. Copies every published entry while
; the budget lasts. Uses every register.
QDrain::
	ld a, [wQCount]
	and a
	ret z
	inc a
	ld d, a                     ; D = entries left + 1
	ld a, [DrainBudget]
	ld e, a                     ; E = budget left
	ld [wSavedSP], sp
	ld sp, wQueue
DrainNext:
	dec d
	ret nz                      ; dispatch through the next record's first word
	jr DrainDone

EntryCheck:
	pop bc                      ; C = charge
	ld a, e
	sub c
	jr c, DrainStop
	ld e, a
	pop hl                      ; HL = VRAM address
	ret                         ; into the copier

DrainStop:
	ld hl, wDrainStops
	inc [hl]
DrainDone:
	ld hl, wSavedSP
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld sp, hl
	ret

CopyEvenTop:
REPT MAX_ENTRY / 2
	pop bc
	ld [hl], c
	inc l
	ld [hl], b
	inc l
ENDR
CopyEven0:
	dec d
	ret nz
	jr DrainDone

CopyOddTop:
REPT MAX_ENTRY / 2 - 1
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
	ret nz
	jp DrainDone


SECTION "Queue state", WRAM0

wQueue:: ds QUEUE_SIZE
wQTail:: dw
wQCount:: db                    ; entries appended this tick
wQLeft:: db                     ; budget left this tick
wSavedSP: dw
wDrainStops:: db                ; drains the budget stopped (should stay 0)
