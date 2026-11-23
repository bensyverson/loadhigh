; The block kernel: 16 samples at a time (one envelope step at Ctrl 16), the six voices one at a
; time, each multiply a lookup into a ROM row keyed by the voice's amplitude or index (make_rows.py).
; Included by main.asm after its definitions.

DEF ROW_AMP_BANK EQU 2
DEF ROW_MOD_BANK EQU 6
DEF COMBINE_BANK EQU 14
DEF HEAD_SAMPLES EQU 1024
DEF ROMB EQU $2000              ; MBC5's ROM bank register (low 8 bits)

SECTION "RowsAmp0", ROMX, BANK[2], ALIGN[8]
    INCBIN "rows-amp.bin", $0000, $4000
SECTION "RowsAmp1", ROMX, BANK[3], ALIGN[8]
    INCBIN "rows-amp.bin", $4000, $4000
SECTION "RowsAmp2", ROMX, BANK[4], ALIGN[8]
    INCBIN "rows-amp.bin", $8000, $4000
SECTION "RowsAmp3", ROMX, BANK[5], ALIGN[8]
    INCBIN "rows-amp.bin", $C000, $4000
SECTION "RowsMod0", ROMX, BANK[6], ALIGN[8]
    INCBIN "rows-mod.bin", $00000, $4000
SECTION "RowsMod1", ROMX, BANK[7], ALIGN[8]
    INCBIN "rows-mod.bin", $04000, $4000
SECTION "RowsMod2", ROMX, BANK[8], ALIGN[8]
    INCBIN "rows-mod.bin", $08000, $4000
SECTION "RowsMod3", ROMX, BANK[9], ALIGN[8]
    INCBIN "rows-mod.bin", $0C000, $4000
SECTION "RowsMod4", ROMX, BANK[10], ALIGN[8]
    INCBIN "rows-mod.bin", $10000, $4000
SECTION "RowsMod5", ROMX, BANK[11], ALIGN[8]
    INCBIN "rows-mod.bin", $14000, $4000
SECTION "RowsMod6", ROMX, BANK[12], ALIGN[8]
    INCBIN "rows-mod.bin", $18000, $4000
SECTION "RowsMod7", ROMX, BANK[13], ALIGN[8]
    INCBIN "rows-mod.bin", $1C000, $4000

SECTION "BlockHram", HRAM
hModPage:    ds 1
hAmpPage:    ds 1
hAmpBank:    ds 1
hCarLo:      ds 1
hCarHi:      ds 1
hModLo:      ds 1
hModHi:      ds 1
hBaseLo:     ds 1
hBaseHi:     ds 1

SECTION "Block", ROM0

; One pass-2 step in block mode: the release when the block starts at or past the hold, else 16
; samples rendered, packed and stepped.
BlockStep:
    ld a, [wPhase]
    cp 1
    jr nz, .hold
    ld a, [RunStride]
    dec a
    jr z, .hold                 ; an exact pass 1 runs to the end
    ld a, [wN]                  ; an estimate stops at the hold: a release only lowers the crest
    ld hl, wHold
    sub a, [hl]
    ld a, [wN + 1]
    inc hl
    sbc a, [hl]
    jp nc, PeakDone
.hold:
    ld a, [wRelDone]
    or a
    jr nz, .noRel
    ld a, [wN]
    ld hl, wHold
    sub a, [hl]
    ld a, [wN + 1]
    inc hl
    sbc a, [hl]
    jr c, .noRel                ; before the hold
    call ReleaseAll
    ld a, 1
    ld [wRelDone], a
    ret                         ; the step set the release up: the block renders next
.noRel:
    ld a, [wPhase]
    cp 1
    jr nz, .render
    ld a, [wN]
    ld hl, wHead
    sub a, [hl]
    ld a, [wN + 1]
    inc hl
    sbc a, [hl]
    jr c, .render               ; before wHead (the settle point, at least 1,024): every block, so no attack or decay crest is missed
    ld a, [wSkip]               ; then pass 1 renders one block in RunStride: the peak is an estimate
    or a
    jr z, .renderP1
    dec a
    ld [wSkip], a
    call AdvanceAll             ; the skipped block's samples are not rendered, only passed over
    jr .rendered
.renderP1:
    ld a, [RunStride]
    dec a
    ld [wSkip], a
    ld a, [wN]                  ; with every envelope held and the next stride's blocks before the hold, the skipped
    ld hl, wSettle              ; blocks need no envelope step: one jump of the phases after this block does them all
    sub a, [hl]
    ld a, [wN + 1]
    inc hl
    sbc a, [hl]
    jr c, .render
    ld a, [RunStride]
    ld l, a
    ld h, 0
    REPT 4
        add hl, hl
    ENDR
    ld a, [wN]
    add a, l
    ld l, a
    ld a, [wN + 1]
    adc a, h
    ld h, a                     ; HL = wN + 16 * stride
    ld a, [wHold]
    sub a, l
    ld a, [wHold + 1]
    sbc a, h
    jr c, .render
    ld a, [wSkip]
    ld [wBulk], a
    xor a
    ld [wSkip], a
.render:
    call BlockVoices
    ld a, COMBINE_BANK
    ld [ROMB], a
    ld a, [wPhase]
    cp 1
    jr z, .peakPass
    call Combine
    ld a, 1
    ld [ROMB], a
    call BlockPack
    jr .rendered
.peakPass:
    call CombinePeak
    ld a, 1
    ld [ROMB], a
.rendered:
    ld a, [wN]
    add a, 16
    ld [wN], a
    jr nc, .nc
    ld a, [wN + 1]
    inc a
    ld [wN + 1], a
.nc:
    ld a, [wN]
    ld hl, wTotal
    cp [hl]
    jr nz, .more
    ld a, [wN + 1]
    inc hl
    cp [hl]
    jr nz, .more
    ld a, [wPhase]
    cp 1
    jp nz, BakeStep.packDone
    jp PeakDone
.more:
    ld a, [wBulk]
    or a
    jr z, .step
    ld b, a
    xor a
    ld [wBulk], a
    push bc
    call AdvanceN               ; B blocks of phase, no rendering
    pop bc
    ld h, 0
    ld l, b
    REPT 4
        add hl, hl
    ENDR
    ld a, [wN]
    add a, l
    ld [wN], a
    ld a, [wN + 1]
    adc a, h
    ld [wN + 1], a
.bar:
    push bc
    call BarBlock
    pop bc
    dec b
    jr nz, .bar
.step:
    call StepAll
    jp BarBlock

; Pass 1 is done. An exact peak stands; an estimate errs quiet (3% more) so a missed crest does not clip.
PeakDone:
    ld a, [RunStride]
    dec a
    jp z, ScaleBegin
    ld a, [wPeak]
    ld l, a
    ld e, a
    ld a, [wPeak + 1]
    ld h, a
    ld d, a
    REPT 5
        srl d
        rr e
    ENDR
    add hl, de
    ld a, l
    ld [wPeak], a
    ld a, h
    ld [wPeak + 1], a
    jp ScaleBegin               ; the scaling table is built next

; Each voice's phases B blocks on: phase += B * 16 * increment.
MACRO ADVANCE_VOICE_N
    ld a, [\1+V_CAR]
    ld l, a
    ld a, [\1+V_CAR+1]
    ld h, a
    REPT 4
        add hl, hl
    ENDR
    ld de, 0
    ld c, b
.car\@:
    ld a, e
    add a, l
    ld e, a
    ld a, d
    adc a, h
    ld d, a
    dec c
    jr nz, .car\@
    ld a, [\1+V_CP]
    add a, e
    ld [\1+V_CP], a
    ld a, [\1+V_CP+1]
    adc a, d
    ld [\1+V_CP+1], a
    ld a, [\1+V_MOD]
    ld l, a
    ld a, [\1+V_MOD+1]
    ld h, a
    REPT 4
        add hl, hl
    ENDR
    ld de, 0
    ld c, b
.mod\@:
    ld a, e
    add a, l
    ld e, a
    ld a, d
    adc a, h
    ld d, a
    dec c
    jr nz, .mod\@
    ld a, [\1+V_MP]
    add a, e
    ld [\1+V_MP], a
    ld a, [\1+V_MP + 1]
    adc a, d
    ld [\1+V_MP + 1], a
ENDM

AdvanceN:
    ADVANCE_VOICE_N wV1
    ADVANCE_VOICE_N wV2
    ADVANCE_VOICE_N wV3
    ADVANCE_VOICE_N wV4
    ADVANCE_VOICE_N wV5
    ADVANCE_VOICE_N wV6
    ret

; Each voice's phases 16 samples on: phase += 16 * increment.
MACRO ADVANCE_VOICE
    ld a, [\1+V_CAR]
    ld l, a
    ld a, [\1+V_CAR+1]
    ld h, a
    REPT 4
        add hl, hl
    ENDR
    ld a, [\1+V_CP]
    add a, l
    ld [\1+V_CP], a
    ld a, [\1+V_CP+1]
    adc a, h
    ld [\1+V_CP+1], a
    ld a, [\1+V_MOD]
    ld l, a
    ld a, [\1+V_MOD+1]
    ld h, a
    REPT 4
        add hl, hl
    ENDR
    ld a, [\1+V_MP]
    add a, l
    ld [\1+V_MP], a
    ld a, [\1+V_MP+1]
    adc a, h
    ld [\1+V_MP+1], a
ENDM

AdvanceAll:
    ADVANCE_VOICE wV1
    ADVANCE_VOICE wV2
    ADVANCE_VOICE wV3
    ADVANCE_VOICE wV4
    ADVANCE_VOICE wV5
    ADVANCE_VOICE wV6
    ret

; Two levels a byte, high nibble first, appended to wBlock (flushed to SRAM at 16 bytes) and summed.
BlockPack:
    ld a, [wFill]
    ld e, a
    ld d, 0
    ld hl, wBlock
    add hl, de
    ld d, h
    ld e, l
    ld hl, wLevels
    ld b, 8
.byte:
    ld a, [hl+]
    swap a
    ld c, a
    ld a, [hl+]
    or c
    ld [de], a
    inc de
    ld c, a
    ld a, [wCsum]
    add a, c
    ld [wCsum], a
    ld a, [wCsum + 1]
    adc a, 0
    ld [wCsum + 1], a
    dec b
    jr nz, .byte
    ld a, [wFill]
    add a, 8
    ld [wFill], a
    cp BLOCK
    ret nz
    jp PackFlush

; BarSample for the block's 16 samples (32 with no pass 1, where a sample counts twice).
BarBlock:
    ld a, [RunPeak]
    or a
    ld a, 16
    jr z, .n
    ld a, 32
.n:
    ld c, a
    ld a, [wBarTick]
    add a, c
    ld [wBarTick], a
    ld a, [wBarTick + 1]
    adc a, 0
    ld [wBarTick + 1], a
.cell:
    ld hl, wBarStep
    ld a, [wBarTick]
    sub a, [hl]
    ld e, a
    inc hl
    ld a, [wBarTick + 1]
    sbc a, [hl]
    ret c
    ld [wBarTick + 1], a
    ld a, e
    ld [wBarTick], a
    ld a, [wBar]
    cp BAR_CELLS
    jr nc, .cell
    inc a
    ld [wBar], a
    ld a, 1
    ld [wBarDirty], a
    jr .cell


; \1 = a voice. Its row pages and banks, its phase increments, and the switch to its modulator's bank.
MACRO VOICE_PREP
    ld a, [\1+V_AMP]
    ld b, a
    and $3F
    add a, $40
    ldh [hAmpPage], a           ; the amplitude's row: page 64 + amp % 64 of bank 2 + amp / 64
    ld a, b
    rlca
    rlca
    and 3
    add a, ROW_AMP_BANK
    ldh [hAmpBank], a
    ld a, [\1+V_IDX2+1]
    srl a
    ld a, [\1+V_IDX2]
    rra                         ; A = idx2 >> 1: the index
    ld b, a
    and $1F
    add a, a
    add a, $40
    ldh [hModPage], a           ; its row's low page (the high page follows)
    ld a, b
    swap a
    and $0F
    srl a
    add a, ROW_MOD_BANK
    ld [ROMB], a
    ld a, [\1+V_CAR]
    ldh [hCarLo], a
    ld a, [\1+V_CAR+1]
    ldh [hCarHi], a
    ld a, [\1+V_MOD]
    ldh [hModLo], a
    ld a, [\1+V_MOD+1]
    ldh [hModHi], a
ENDM

; One sample of a voice's modulation: the carrier's phase byte into wIdxBuf. BC = the modulator's phase,
; DE = the carrier's; both then advance.
MACRO PHASE_BYTE                ; \1 = the sample's place in the block
    ld l, b                     ; H = the modulator row's low page throughout
    ld a, [hl]
    add a, e                    ; only the carry of the low bytes matters
    inc h
    ld a, [hl]
    adc a, d
    dec h
    ld [wIdxBuf + \1], a
    ldh a, [hCarLo]
    add a, e
    ld e, a
    ldh a, [hCarHi]
    adc a, d
    ld d, a
    ldh a, [hModLo]
    add a, c
    ld c, a
    ldh a, [hModHi]
    adc a, b
    ld b, a
ENDM

PassA:
    FOR k, 16
        PHASE_BYTE k
    ENDR
    ret

; A note's first voice (\1 = the note's buffer): its value, which the amplitude rows hold offset by 128 so a sum of two cannot overflow a byte.
MACRO VALUE_FIRST
    ld a, [wIdxBuf + \2]
    ld l, a
    ld h, b                     ; B = the amplitude row's page
    ld a, [hl]
    ld [\1 + \2], a
ENDM

; Its second: (u1 + u2) >> 1 = ((v1 + v2) >> 1) + 128, the model's halved sum, still offset.
MACRO VALUE_SECOND
    ld a, [wIdxBuf + \2]
    ld l, a
    ld h, b
    ld a, [hl]
    ld c, a
    ld a, [\1 + \2]
    add a, c
    rra
    ld [\1 + \2], a
ENDM

PassB1F:
    FOR k, 16
        VALUE_FIRST wNote1, k
    ENDR
    ret
PassB1S:
    FOR k, 16
        VALUE_SECOND wNote1, k
    ENDR
    ret
PassB2F:
    FOR k, 16
        VALUE_FIRST wNote2, k
    ENDR
    ret
PassB2S:
    FOR k, 16
        VALUE_SECOND wNote2, k
    ENDR
    ret
PassB3F:
    FOR k, 16
        VALUE_FIRST wNote3, k
    ENDR
    ret
PassB3S:
    FOR k, 16
        VALUE_SECOND wNote3, k
    ENDR
    ret

SECTION "BlockCombine", ROMX, BANK[14]     ; ROM0 and bank 1 are full: BlockStep maps this bank for them

; Pass 1: the largest |sum| of the block into wPeak. (The notes' sum is 384 high.)
MACRO PEAK_OF                   ; \1 = the sample, \2 = the note count
    ld a, [wNote1 + \1]
    ld l, a
    ld h, 0
    ld d, 0
    IF \2 >= 2
        ld a, [wNote2 + \1]
        ld e, a
        add hl, de
    ENDC
    IF \2 >= 3
        ld a, [wNote3 + \1]
        ld e, a
        add hl, de
    ENDC
    ld de, -128 * \2
    add hl, de
    bit 7, h
    jr z, .pos\@
    ld a, l
    cpl
    add a, 1
    ld l, a
    ld a, h
    cpl
    adc a, 0
    ld h, a
.pos\@:
    ld a, [wPeak]
    ld e, a
    ld a, [wPeak + 1]
    ld d, a
    ld a, l
    sub a, e
    ld a, h
    sbc a, d
    jr c, .keep\@
    ld a, l
    ld [wPeak], a
    ld a, h
    ld [wPeak + 1], a
.keep\@:
ENDM

CombinePeak1:
    FOR k, 16
        PEAK_OF k, 1
    ENDR
    ret
CombinePeak2:
    FOR k, 16
        PEAK_OF k, 2
    ENDR
    ret
CombinePeak3:
    FOR k, 16
        PEAK_OF k, 3
    ENDR
    ret

CombinePeak:
    ld a, [wNotes]
    cp 2
    jp c, CombinePeak1
    jp z, CombinePeak2
    jp CombinePeak3

; The three notes (each offset by 128) summed into the scaling table's index, which reads the level.
MACRO COMBINE_OF                ; \1 = the sample, \2 = the note count
    ld a, [wNote1 + \1]
    ld l, a
    ld h, 0
    ld d, 0
    IF \2 >= 2
        ld a, [wNote2 + \1]
        ld e, a
        add hl, de
    ENDC
    IF \2 >= 3
        ld a, [wNote3 + \1]
        ld e, a
        add hl, de
    ENDC
    ldh a, [hBaseLo]
    ld e, a
    ldh a, [hBaseHi]
    ld d, a
    add hl, de
    ld a, [hl]
    ld [wLevels + \1], a
ENDM

Combine1:
    FOR k, 16
        COMBINE_OF k, 1
    ENDR
    ret
Combine2:
    FOR k, 16
        COMBINE_OF k, 2
    ENDR
    ret
Combine3:
    FOR k, 16
        COMBINE_OF k, 3
    ENDR
    ret

Combine:
    ld a, [wNotes]
    cp 2
    jp c, Combine1
    jp z, Combine2
    jp Combine3

SECTION "BlockVoices", ROM0

MACRO RUN_VOICE                 ; \1 = the voice, \2 = its note's pass B
    VOICE_PREP \1
    ld a, [\1+V_MP]
    ld c, a
    ld a, [\1+V_MP+1]
    ld b, a
    ld a, [\1+V_CP]
    ld e, a
    ld a, [\1+V_CP+1]
    ld d, a
    ldh a, [hModPage]
    ld h, a
    call PassA
    ld a, c
    ld [\1+V_MP], a
    ld a, b
    ld [\1+V_MP+1], a
    ld a, e
    ld [\1+V_CP], a
    ld a, d
    ld [\1+V_CP+1], a
    ldh a, [hAmpBank]
    ld [ROMB], a
    ldh a, [hAmpPage]
    ld b, a
    call \2
ENDM

; A note's second voice, unless it is off: then the note is the first voice alone (the model divides by 1),
; which is what its buffer already holds.
MACRO SECOND_VOICE
    ld a, [wTwo]
    or a
    jp z, .skip\@
    RUN_VOICE \1, \2
.skip\@:
ENDM

; The 16 samples at wN: each voice's contribution into the three note buffers.
BlockVoices:
    ld a, [wNotes]              ; each note is offset by 128: the sum is 128 * notes high
    ld b, a
    and 1
    rrca                        ; $80 for 1 or 3 notes
    ld c, a
    ld a, b
    srl a                       ; 0 for 1 note, 1 for 2 or 3
    ld b, a
    ld a, [wScaleBase]
    sub a, c
    ldh [hBaseLo], a
    ld a, [wScaleBase + 1]
    sbc a, b
    ldh [hBaseHi], a
    RUN_VOICE wV1, PassB1F
    SECOND_VOICE wV2, PassB1S
    ld a, [wNotes]
    cp 2
    jp c, .done
    RUN_VOICE wV3, PassB2F
    SECOND_VOICE wV4, PassB2S
    ld a, [wNotes]
    cp 3
    jp c, .done
    RUN_VOICE wV5, PassB3F
    SECOND_VOICE wV6, PassB3S
.done:
    ld a, 1
    ld [ROMB], a                ; bank 1 again: StepAll and the tables live there
    ret
