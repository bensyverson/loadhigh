; S18: render one FM voice with ADSR into a WRAM buffer, in the wave voice's
; 4-bit levels, and stop so the tool can read the buffer back.
;
; The specification is scripts/fm_instruments.py ▸ render and quantize; this is
; the same integer math, so at one envelope step a sample (Ctrl = 1) the buffer
; must be byte-identical to quantize(render(...)) packed two levels a byte.
;
; Two sines a voice: a carrier whose phase the modulator pushes, both looked up
; in a 256-entry signed table, each phase a 16-bit accumulator. Every product
; is a quarter-square table:
;   a*b = (a+b)^2/4 - (a-b)^2/4, exact when both terms are floored and a, b
;   have the same parity, which they always do; a sum of two 16-bit floors
;   subtracted modulo 65536 is the product modulo 65536, which is what a phase
;   add needs.
;
; The envelope keeps the model's exact floor(M*n/D) by carrying the remainder:
; a step adds r, wraps by D and adds p, so the level is floor(M*n/D) at every n
; when Ctrl is 1 (make_data.py asserts the identities).
;
; The state is addressed absolutely, one label a field, and every routine is a
; macro instantiated per voice and envelope: the SM83 has no (HL+d) addressing,
; so absolute labels are both the simplest and the cheapest way to reach a
; field.
;
; Set before the run with `gbcli run --patch`:
;   RunCase  0 pad C3, 1 pad C4, 2 lead C4 (spikes/s18/make_data.py)
;   RunCtrl  1, 8 or 16: samples between envelope steps (1 is the exact model)

SECTION "Vectors", ROM0[$0000]
    ds $50, $FF

SECTION "Header", ROM0[$0100]
    nop
    jp Start
    ds $0150 - @, 0

SECTION "Sine", ROM0[$3E00], ALIGN[8]
SineTable::
    INCBIN "sine.bin"
DEF HIGH_SINE EQU $3E        ; the table is pinned at $3E00, so its high byte is a literal

SECTION "Square", ROM0
SquareTable::                  ; T[-638..-1]
    INCBIN "square-neg.bin"
Square0::                      ; T[0..637]
    INCBIN "square-pos.bin"

SECTION "Cases", ROM0
CasesData::
    INCBIN "cases.bin"

SECTION "Config", ROM0
RunCase::
    db 0
RunCtrl::
    db 1
RunTrace::
    db 0                       ; 1: also records each sample's sum, amp and idx2

; ---------------------------------------------------------------------------
; State. A voice's 45 bytes: the two phase accumulators, the steps, the
; modulator's index and the two derived levels, then two 17-byte envelopes.

DEF V_CP    EQU 0              ; carrier phase
DEF V_MP    EQU 2              ; modulator phase
DEF V_CAR   EQU 4              ; carrier step
DEF V_MOD   EQU 6              ; modulator step
DEF V_IDX   EQU 8              ; the modulator's index, 0..255
DEF V_IDX2  EQU 9              ; (index * level) >> 8, doubled: 0..438, a word
DEF V_AMP   EQU 11             ; (level * level) >> 8: 0..253
DEF V_AMPEN EQU 12
DEF V_IDXEN EQU 31
DEF V_SIZE  EQU 50

DEF E_PHASE EQU 0              ; 0 attack, 1 decay, 2 sustain, 3 release, 4 done
DEF E_LEFT  EQU 1              ; samples left in the phase
DEF E_V     EQU 3              ; the level, 0..255
DEF E_ACC   EQU 4              ; the remainder of M*n mod D
DEF E_P     EQU 6              ; floor(M * ctrl / D)
DEF E_R     EQU 8              ; (M * ctrl) mod D
DEF E_D     EQU 10             ; the phase's length
DEF E_ATK   EQU 12
DEF E_DEC   EQU 14
DEF E_REL   EQU 16
DEF E_SUS   EQU 18

SECTION "Vars", WRAM0[$C000]
wCase:       ds 1
wCtrl:       ds 1
wVoices:     ds 1
wTotal:      ds 2
wHold:       ds 2
wN:          ds 2
wPend:       ds 1              ; the high nibble waiting for its byte, or $FF
wSum:        ds 2
wBufPtr:     ds 2
wRec:        ds 2              ; the case record being read
wMulA:       ds 2              ; the quarter-square product's operands
wMulB:       ds 2
wDivD:       ds 2
wCnt:        ds 1
wV:          ds V_SIZE
wV2:         ds V_SIZE

SECTION "Buffer", WRAM0[$C080]
wBuf::

SECTION "Trace", WRAM0[$CF00]
wTrace::                       ; RunTrace: 8 bytes a sample: sum, amp, idx2, level

SECTION "Start", ROM0

MACRO REC_PTR
    ld a, [wRec]
    ld l, a
    ld a, [wRec+1]
    ld h, a
ENDM

; A = the next byte of the record at wRec, which advances; clobbers HL and C.
MACRO GETB
    REC_PTR
    ld a, [hl]
    inc hl
    ld c, a
    ld a, l
    ld [wRec], a
    ld a, h
    ld [wRec+1], a
    ld a, c
ENDM

; HL = wMulA * wMulB, a 16-bit product; the operands are a signed 16-bit and
; an unsigned 0..638, the range the modulations and the envelope levels need.
MulQS:
    ld a, [wMulA]
    ld l, a
    ld a, [wMulA+1]
    ld h, a
    push hl                    ; a
    ld a, [wMulB]
    ld e, a
    ld a, [wMulB+1]
    ld d, a
    add hl, de                 ; a + b
    call SquareAt              ; DE = T[a+b]
    push de
    pop hl                     ; HL = T[a+b]
    pop de                     ; DE = a
    ld a, [wMulB]
    ld c, a
    ld a, e
    sub a, c
    ld e, a
    ld a, [wMulB+1]
    ld c, a
    ld a, d
    sbc a, c
    ld d, a                    ; DE = a - b
    push hl
    push de
    pop hl
    call SquareAt              ; DE = T[a-b]
    pop hl                     ; HL = T[a+b]
    ld a, l
    sub a, e
    ld l, a
    ld a, h
    sbc a, d
    ld h, a
    ret

; HL = T[HL], a signed 16-bit index in -638..637. DE is clobbered.
SquareAt:
    add hl, hl
    ld de, Square0
    add hl, de
    ld e, [hl]
    inc hl
    ld d, [hl]
    ret

; HL = N / D and DE = N mod D, for N in HL and D in DE.
Div16:
    ld a, e
    ld [wDivD], a
    ld a, d
    ld [wDivD+1], a
    ld de, 0
    ld a, 16
    ld [wCnt], a
.loop:
    add hl, hl
    rl e
    rl d
    ld a, [wDivD]
    ld c, a
    ld a, e
    sub a, c
    ld c, a
    ld a, [wDivD+1]
    ld b, a
    ld a, d
    sbc a, b
    ld b, a
    jr c, .less
    ld e, c
    ld d, b
    set 0, l
.less:
    ld a, [wCnt]
    dec a
    ld [wCnt], a
    jr nz, .loop
    ret

; HL = A * ctrl.
MulCtrlA:
    ld c, a
    ld a, [wCtrl]
    ld b, a
    ld hl, 0
.loop:
    ld a, l
    add a, c
    ld l, a
    ld a, h
    adc a, 0
    ld h, a
    dec b
    jr nz, .loop
    ret

; HL = p and DE = r for N in HL and D in DE, stored into an envelope's state.
MACRO STORE_PHASE
    call Div16
    ld a, l
    ld [\1+E_P], a
    ld a, h
    ld [\1+E_P+1], a
    ld a, e
    ld [\1+E_R], a
    ld a, d
    ld [\1+E_R+1], a
ENDM

; The envelope at \1: the level rises from 0 to 255 over its attack.
MACRO SETUP_ATTACK
    ld a, 255
    call MulCtrlA              ; HL = 255 * ctrl
    ld a, [\1+E_ATK]
    ld e, a
    ld a, [\1+E_ATK+1]
    ld d, a
    STORE_PHASE \1
    ld a, [\1+E_ATK]
    ld [\1+E_D], a
    ld [\1+E_LEFT], a
    ld a, [\1+E_ATK+1]
    ld [\1+E_D+1], a
    ld [\1+E_LEFT+1], a
    xor a
    ld [\1+E_ACC], a
    ld [\1+E_ACC+1], a
    ld [\1+E_V], a
    ld [\1+E_PHASE], a
ENDM

; The envelope at \1 enters its decay: the level starts at 255 and falls by
; (255 - sustain) over the decay's length.
MACRO SETUP_DECAY
    ld a, [\1+E_SUS]
    ld c, a
    ld a, 255
    sub a, c
    call MulCtrlA              ; HL = (255 - sustain) * ctrl
    ld a, [\1+E_DEC]
    ld e, a
    ld a, [\1+E_DEC+1]
    ld d, a
    STORE_PHASE \1
    ld a, [\1+E_DEC]
    ld [\1+E_D], a
    ld [\1+E_LEFT], a
    ld a, [\1+E_DEC+1]
    ld [\1+E_D+1], a
    ld [\1+E_LEFT+1], a
    xor a
    ld [\1+E_ACC], a
    ld [\1+E_ACC+1], a
    ld a, 255
    ld [\1+E_V], a
    ld a, 1
    ld [\1+E_PHASE], a
ENDM

; The envelope at \1 enters its release: the level falls from where it is to 0
; over the release's length, so the remainder starts at D-1 (see RAMP).
MACRO SETUP_RELEASE
    ld a, [\1+E_V]
    call MulCtrlA              ; HL = level * ctrl
    ld a, [\1+E_REL]
    ld e, a
    ld a, [\1+E_REL+1]
    ld d, a
    STORE_PHASE \1
    ld a, [\1+E_REL]
    ld [\1+E_D], a
    ld [\1+E_LEFT], a
    ld a, [\1+E_REL+1]
    ld [\1+E_D+1], a
    ld [\1+E_LEFT+1], a
    ld a, [\1+E_REL]
    sub a, 1
    ld [\1+E_ACC], a
    ld a, [\1+E_REL+1]
    sbc a, 0
    ld [\1+E_ACC+1], a
    ld a, 3
    ld [\1+E_PHASE], a
ENDM

; One step of the envelope's ramp: acc += r; if acc >= D: acc -= D and the
; level moves one more; the level moves p either way (down in a release).
MACRO RAMP
    ld a, [\1+E_ACC]
    ld c, a
    ld a, [\1+E_ACC+1]
    ld b, a
    ld a, [\1+E_R]
    add a, c
    ld c, a
    ld a, [\1+E_R+1]
    adc a, b
    ld b, a
    ld a, c
    ld [\1+E_ACC], a
    ld a, b
    ld [\1+E_ACC+1], a
    ld a, [\1+E_D]
    ld e, a
    ld a, [\1+E_D+1]
    ld d, a
    ld a, c
    sub a, e
    ld a, b
    sbc a, d
    jr c, .nowrap\@
    ld a, c
    sub a, e
    ld c, a
    ld a, b
    sbc a, d
    ld b, a
    ld a, c
    ld [\1+E_ACC], a
    ld a, b
    ld [\1+E_ACC+1], a
    ld a, [\1+E_P]
    inc a
    jr .apply\@
.nowrap\@:
    ld a, [\1+E_P]
.apply\@:
    ld c, a
    ld a, [\1+E_PHASE]
    cp 1
    jr z, .down\@
    cp 3
    jr z, .down\@
    ld a, [\1+E_V]
    add a, c
    ld [\1+E_V], a
    jr .out\@
.down\@:
    ld a, [\1+E_V]
    sub a, c
    ld [\1+E_V], a
.out\@:
ENDM

; left -= ctrl, with carry set when the phase has run out (inline).
MACRO LEFT_SUB
    ld a, [\1+E_LEFT]
    ld c, a
    ld a, [\1+E_LEFT+1]
    ld b, a
    ld a, [wCtrl]
    ld e, a
    ld d, 0
    ld a, c
    sub a, e
    ld c, a
    ld a, b
    sbc a, d
    ld b, a
    ld a, c
    ld [\1+E_LEFT], a
    ld a, b
    ld [\1+E_LEFT+1], a
    and $80
    jr nz, .ended\@
    ld a, b
    or c
    jr nz, .more\@
.ended\@:
    scf
    jr .out\@
.more\@:
    or a
.out\@:
ENDM

; One envelope step at \1: the ramp, then the phase's transitions.
MACRO ENV_STEP
    ld a, [\1+E_PHASE]
    cp 2
    jp z, .out\@
    cp 3
    jp z, .release\@
    cp 4
    jp z, .out\@
    RAMP \1
    LEFT_SUB \1
    jp nc, .out\@
    ld a, [\1+E_PHASE]
    or a
    jp nz, .toSustain\@
    SETUP_DECAY \1
    jp .out\@
.toSustain\@:
    ld a, 2
    ld [\1+E_PHASE], a
    ld a, [\1+E_SUS]
    ld [\1+E_V], a
    jp .out\@
.release\@:
    RAMP \1
    LEFT_SUB \1
    jp nc, .out\@
    ld a, 4
    ld [\1+E_PHASE], a
    xor a
    ld [\1+E_V], a
.out\@:
ENDM

; Step the voice at \1's amplitude envelope, then amp = (level * level) >> 8.
MACRO STEP_AMP
    ENV_STEP \1+V_AMPEN
    ld a, [\1+V_AMPEN+E_V]
    ld [wMulA], a
    ld [wMulB], a
    xor a
    ld [wMulA+1], a
    ld [wMulB+1], a
    call MulQS
    ld a, h
    ld [\1+V_AMP], a
ENDM

; Step the voice at \1's index envelope, then
; idx2 = ((index * level) >> 8) * 2.
MACRO STEP_IDX
    ENV_STEP \1+V_IDXEN
    ld a, [\1+V_IDX]
    ld [wMulA], a
    ld a, [\1+V_IDXEN+E_V]
    ld [wMulB], a
    xor a
    ld [wMulA+1], a
    ld [wMulB+1], a
    call MulQS
    ld a, h
    ld l, a
    ld h, 0
    add hl, hl                 ; doubled, 0..438: a word
    ld a, l
    ld [\1+V_IDX2], a
    ld a, h
    ld [\1+V_IDX2+1], a
ENDM

; Renders one sample of the voice at \1 into wSum.
MACRO VOICE_SAMPLE
    ; m = Sine[hi(mp)]
    ld a, [\1+V_MP+1]
    ld l, a
    ld h, HIGH_SINE
    ld a, [hl]
    ld [wMulA], a
    add a, a
    sbc a, a
    ld [wMulA+1], a
    ld a, [\1+V_IDX2]
    ld [wMulB], a
    ld a, [\1+V_IDX2+1]
    ld [wMulB+1], a
    call MulQS                 ; HL = m * idx2
    ; the high byte of the carrier's modulated phase
    ld a, [\1+V_CP]
    add a, l
    ld a, [\1+V_CP+1]
    adc a, h
    ld l, a
    ld h, HIGH_SINE
    ld a, [hl]                 ; the carrier's value, signed
    ld [wMulA], a
    add a, a
    sbc a, a
    ld [wMulA+1], a
    ld a, [\1+V_AMP]
    ld [wMulB], a
    xor a
    ld [wMulB+1], a
    call MulQS                 ; HL = value * amp
    ld a, h                    ; the arithmetic >> 8
    ld l, a
    add a, a
    sbc a, a
    ld h, a
    ld a, [wSum]
    add a, l
    ld [wSum], a
    ld a, [wSum+1]
    adc a, h
    ld [wSum+1], a
    ; cp += car
    ld a, [\1+V_CP]
    ld c, a
    ld a, [\1+V_CAR]
    add a, c
    ld [\1+V_CP], a
    ld a, [\1+V_CP+1]
    ld c, a
    ld a, [\1+V_CAR+1]
    adc a, c
    ld [\1+V_CP+1], a
    ; mp += mod
    ld a, [\1+V_MP]
    ld c, a
    ld a, [\1+V_MOD]
    add a, c
    ld [\1+V_MP], a
    ld a, [\1+V_MP+1]
    ld c, a
    ld a, [\1+V_MOD+1]
    adc a, c
    ld [\1+V_MP+1], a
ENDM

; The envelope at \1 goes to its release if it has not got there already.
MACRO RELEASE_ENV
    ld a, [\1+E_PHASE]
    cp 3
    jr nc, .skip\@
    SETUP_RELEASE \1
.skip\@:
ENDM

; The envelope record in wRec into the state at \1, which starts its attack.
MACRO LOAD_ENV
    GETB
    ld [\1+E_ATK], a
    GETB
    ld [\1+E_ATK+1], a
    GETB
    ld [\1+E_DEC], a
    GETB
    ld [\1+E_DEC+1], a
    GETB
    ld [\1+E_SUS], a
    GETB
    ld [\1+E_REL], a
    GETB
    ld [\1+E_REL+1], a
    SETUP_ATTACK \1
ENDM

; The voice record in wRec into the state at \1.
MACRO LOAD_VOICE
    xor a
    ld [\1+V_CP], a
    ld [\1+V_CP+1], a
    ld [\1+V_MP], a
    ld [\1+V_MP+1], a
    ld [\1+V_IDX2], a
    ld [\1+V_IDX2+1], a
    ld [\1+V_AMP], a
    GETB
    ld [\1+V_CAR], a
    GETB
    ld [\1+V_CAR+1], a
    GETB
    ld [\1+V_MOD], a
    GETB
    ld [\1+V_MOD+1], a
    GETB
    ld [\1+V_IDX], a
    LOAD_ENV \1+V_AMPEN
    LOAD_ENV \1+V_IDXEN
ENDM

RenderSample:
    xor a
    ld [wSum], a
    ld [wSum+1], a
    VOICE_SAMPLE wV
    ld a, [wVoices]
    cp 2
    jp c, .one
    VOICE_SAMPLE wV2
    ld a, [wSum]
    ld l, a
    ld a, [wSum+1]
    ld h, a
    sra h
    rr l
    jr .quant
.one:
    ld a, [wSum]
    ld l, a
    ld a, [wSum+1]
    ld h, a
.quant:
    ; (v + 136) >> 4, clamped to 15, on the signed 16-bit sum: an 8-bit add
    ; would take a negative v for a large unsigned one and set a false carry
    ld de, 136
    add hl, de
    ld a, h
    or a
    jr nz, .full
    ld a, l
    swap a
    and $0F
    jr .pack
.full:
    ld a, 15
.pack:
    ld c, a
    ld a, [wPend]
    cp $FF
    jr nz, .low
    ld a, c
    swap a
    ld [wPend], a
    ret
.low:
    or c
    ld l, a
    ld a, [wBufPtr]
    ld e, a
    ld a, [wBufPtr+1]
    ld d, a
    ld a, l
    ld [de], a
    inc de
    ld a, e
    ld [wBufPtr], a
    ld a, d
    ld [wBufPtr+1], a
    ld a, $FF
    ld [wPend], a
    ret

; Records the last sample's sum, amp, idx2 and level for RunTrace.
TraceSample:
    ld a, [wN]
    cp 32
    ret nc
    add a, a
    add a, a
    add a, a                   ; 8 bytes a sample
    ld l, a
    ld h, HIGH(wTrace)
    ld a, [wSum]
    ld [hl+], a
    ld a, [wSum+1]
    ld [hl+], a
    ld a, [wV+V_AMP]
    ld [hl+], a
    ld a, [wV+V_IDX2]
    ld [hl+], a
    ld a, [wV+V_IDX2+1]
    ld [hl+], a
    ld a, [wPend]
    ld [hl+], a
    xor a
    ld [hl+], a
    ld [hl+], a
    ret

StepAll:
    STEP_AMP wV
    STEP_IDX wV
    ld a, [wVoices]
    cp 2
    ret c
    STEP_AMP wV2
    STEP_IDX wV2
    ret

ReleaseAll:
    RELEASE_ENV wV+V_AMPEN
    RELEASE_ENV wV+V_IDXEN
    ld a, [wVoices]
    cp 2
    ret c
    RELEASE_ENV wV2+V_AMPEN
    RELEASE_ENV wV2+V_IDXEN
    ret

LoadCase:
    ld a, [wCase]
    add a, a
    ld e, a
    ld d, 0
    ld hl, CaseTable
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    ld a, l
    ld [wRec], a
    ld a, h
    ld [wRec+1], a
    GETB
    ld [wVoices], a
    GETB
    ld [wTotal], a
    GETB
    ld [wTotal+1], a
    GETB
    ld [wHold], a
    GETB
    ld [wHold+1], a
    LOAD_VOICE wV
    ld a, [wVoices]
    cp 2
    ret c
    LOAD_VOICE wV2
    ret

CaseTable:
    dw CasesData, CasesData + 43, CasesData + 86

RenderAll:
    xor a
    ld [wN], a
    ld [wN+1], a
    ld a, $FF
    ld [wPend], a
RenderLoop:
BlockTop:
    ld a, [wN]
    ld l, a
    ld a, [wN+1]
    ld h, a
    ld a, [wHold]
    cp l
    jr nz, .noRel
    ld a, [wHold+1]
    cp h
    jr nz, .noRel
    call ReleaseAll
.noRel:
    call RenderSample
    ld a, [RunTrace]
    or a
    jr z, .noTrace
    call TraceSample
.noTrace:
    ld a, [wN]
    inc a
    ld [wN], a
    jr nz, .noCarry
    ld a, [wN+1]
    inc a
    ld [wN+1], a
.noCarry:
    ld a, [wN]
    ld l, a
    ld a, [wN+1]
    ld h, a
    ld a, [wTotal]
    cp l
    jr nz, .more
    ld a, [wTotal+1]
    cp h
    ret z
.more:
    ld a, [wCtrl]
    dec a
    ld b, a
    ld a, [wN]
    and b
    jp nz, RenderLoop
    call StepAll
    jp RenderLoop

Start:
    di
    ld sp, $E000
    ld a, [RunCase]
    ld [wCase], a
    ld a, [RunCtrl]
    ld [wCtrl], a
    ld hl, wBuf
    ld a, l
    ld [wBufPtr], a
    ld a, h
    ld [wBufPtr+1], a
    call LoadCase
    ld a, [wCtrl]
    or a
    jp z, Done                 ; Ctrl 0 loads the case and renders nothing
    call RenderAll
Done:
    jr Done
