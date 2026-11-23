; S21's halt-paced playback (S17e/S17f's stream, on the baked chord in SRAM).
;
; IME is off and the timer paces the CPU: each slice is HALT, a few nops that hold the
; write at its byte's phase, the write of the next stream byte, then the app's work
; (`call AppTick`). A slice that overruns its byte period makes the next write late and
; the DAC plays the old byte, so the work of a slice is bounded (S17f: 832 T at n = 255).
; HL, DE and C belong to the stream (the read pointer, the loop's start, the wave RAM
; address); the work may use A and B, and pushes the rest.
;
; One copy of the stream per pitch (the nops and TMA values are per pitch, make_pitch.py),
; so a pitch is a jump: NoteGo sets the note up and jumps to that pitch's prologue, which
; triggers the channel, waits the calibrated delay and pad (landing.inc) and starts the
; timer. A note change is a new NoteGo at a block boundary; the DAC's gate there is the
; note's onset.
;
; Config bytes: RunPat 1 plays the 16-step pattern, 0 holds RunPitch; RunSlices is the
; loops a held note plays before its tail. A held note (RunPat 0) can carry one scripted
; action at RunCut groups of 4 blocks (128 samples) from its start, RunAct: 1 jumps to the tail off the
; slice grid, 2 starts pitch RunStep2 (a chord change: the new note's onset cuts the old
; sound). RunFade 1 holds NR32 = 0 for the block before the action and restores it after.

; 1: every slice counts itself late when the timer's flag is already set at its HALT, which
; costs 32 T a slice (a build that passes with it passes without).
DEF LATE_CHECK EQU 1

INCLUDE "stream.inc"
INCLUDE "landing.inc"

SECTION "HaltVars", WRAM0
wLoopStartW: ds 2               ; the loop's bounds as window addresses (all in one bank)
wLoopEndW:   ds 2
wEndW:       ds 2               ; the end the block check compares with: $FFFF until the stream is in the end's bank
wEndWR:      ds 2               ; the end's window address
wEndBank:    ds 1
wPayload:    ds 2               ; the payload's SRAM linear offset
wPtr:        ds 2
wPitch:      ds 1
wVbSeen:     ds 1
wPat:        ds 1
wBank:       ds 1
wHaltSlices: ds 1               ; wSlices a note starts with
wLate:       ds 1               ; slices that began with the timer's flag already set (LATE_CHECK)
wLateAt:     ds 1               ; the last such slice's index
wLateMask:   ds 2               ; a bit per slice that was ever late
wNoteDiv:    ds 1               ; blocks into the current group of 4
wContourOn:  ds 1               ; 1: HaltTick steps the wave volume through wContour (mode 10, the audition)
wContourDiv: ds 1               ; blocks into the current group of 4
wContourIdx: ds 1               ; the step the wave volume is at
wEnded:      ds 1               ; mode 12: 1 once the stream has reached the sample's end (the silence block follows)
wLoopEndBank: ds 1              ; the SRAM bank the loop's end is in (the off-grid tail jump lands there)

SECTION "HaltTables", ROM0
INCLUDE "steppitch.inc"

Prologues:
FOR i, PITCHES
    dw Prologue{d:i}
ENDR

SilenceBlock:
    ds 16, $88

SECTION "Halt", ROM0

; HL = a SRAM linear offset -> HL = its window address (the bank is not touched).
MACRO TO_WIN
    ld a, h
    and $1F
    or $A0
    ld h, a
ENDM

; The bake's or the cache's chord is slot 0: its bounds into window addresses, then the pattern.
HaltPlay:
    di
    xor a
    call PlaySlot
    ld a, [wPos]
    ld [wPayload], a
    ld a, [wPos + 1]
    ld [wPayload + 1], a
    ld a, [wLoopStart]
    ld l, a
    ld a, [wLoopStart + 1]
    ld h, a
    TO_WIN
    ld a, l
    ld [wLoopStartW], a
    ld a, h
    ld [wLoopStartW + 1], a
    ld a, [wLoopEnd]
    ld l, a
    ld a, [wLoopEnd + 1]
    ld h, a
    TO_WIN
    ld a, l
    ld [wLoopEndW], a
    ld a, h
    ld [wLoopEndW + 1], a
    ld a, [wLoopEnd + 1]
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [wLoopEndBank], a
    ld a, [RunPat]
    ld [wPat], a
    ld a, [RunSlices]
    ld [wHaltSlices], a
    ld a, 1
    ld [wUiMode], a
.vblank:
    ldh a, [rLY]
    cp 144
    jr c, .vblank               ; IME is off from here (the bake's VBlank handler is done)
    ld hl, $9800                ; the row's first draw here, in this VBlank: a slice has no room for it
    ld b, BAR_CELLS
    xor a
.clear:
    ld [hl+], a
    dec b
    jr nz, .clear
    ld a, TILE_DOT
    ld [$9800], a
    xor a
    ld [wRowDirty], a
    ld [wStep], a
    ld [wFrame], a
    ld [wStepNow], a
    ld [wVbSeen], a
    ld [wLate], a
    ld [wLateAt], a
    ld [wLateMask], a
    ld [wLateMask + 1], a
    ld [wNoteLeft], a
    ld [wNoteAct], a
    ld [wRestore], a
    ld [wNoteDiv], a
    ld [wContourDiv], a
    ld [wContourIdx], a
    ld [wContourOn], a
    ld a, [wMode]
    cp 10
    jr z, .audition
    cp 12
    jr nz, .noContour
    ld a, 2                     ; 12: the baked chord's sustain loops while A is down, then its tail plays and the UI comes back
    ld [wContourOn], a
    xor a
    ld [wEnded], a
    ld a, 1
    ld [wUiBaked], a            ; the slot is the full bake, and the patch has not changed since
    ld a, 1
    ld [wHaltSlices], a
    jr .noContour
.audition:
    ld a, 1
    ld [wContourOn], a
    ld a, [wContour]            ; the first step's volume before the note starts
    ldh [rNR32], a
.noContour:
    ld a, [wPat]
    or a
    jr nz, .noScript
    ld a, [RunAct]
    ld [wNoteAct], a
    or a
    jr z, .noScript
    ld a, [RunCut]
    ld [wNoteLeft], a
.noScript:
    ld a, [wPat]
    or a
    ld a, [RunPitch]
    jr z, NoteGo
    ld a, [StepPitch]           ; the pattern starts at step 0's pitch
    jr NoteGo

; A = the pitch: the window at the payload's start, wave RAM's first block, then the pitch's prologue.
NoteGo:
    ld [wPitch], a
    di
    xor a
    ldh [rNR30], a              ; the DAC off: wave RAM takes writes at any time
    ld a, [wHaltSlices]
    ld [wSlices], a
    ld a, [wEnd]
    ld l, a
    ld a, [wEnd + 1]
    ld h, a
    TO_WIN
    ld a, l
    ld [wEndWR], a
    ld a, h
    ld [wEndWR + 1], a
    ld a, [wEnd + 1]
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [wEndBank], a
    ld a, $FF
    ld [wEndW], a
    ld [wEndW + 1], a
    ld a, [wPayload + 1]
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [wBank], a
    ld hl, wEndBank
    cp [hl]
    jr nz, .endFar
    ld a, [wEndWR]
    ld [wEndW], a
    ld a, [wEndWR + 1]
    ld [wEndW + 1], a
.endFar:
    ld a, [wPayload]
    ld l, a
    ld a, [wPayload + 1]
    ld h, a
    call SramAddr
    ld c, $30
    REPT BLOCK
        ld a, [hl+]
        ldh [c], a
        inc c
    ENDR
    ld a, l
    ld [wPtr], a
    ld a, h
    ld [wPtr + 1], a
    ld a, [wPitch]
    add a, a
    ld e, a
    ld d, 0
    ld hl, Prologues
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    jp hl

; The work of every slice. A and B only; the VBlank's work is three stages, one a slice
; (the pulse's note, the noise's, the row), each pushing what it uses.
AppTick:
    ldh a, [rLY]
    cp 144
    jr nc, .vblank
    xor a
    ld [wVbSeen], a
    ret
.vblank:
    ld a, [wVbSeen]
    cp 3
    ret nc
    inc a
    ld [wVbSeen], a
    push bc
    push de
    push hl
    cp 2
    jr c, .stage1
    jr z, .stage2
    call PlayRow
    ld a, [wPat]
    or a
    jr nz, .out
    ld [wStepNow], a            ; a held note takes no step
    jr .out
.stage1:
    call PlayPulse
    jr .out
.stage2:
    call PlayNoise
.out:
    pop hl
    pop de
    pop bc
    ret

; The block's last slice carries BlockEnd (136 T at the loop's wrap) and does no app work: the
; VBlank's stages wait for the next slice (the flag keeps its place), so the worst slice is
; the stream plus one of the two.
AppNone:
    ret

; The audition or the baked chord is over: back to the UI.
PlayExit:
    xor a
    ld [wStepNow], a
    ld [wContourOn], a
    jp ResumeOrIdle

; At a block boundary, the step clock asked for the next note.
NextNote:
    cp 3
    jp z, PlayExit              ; the audition or the baked chord has played out
    cp 2
    jr nz, .step
    xor a                       ; a scripted chord change: RunStep2's pitch, the step clock untouched
    ld [wStepNow], a
    ld a, [RunStep2]
    jp NoteGo
.step:
    xor a
    ld [wStepNow], a
    ld a, [wStep]
    inc a
    and $0F
    ld [wStep], a
    ld e, a
    ld d, 0
    ld hl, StepPitch
    add hl, de
    ld a, [hl]
    jp NoteGo

; Every 4 blocks (128 samples): the audition (wContourOn 1) takes the wave volume to the next step of wContour (holding at the first
; sustain step while A is down) and ends after the last; a baked chord's play (2) loops its sustain while A is down and ends a few steps after the sample does. The end asks the stream for a "note" 3, which returns to the UI.
ContourTick:
    ld a, [wContourDiv]
    inc a
    and 3
    ld [wContourDiv], a
    ret nz
    ld a, [wContourIdx]
    ld b, a
    ld a, [wContourOn]
    cp 2
    ld a, b
    jr z, .count
    ld b, a
    ld a, [wCad]
    cp b
    ld a, b
    jr nz, .step
    ld a, $10                   ; the first sustain step: the key's state decides. Held: stay here, and keep the loop going
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    ld b, a
    ld a, $30
    ldh [rP1], a
    bit 0, b                    ; A pressed reads 0
    jr nz, .keyUp
    ld a, 255
    ld [wSlices], a
    ret
.keyUp:
    ld a, [wCg]                 ; let go: on to the release (past the sustain's remaining steps), or out if it is beyond the table
    dec a
    cp 127
    jr c, .jump
    ld a, 127
.jump:
    ld [wContourIdx], a
.step:
    cp 127
    jr nc, .exit
    inc a
    ld [wContourIdx], a
    push hl
    ld hl, wContour
    add a, l
    ld l, a
    jr nc, .read
    inc h
.read:
    ld a, [hl]
    ldh [rNR32], a
    pop hl
    ret
.count:
    ld a, [wEnded]
    or a
    jr nz, .over
    ld a, $10                   ; the baked chord: A down keeps the sustain loop going, up lets this pass be its last
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    ld b, a
    ld a, $30
    ldh [rP1], a
    ld a, 255
    bit 0, b
    jr z, .held
    ld a, 1
.held:
    ld [wSlices], a
    ret
.over:
    ld a, [wContourIdx]         ; the sample has ended: a few steps of silence (the last block is still sounding), then out
    inc a
    ld [wContourIdx], a
    cp 4
    ret c
.exit:
    ld a, 3
    ld [wStepNow], a
    ret

; The scripted action's countdown, at a block boundary (A and B only; HL, DE, C are the stream's).
HaltTick:
    ld a, [wContourOn]
    or a
    call nz, ContourTick
    ld a, [wRestore]
    or a
    jr z, .noRestore
    xor a
    ld [wRestore], a
    ld a, $20
    ldh [rNR32], a
.noRestore:
    ld a, [wNoteLeft]
    or a
    ret z
    ld a, [wNoteDiv]            ; RunCut counts groups of 4 blocks (128 samples): 255 of them reach 4 s
    inc a
    and 3
    ld [wNoteDiv], a
    ret nz
    ld a, [wNoteLeft]
    cp 2
    jr nz, .count
    ld a, [RunFade]
    and 1
    jr z, .count
    xor a
    ldh [rNR32], a
.count:
    ld a, [wNoteLeft]
    dec a
    ld [wNoteLeft], a
    ret nz
    ld a, 1
    ld [wRestore], a
    ld a, [wNoteAct]
    cp 2
    jr z, .change
    ; 1: the tail now: stop looping and read on from the loop's end
    xor a
    ld [wSlices], a
    ld a, [wLoopEndBank]
    ld [wBank], a
    ld [SRAM_BANK], a
    ld b, a
    ld a, $FF
    ld [wEndW], a
    ld [wEndW + 1], a
    ld a, [wEndBank]
    cp b
    jr nz, .far
    ld a, [wEndWR]
    ld [wEndW], a
    ld a, [wEndWR + 1]
    ld [wEndW + 1], a
.far:
    ld a, [wLoopEndW]
    ld l, a
    ld a, [wLoopEndW + 1]
    ld h, a
    ret
.change:
    ld a, 2
    ld [wStepNow], a
    ret

MACRO PROLOGUE
Prologue\1:
    xor a
    ldh [rTAC], a              ; the timer off before the divider is reset below: a reset with the timer still on from the last play can tick it
                               ; early (when the divider's selected bit is high), which moved every write 16 T and left a replay silent
    ld a, $80
    ldh [rNR30], a
    ld a, LOW(P\1_X)
    ldh [rNR33], a
    ld a, $80 | HIGH(P\1_X)
    ldh [rNR34], a             ; the trigger: the writes are timed from here
    db $06                     ; ld b, n: the landing delay, patched by the calibration
P\1Delay::
    db P\1_DELAY
    ld a, b
    or a
    jr z, .padded
.delay:
    dec b
    jr nz, .delay              ; 16 T a unit
.padded:
    db $3E                     ; ld a, n: the pad, 4 T a unit
P\1Pad::
    db P\1_PAD
    ld c, a
    ld a, LOW(.sledEnd)
    sub c
    ld l, a
    ld a, HIGH(.sledEnd)
    sbc 0
    ld h, a
    jp hl
.sled:
    nop
    nop
    nop
.sledEnd:
    ld a, [wPtr]
    ld l, a
    ld a, [wPtr + 1]
    ld h, a
    ld c, $30
    ld a, [wLoopStartW]
    ld e, a
    ld a, [wLoopStartW + 1]
    ld d, a
    ld a, P\1_TMAF
    ldh [rTMA], a
    ldh [rTIMA], a
    xor a
    ldh [rDIV], a
    ldh [rIF], a
    ld a, $04
    ldh [rIE], a
    ld a, $05
    ldh [rTAC], a
ENDM

MACRO SLICE
S\1_\2:
IF LATE_CHECK
    ldh a, [rIF]
    and $04
    jr z, .ok\@
    ld a, [wLate]
    inc a
    ld [wLate], a
    ld a, \2
    ld [wLateAt], a
    ld a, [wLateMask + (\2 / 8)]
    or 1 << (\2 % 8)
    ld [wLateMask + (\2 / 8)], a
.ok\@:
ENDC
    halt
    REPT \3
        nop
    ENDR
    ld a, [hl+]
    ldh [c], a                 ; the write: it lands on the byte the channel fetches
    xor a
    ldh [rIF], a               ; the timer's flag, cleared before the next HALT
    ld a, \4
    ldh [rTMA], a
    call \5
ENDM

; The block's last slice carries the bookkeeping: the window's end (the next bank), the
; loop's end (back to its start while loops are left), the sample's end (silence), a
; requested note change. 48 T on the common path.
MACRO BLOCK_END
BlockEnd\1:
    ld a, h
    cp $C0
    jr nz, .noBank\@
    ld a, [wBank]
    inc a
    and $03
    ld [wBank], a
    ld [SRAM_BANK], a
    ld h, $A0
    ld b, a
    ld a, [wEndBank]
    cp b
    jr nz, .noBank\@
    ld a, [wEndWR]             ; the stream is in the bank the sample ends in: arm the end check
    ld [wEndW], a
    ld a, [wEndWR + 1]
    ld [wEndW + 1], a
.noBank\@:
    ld a, [wLoopEndW]
    cp l
    jr nz, .noLoop\@
    ld a, [wLoopEndW + 1]
    cp h
    jr nz, .noLoop\@
    ld a, [wSlices]
    cp 2
    jr c, .noLoop\@            ; the last slice has just played (0 or 1 left): on into the tail
    dec a
    ld [wSlices], a
    ld h, d
    ld l, e
.noLoop\@:
    ld a, [wEndW]
    cp l
    jr nz, .noEnd\@
    ld a, [wEndW + 1]
    cp h
    jr nz, .noEnd\@
    ld hl, SilenceBlock
    ld a, 1
    ld [wEnded], a
    ld a, LOW(SilenceBlock + 16)
    ld [wEndW], a
    ld a, HIGH(SilenceBlock + 16)
    ld [wEndW + 1], a
.noEnd\@:
    ld a, [wNoteLeft]
    ld b, a
    ld a, [wRestore]
    or b
    ld b, a
    ld a, [wContourOn]
    or b
    call nz, HaltTick           ; may move HL (the tail jump) and ask for a note (wStepNow = 2)
    ld a, [wStepNow]
    or a
    jp nz, NextNote
    jp S\1_0
ENDM

MACRO STREAM
    PROLOGUE \1
    SLICE \1, 0, P\1_N0, P\1_T0, AppTick
    SLICE \1, 1, P\1_N1, P\1_T1, AppTick
    SLICE \1, 2, P\1_N2, P\1_T2, AppTick
    SLICE \1, 3, P\1_N3, P\1_T3, AppTick
    SLICE \1, 4, P\1_N0, P\1_T0, AppTick
    SLICE \1, 5, P\1_N1, P\1_T1, AppTick
    SLICE \1, 6, P\1_N2, P\1_T2, AppTick
    SLICE \1, 7, P\1_N3, P\1_T3, AppTick
    SLICE \1, 8, P\1_N0, P\1_T0, AppTick
    SLICE \1, 9, P\1_N1, P\1_T1, AppTick
    SLICE \1, 10, P\1_N2, P\1_T2, AppTick
    SLICE \1, 11, P\1_N3, P\1_T3, AppTick
    SLICE \1, 12, P\1_N0, P\1_T0, AppTick
    SLICE \1, 13, P\1_N1, P\1_T1, AppTick
    SLICE \1, 14, P\1_N2, P\1_T2, AppTick
    SLICE \1, 15, P\1_N3, P\1_T3, AppNone
    BLOCK_END \1
ENDM

FOR i, PITCHES
    STREAM {d:i}
ENDR
