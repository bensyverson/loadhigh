; S17f: a halt-paced wave stream (S17e step 2, leaf NfomeB).
;
; The wave voice plays a 32-sample table; every byte of it is rewritten, while it
; plays, by one CPU write at the exact cycle the channel fetches that byte (S17d,
; S17e: a landed write replaces the byte being fetched, one phase of 255), so the
; DAC never turns off and the reload's gate is gone.
;
; The CPU is paced by the timer, not by interrupts (IME is off): each slice starts
; with HALT, which wakes at a fixed latency when the timer's flag sets, writes the
; next stream byte, clears the flag, and then runs the app's work (here a busy loop
; of RunWork * 16 T). A slice that overruns leaves the flag already set, so the
; next HALT does not wait and its write is late: a missed byte.
;
; x = 1793: a sample is 510 T, a byte 1,020 T. The timer ticks every 16 T, so the
; period alternates 64, 64, 64, 63 ticks (4,080 T over four bytes); a slice's nops
; (3, 2, 1, 0) take back the 0, 4, 8, 12 T the timer is ahead, so every write lands
; at the same phase of its byte. Sixteen slices make a block (16 bytes, 32
; samples); the stream pointer wraps at the sample's loop end.
;
; Set the run with `gbcli run --patch NAME=$NN`:
;   RunDelay  16 T a unit, from the trigger to the timer's start
;   RunPad    4 T a unit (0..3) added to that
;   RunWork   16 T a unit of busy work in every slice
;   RunSample 0 the chord pad, 1 the sine
;   RunAuto   2: a work take: AutoWork's 12 levels at RunDelay and RunPad, RunAutoBlocks blocks each
;   RunAuto   1: a calibration take: AutoTable's 12 settings, RunAutoBlocks blocks each
;             (a short silence between them: the DAC is off while the table reloads)
; The first two align the writes with the channel's fetch; the search is
; spikes/s17f/calibrate.py.

DEF rDIV  EQU $FF04
DEF rTIMA EQU $FF05
DEF rTMA  EQU $FF06
DEF rTAC  EQU $FF07
DEF rIF   EQU $FF0F
DEF rNR50 EQU $FF24
DEF rNR51 EQU $FF25
DEF rNR52 EQU $FF26
DEF rNR30 EQU $FF1A
DEF rNR32 EQU $FF1C
DEF rNR33 EQU $FF1D
DEF rNR34 EQU $FF1E
DEF rIE   EQU $FFFF

INCLUDE "pitch.inc"           ; PITCH_X and the timer pattern: make_pitch.py

DEF PAYLOAD EQU 16             ; bytes of header before the packed levels
DEF BLOCK EQU 16               ; packed bytes in wave RAM (32 samples)

SECTION "Restart vectors", ROM0[$0000]
    ds $40, $FF

SECTION "Header", ROM0[$0100]
    nop
    jp Start
    ds $0150 - @, 0

SECTION "SampleBank", ROMX, BANK[1]
ChordFile:
    INCBIN "pad8k.bin"
SineFile:
    INCBIN "sine.bin"

SECTION "Config", ROM0
RunDelay::
    db 0
RunPad::
    db 0
RunWork::
    db 0
RunSample::
    db 0                       ; 0 the chord pad, 1 a 1,004 Hz sine (no block-rate content)
RunAuto::
    db 0                       ; 1: step through AutoTable, RunAutoBlocks blocks each, forever
RunAutoBlocks::
    dw 514                     ; two seconds a setting
; delay, pad for each calibration step: the SameBoy setting (13, 0) and its neighbors
AutoTable:
    db 12, 0, 12, 1, 12, 2, 12, 3
    db 13, 0, 13, 1, 13, 2, 13, 3
    db 14, 0, 14, 1, 14, 2, 14, 3
; RunAuto 2: the work (16 T units) for each step, at RunDelay and RunPad
AutoWork:
    db 0, 10, 20, 30, 36, 40, 44, 46, 48, 50, 52, 54
DEF AUTO_STEPS EQU 12

SECTION "Vars", WRAM0[$C000]
wPtr::       ds 2
wLoopStart:  ds 2
wLoopEnd:    ds 2
wStart:      ds 2
wSlice:      ds 2
wMagic:      ds 2
wCombo:      ds 1
wLeft:       ds 2
wDelay:      ds 1
wPad:        ds 1
wWork:       ds 1

SECTION "Start", ROM0

MACRO WRAP_PTR
    ld a, [wLoopEnd]
    cp l
    jr nz, .done\@
    ld a, [wLoopEnd + 1]
    cp h
    jr nz, .done\@
    ld a, [wLoopStart]
    ld l, a
    ld a, [wLoopStart + 1]
    ld h, a
.done\@:
ENDM

; One slice: wait for the timer, write the next stream byte, clear the flag, set
; the reload for the overflow after next, then the app's work.
;   \1 index, \2 nops to hold the write at its byte's phase, \3 TMA for that reload
MACRO SLICE
Slice\1:
    halt
    REPT \2
        nop
    ENDR
    ld a, [hl+]
    ldh [c], a                 ; the write: it lands on the byte the channel fetches
    xor a
    ldh [rIF], a               ; clear the timer flag before the next HALT
    ld a, \3
    ldh [rTMA], a
    ld a, [wWork]
    ld b, a
    or a
    jr z, .idle\@
.work\@:
    dec b
    jr nz, .work\@
.idle\@:
ENDM

Start:
    di
    ld sp, $E000
    xor a
    ldh [rNR30], a             ; DAC off while wave RAM is rewritten (a restart)
    ld a, [RunDelay]
    ld [wDelay], a
    ld a, [RunPad]
    ld [wPad], a
    ld a, [RunWork]
    ld [wWork], a
    ld a, [RunAuto]
    or a
    jr z, .manual
    ld a, [wMagic]
    cp $A5
    jr nz, .first
    ld a, [wMagic + 1]
    cp $5A
    jr z, .known
.first:
    ld a, $A5
    ld [wMagic], a
    ld a, $5A
    ld [wMagic + 1], a
    ld a, AUTO_STEPS - 1       ; the first pass wraps to step 0
    ld [wCombo], a
.known:
    ld a, [wCombo]
    inc a
    cp AUTO_STEPS
    jr c, .inrange
    xor a
.inrange:
    ld [wCombo], a
    ld c, a
    ld a, [RunAuto]
    cp 2
    jr z, .workSteps
    ld a, c
    add a, a
    ld e, a
    ld d, 0
    ld hl, AutoTable
    add hl, de
    ld a, [hl+]
    ld [wDelay], a
    ld a, [hl]
    ld [wPad], a
    jr .stepped
.workSteps:
    ld e, c
    ld d, 0
    ld hl, AutoWork
    add hl, de
    ld a, [hl]
    ld [wWork], a
.stepped:
    ld a, [RunAutoBlocks]
    ld [wLeft], a
    ld a, [RunAutoBlocks + 1]
    ld [wLeft + 1], a
    ld bc, 15000
.gap:
    dec bc                     ; 28 T a pass: about 100 ms of silence (the DAC is off) marks the step
    ld a, b
    or c
    jr nz, .gap
.manual:
    ld a, $80
    ldh [rNR52], a
    ld a, $77
    ldh [rNR50], a
    ld a, $FF
    ldh [rNR51], a
    ld a, $20
    ldh [rNR32], a             ; wave volume 100%
    ; the pad's pointers (S17's SelectSample, for the one file)
    ld hl, ChordFile
    ld a, [RunSample]
    or a
    jr z, .picked
    ld hl, SineFile
.picked:
    push hl
    inc hl
    inc hl
    inc hl
    inc hl
    ld a, [hl+]
    ld [wStart], a
    ld a, [hl+]
    ld [wStart + 1], a
    ld a, [hl+]
    ld [wSlice], a
    ld a, [hl+]
    ld [wSlice + 1], a
    pop hl
    ld bc, PAYLOAD
    add hl, bc
    ld a, l
    ld [wPtr], a
    ld a, h
    ld [wPtr + 1], a
    ld a, [wStart]
    ld e, a
    ld a, [wStart + 1]
    ld d, a
    ld a, [wSlice]
    ld c, a
    ld a, [wSlice + 1]
    ld b, a
    ld h, d
    ld l, e
    add hl, bc
    srl h
    rr l
    ld a, [wPtr]
    ld c, a
    ld a, [wPtr + 1]
    ld b, a
    add hl, bc
    ld a, l
    ld [wLoopEnd], a
    ld a, h
    ld [wLoopEnd + 1], a
    ld a, [wStart]
    ld e, a
    ld a, [wStart + 1]
    ld d, a
    ld h, d
    ld l, e
    srl h
    rr l
    add hl, bc
    ld a, l
    ld [wLoopStart], a
    ld a, h
    ld [wLoopStart + 1], a
    ; block 0 into wave RAM, the pointer on to block 1
    ld a, [wPtr]
    ld l, a
    ld a, [wPtr + 1]
    ld h, a
    ld c, $30
    REPT BLOCK
        ld a, [hl+]
        ldh [c], a
        inc c
    ENDR
    WRAP_PTR
    ld a, l
    ld [wPtr], a
    ld a, h
    ld [wPtr + 1], a
    ld a, $80
    ldh [rNR30], a
    ld a, LOW(PITCH_X)
    ldh [rNR33], a
    ld a, $80 | HIGH(PITCH_X)
    ldh [rNR34], a             ; trigger: the writes are timed from here
    ld a, [wDelay]
    ld b, a
    or a
    jr z, .padded
.delay:
    dec b
    jr nz, .delay              ; 16 T a unit
.padded:
    ld a, [wPad]
    ld c, a
    ld a, LOW(PadSledEnd)
    sub c
    ld l, a
    ld a, HIGH(PadSledEnd)
    sbc 0
    ld h, a
    jp hl                      ; RunPad nops, 4 T each
PadSled:
    nop
    nop
    nop
PadSledEnd:
    ld a, [wPtr]
    ld l, a
    ld a, [wPtr + 1]
    ld h, a
    ld c, $30                  ; the write address is not what lands: any wave RAM address
    ld a, [wLoopStart]
    ld e, a
    ld a, [wLoopStart + 1]
    ld d, a                    ; DE = the loop's start, for the wrap's 8 T reload
    ld a, TMA_FIRST
    ldh [rTMA], a              ; the first period, and the ticks to the first overflow
    ldh [rTIMA], a
    xor a
    ldh [rDIV], a              ; the timer's phase from here, whatever the boot left
    ldh [rIF], a
    ld a, $04
    ldh [rIE], a               ; the timer's flag is the only one HALT looks at
    ld a, $05
    ldh [rTAC], a              ; enable, 262,144 Hz: a tick is 16 T

Streamer:
    SLICE 0, NOPS0, TMA0
    SLICE 1, NOPS1, TMA1
    SLICE 2, NOPS2, TMA2
    SLICE 3, NOPS3, TMA3
    SLICE 4, NOPS0, TMA0
    SLICE 5, NOPS1, TMA1
    SLICE 6, NOPS2, TMA2
    ld a, [RunAuto]            ; a calibration take counts its blocks here, in a slice with room
    or a
    jr z, .go7
    ld a, [wLeft]
    sub 1
    ld [wLeft], a
    ld a, [wLeft + 1]
    sbc 0
    ld [wLeft + 1], a
    ld b, a
    ld a, [wLeft]
    or b
    jr nz, .go7
    xor a
    ldh [rIE], a
    ldh [rTAC], a
    ldh [rIF], a
    jp Start
.go7:
    SLICE 7, NOPS3, TMA3
    SLICE 8, NOPS0, TMA0
    SLICE 9, NOPS1, TMA1
    SLICE 10, NOPS2, TMA2
    SLICE 11, NOPS3, TMA3
    SLICE 12, NOPS0, TMA0
    SLICE 13, NOPS1, TMA1
    SLICE 14, NOPS2, TMA2
    SLICE 15, NOPS3, TMA3
BlockWrap:
    ld a, [wLoopEnd]           ; the block's last slice carries the wrap: DE holds the loop's
    cp l                       ; start, so the reload is 8 T; 48 T usually, 80 T at the wrap
    jr nz, .done
    ld a, [wLoopEnd + 1]
    cp h
    jr nz, .done
    ld h, d
    ld l, e
.done:
    jp Slice0
