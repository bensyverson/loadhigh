; LoadHigh hardware layer, spike S3(c)(d): the table-driven STAT handler.
; Built to design part 6 ▸ Interrupts (STAT handler; Window and sprites at a
; split) and part 5 ▸ HUD and window. Included by hwlayer.inc when the test
; defines STAT_SCHED; the VBlank handler's step 2 then also resets the
; schedule (06 step 2: "reset the STAT schedule pointer to its first entry").
;
; The schedule is a per-scene list of 4-byte records in wSched, sorted by line:
;   db LY, arg ; dw routine
; ended by LY = $FF (never matched). The shadow LYC (wShLYC) is the first
; record's LY. An LYC entry's routine runs with HL, BC and AF saved and C =
; arg, and ends with `jp StatNext`, which advances to the next record and
; writes its LY to LYC.
;
; Two paths share one vector (06):
;   band  (HBlank interrupt): the vector itself writes hNext to SCX, then
;         StatHandler loads the next line's value. hBandIdx counts the band's
;         lines down; 0 means no band is running.
;   split (LYC interrupt): the vector's SCX write stores hNext, which outside
;         a band equals the SCX in effect, so it changes nothing; then the
;         entry's routine runs (SplitHud is the HUD split).
; Choices 06 does not make, each recorded in the S3(c)(d) finding: the shared
; vector keeps hNext equal to SCX outside a band; a band's table is one
; 256-byte page indexed from its line count down to 1, so `dec l` is the end
; test, with T[1] the value kept after the band; a band starts from an LYC
; entry at its first line - 1 that writes the first value itself and switches
; STAT to the HBlank source, clearing the spurious request a DMG STAT write
; raises.

DEF SCHED_END EQU $FF

SECTION "hw stat vector", ROM0[INT_HANDLER_STAT]
StatVec::
	push af                 ; 4
	ldh a, [hNext]          ; 3
StatScxWrite::
	ldh [rSCX], a           ; 3: lands about 15 M-cycles after the request
	jp StatHandler          ; 4

SECTION "hw stat wram", WRAM0, ALIGN[8]
wSched:: ds 64          ; the schedule: 16 records at most
SECTION "hw band wram", WRAM0, ALIGN[8]
wBand:: ds 256          ; T[i] = band line (count + 1 - i)'s value, i = 1..count + 1

SECTION "hw stat state", WRAM0
wLagFrames:: db         ; instrumentation: frames StatLagRestore ran

SECTION "hw stat hram", HRAM
hNext:: db              ; SCX for the next line (the band path's one load)
hBandIdx:: db           ; lines of the running band left; 0 = none
hSchedPtr:: db          ; low byte of the current wSched record
hApLCDC:: db            ; the registers step 2 last applied (LCDC with bit 3
hApSCX:: db             ; clear), re-applied on a frame with nothing
hApWX:: db              ; published, since the split and a band change them
hApLYC:: db             ; mid-frame (StatLagRestore)

SECTION "hw stat code", ROM0

StatHandler:
	push hl                 ; 4
	ldh a, [hBandIdx]       ; 3
	and a                   ; 1
	jr z, StatEntry         ; 2 (not taken on a band line)
	ld l, a                 ; 1
	ld h, HIGH(wBand)       ; 2
	ld a, [hl]              ; 2
	ldh [hNext], a          ; 3
	dec l                   ; 1
	ld a, l                 ; 1
	ldh [hBandIdx], a       ; 3
	jr z, BandEnd           ; 2 (not taken until the last line)
	pop hl                  ; 3
	pop af                  ; 3
StatBandReti::
	reti                    ; 4

; The band's last line: back to the LYC source for the next record.
BandEnd:
	ld a, STAT_LYC
	ldh [rSTAT], a
	ldh a, [rIF]            ; a DMG STAT write raises a spurious request
	and ~IF_STAT & $FF
	ldh [rIF], a
	pop hl
	pop af
	reti

; An LYC entry: dispatch through the record's routine with C = arg.
StatEntry:
	push bc
	ldh a, [hSchedPtr]
	inc a
	ld l, a
	ld h, HIGH(wSched)
	ld c, [hl]
	inc l
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	jp hl

; Advances to the next record and writes its LY to LYC.
StatNext::
	ldh a, [hSchedPtr]
	add 4
	ldh [hSchedPtr], a
	ld l, a
	ld h, HIGH(wSched)
	ld a, [hl]
	ldh [rLYC], a
	pop bc
	pop hl
	pop af
	reti

; The top HUD's split, at LY = 8N - 1 (06 ▸ Window and sprites at a split):
; WX = C (167 hides the window) and LCDC | OBJ read before the wait (K3),
; both stored in this line's HBlank.
SplitHud::
IF !DEF(MUT_SPLIT_CONST)
	ldh a, [rLCDC]
	or LCDC_OBJ_ON
ELSE
	ld a, SPLIT_LCDC_CONST  ; mutation: a table constant, bit 3 as built
ENDC
	ld b, a
IF DEF(MUT_SPLIT_LATE)
.notHBlank                  ; mutation: one line late, to prove the checks
	ldh a, [rSTAT]
	and STAT_MODE
	jr nz, .notHBlank
.notOAM
	ldh a, [rSTAT]
	and STAT_MODE
	cp 2
	jr nz, .notOAM
ENDC
.wait
	ldh a, [rSTAT]
	and STAT_MODE
	jr nz, .wait
	ld a, c
SplitWX::
	ldh [rWX], a
	ld a, b
SplitLCDC::
	ldh [rLCDC], a
	jp StatNext

; A band's start, an LYC entry at its first line - 1: C = its line count.
; It writes the first line's value in this line's HBlank itself, as the
; split does, then turns on the HBlank source while in mode 0, which raises
; no edge until the next line's HBlank. (Turning the source on and waiting
; for the HBlank interrupt instead missed it: the dispatch lands the STAT
; write at tick 536 of line 23, after its mode 3 ended at about 516, so
; every value went one line late.)
BandStart::
	ld l, c
	inc l
	ld h, HIGH(wBand)
	ld b, [hl]              ; T[count + 1] = the first line's value
	dec l
	ld a, [hl]
	ldh [hNext], a          ; T[count] = the second line's
	dec l
	ld a, l
	ldh [hBandIdx], a       ; count - 1 HBlank steps remain
.wait
	ldh a, [rSTAT]
	and STAT_MODE
	jr nz, .wait
	ld a, b
BandFirstWrite::
	ldh [rSCX], a
	ld a, STAT_MODE_0
	ldh [rSTAT], a
	ldh a, [rIF]            ; the spurious request of a DMG STAT write
	and ~IF_STAT & $FF
	ldh [rIF], a
	jp StatNext

; Step 2 on a frame with nothing published (a lag frame). 06 restores the
; register shadows only under hFrameReady, but the split and a band change
; WX, LCDC, SCX and LYC mid-frame, so without this a lag frame would show
; the window hidden and the objects over the HUD. Re-applies the last
; applied values, never the shadows, which a running tick may be writing.
StatLagRestore::
IF !DEF(MUT_NO_LAG_RESTORE)
	ldh a, [hApLCDC]
	ld b, a
	ldh a, [hMapSelect]
	or b
	ldh [rLCDC], a
	ldh a, [hApSCX]
	ldh [rSCX], a
	ldh [hNext], a
	ldh a, [hApWX]
	ldh [rWX], a
	ldh a, [hApLYC]
	ldh [rLYC], a
	xor a
	ldh [hSchedPtr], a
	ldh [hBandIdx], a
ENDC                        ; mutation: a lag frame keeps the split's registers
	ld hl, wLagFrames
	inc [hl]
IF DEF(TICK_LOCK)
	jp VBlankHandler.notApplied ; nothing published: no drain (04 §7)
ELSE
	jp VBlankHandler.drain
ENDC

; Main code, LCD off: STAT to the LYC source, the schedule at its start.
StatInit::
	ld a, STAT_LYC
	ldh [rSTAT], a
	xor a
	ldh [hSchedPtr], a
	ldh [hBandIdx], a
	ldh a, [rIF]
	and ~IF_STAT & $FF
	ldh [rIF], a
	ret
