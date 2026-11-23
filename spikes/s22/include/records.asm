; S23: the record builder. A patch (an instrument) and a tonic with 1 to 3 signed semitone offsets become the case
; records the bake loads (43 bytes each, make_data.py's layout), in integers and the ROM's note table alone.
; The PC's model of every step is spikes/s22/records.py (`model_records`); records_check.py holds it to the float
; reference and build_check.py holds this code to the model.
;
; The steps for a voice of a note n (C1 = 0 .. C8 = 84):
;   inc  = the table's phase increment for (the voice's detune in cents, n)           -- the PC's own phase_inc
;   q    = (inc + 4 den) / (8 den), at least 1                                        -- the carrier on the 8,192-sample loop's grid
;   a detuned voice whose q equals the undetuned q is moved one step away (down for flat, up for sharp)
;   car  = q * 8 den,  mod = q * 8 num                                                -- both must fit 16 bits
; and for the record: hold = settle + 8,192 and total = hold + release, where settle is the longest attack + decay
; of any envelope rounded UP to 16 and release the longest release rounded UP to 16 (the block kernel's grid).
;
; Input (WRAM, set by the caller): wBPatch (voices 1 or 2; then each voice: num, den, index, detune cents (signed),
; amp envelope, index envelope; an envelope is attack, decay (16 bits each), sustain, release (16 bits)), wBTonic,
; wBNotes (1..3), wBOffs (signed). Output: wBRecs (wBNotes records) and wBErr (0 or an error code).
; A one-voice patch's second voice is copied from the first, as the record wants.
;
; The test mode (RunMode 8) waits for wBGo, builds, and sets wBDone.

DEF BROMB EQU $2000

DEF B_NOTES   EQU 85
DEF B_OK      EQU 0
DEF B_RANGE   EQU 1             ; a note off the table, a bad count, ratio or detune
DEF B_MOD     EQU 2             ; a modulator increment of 65,536 or more
DEF B_CAR     EQU 3             ; a carrier increment of 0 (a nudge below the first step) or 65,536 or more
DEF B_LENGTH  EQU 4             ; hold or total of 65,536 samples or more
DEF B_BANK    EQU 15

SECTION "BuilderRam", WRAM0
wBPatch::   ds 37
wBTonic::   ds 1
wBNotes::   ds 1
wBOffs::    ds 3
wBGo::      ds 1
wBDone::    ds 1
wBErr::     ds 1
wBRecs::    ds 129
wBN:        ds 1
wBK:        ds 1
wBNum:      ds 1
wBDen:      ds 1
wBIndex:    ds 1
wBCents:    ds 1
wBMaxAD:    ds 2
wBMaxRel:   ds 2
wBHold:     ds 2
wBTotal:    ds 2
wBOut:      ds 2
wBIn:       ds 2
wBQ:        ds 2
wBMod:      ds 2

SECTION "BuildMode", ROM0
; The test mode: wait for wBGo, build in the builder's bank, say so, wait again.
BuildMode:
    xor a
    ld [wBGo], a
    ld [wBDone], a
    ld [wBErr], a
.wait:
    ld a, [wBGo]
    or a
    jr z, .wait
    xor a
    ld [wBGo], a
    ld [wBDone], a
    ld a, B_BANK
    ld [BROMB], a
    call BuildRecords
    ld a, 1
    ld [BROMB], a
    ld a, 1
    ld [wBDone], a
    jr .wait

SECTION "Builder", ROMX, BANK[B_BANK]

BNoteTable:
    INCBIN "notes.bin"

BEnvAddrs:                      ; the four envelopes: amp and index of each voice
    dw wBPatch + 5, wBPatch + 12, wBPatch + 23, wBPatch + 30

BuildRecords:
    xor a
    ld [wBErr], a
    ld a, [wBNotes]
    or a
    jr z, .range
    cp 4
    jr nc, .range
    ld a, [wBPatch]
    cp 1
    jr z, .one
    cp 2
    jr nz, .range
    jr .voices
.one:                           ; the second voice is a copy of the first
    ld hl, wBPatch + 1
    ld de, wBPatch + 19
    ld b, 18
.copy:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .copy
.voices:
    call BLengths
    jr c, .fail
    ld a, LOW(wBRecs)
    ld [wBOut], a
    ld a, HIGH(wBRecs)
    ld [wBOut + 1], a
    xor a
    ld [wBK], a
.loop:
    call BNote
    jr c, .fail
    ld a, [wBK]
    inc a
    ld [wBK], a
    ld hl, wBNotes
    cp [hl]
    jr nz, .loop
    ret
.range:
    ld a, B_RANGE
.fail:
    ld [wBErr], a
    ret

; hold and total, by the grid rule. Carry set (A = the code) when either needs 16 bits more.
BLengths:
    xor a
    ld [wBMaxAD], a
    ld [wBMaxAD + 1], a
    ld [wBMaxRel], a
    ld [wBMaxRel + 1], a
    ld c, 0
.env:
    ld hl, BEnvAddrs
    ld b, 0
    add hl, bc
    add hl, bc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    push bc
    call BMaxEnv
    pop bc
    ret c
    inc c
    ld a, c
    cp 4
    jr nz, .env
    ld a, [wBMaxAD]
    ld l, a
    ld a, [wBMaxAD + 1]
    ld h, a
    call BCeil16
    ret c
    ld bc, 8192
    add hl, bc
    jr c, .over
    ld a, l
    ld [wBHold], a
    ld a, h
    ld [wBHold + 1], a
    ld a, [wBMaxRel]
    ld l, a
    ld a, [wBMaxRel + 1]
    ld h, a
    call BCeil16
    ret c
    ld a, [wBHold]
    ld c, a
    ld a, [wBHold + 1]
    ld b, a
    add hl, bc
    jr c, .over
    ld a, l
    ld [wBTotal], a
    ld a, h
    ld [wBTotal + 1], a
    or a
    ret
.over:
    ld a, B_LENGTH
    scf
    ret

; HL = HL rounded up to a multiple of 16; carry when it passes 65,535.
BCeil16:
    ld bc, 15
    add hl, bc
    jr c, BLengths.over
    ld a, l
    and $F0
    ld l, a
    or a
    ret

; HL = an envelope: the longest attack + decay and release so far take its.
BMaxEnv:
    ld a, [hl+]
    ld e, a
    ld a, [hl+]
    ld d, a
    ld a, [hl+]
    ld c, a
    ld a, [hl+]
    ld b, a
    inc hl                      ; the sustain
    push hl
    ld h, d
    ld l, e
    add hl, bc                  ; attack + decay
    jr nc, .sum
    pop hl
    ld a, B_LENGTH
    scf
    ret
.sum:
    ld a, [wBMaxAD]
    ld e, a
    ld a, [wBMaxAD + 1]
    ld d, a
    ld a, e
    sub l
    ld a, d
    sbc h                       ; carry: the old maximum is less
    jr nc, .keepAD
    ld a, l
    ld [wBMaxAD], a
    ld a, h
    ld [wBMaxAD + 1], a
.keepAD:
    pop hl
    ld a, [hl+]
    ld e, a
    ld a, [hl]
    ld d, a                     ; the release
    ld a, [wBMaxRel]
    ld l, a
    ld a, [wBMaxRel + 1]
    ld h, a
    ld a, l
    sub e
    ld a, h
    sbc d
    jr nc, .keepRel
    ld a, e
    ld [wBMaxRel], a
    ld a, d
    ld [wBMaxRel + 1], a
.keepRel:
    or a
    ret

; Note wBK of the chord: its record at wBOut. Carry set (A = the code) on a failure.
BNote:
    ld a, [wBK]
    ld e, a
    ld d, 0
    ld hl, wBOffs
    add hl, de
    ld a, [hl]
    ld c, a
    ld b, 0
    bit 7, c
    jr z, .pos
    ld b, $FF
.pos:
    ld a, [wBTonic]
    ld l, a
    ld h, 0
    add hl, bc
    ld a, h
    or a
    jr nz, .range
    ld a, l
    cp B_NOTES
    jr nc, .range
    ld [wBN], a
    ld a, [wBOut]
    ld l, a
    ld a, [wBOut + 1]
    ld h, a
    ld a, [wBPatch]
    ld [hl+], a
    ld a, [wBTotal]
    ld [hl+], a
    ld a, [wBTotal + 1]
    ld [hl+], a
    ld a, [wBHold]
    ld [hl+], a
    ld a, [wBHold + 1]
    ld [hl+], a
    ld a, l
    ld [wBOut], a
    ld a, h
    ld [wBOut + 1], a
    ld hl, wBPatch + 1
    call BVoice
    ret c
    ld hl, wBPatch + 19
    jp BVoice
.range:
    ld a, B_RANGE
    scf
    ret

; HL = a voice's patch bytes: its car, mod, index and two envelopes at wBOut.
BVoice:
    ld a, [hl+]
    ld [wBNum], a
    ld a, [hl+]
    ld [wBDen], a
    ld a, [hl+]
    ld [wBIndex], a
    ld a, [hl+]
    ld [wBCents], a
    ld a, l
    ld [wBIn], a
    ld a, h
    ld [wBIn + 1], a
    ld a, [wBDen]
    or a
    jp z, .range
    cp 16
    jp nc, .range
    ld a, [wBNum]
    or a
    jp z, .range
    cp 32
    jp nc, .range
    ld a, [wBCents]
    add 12
    cp 25
    jp nc, .range
    call BSteps
    ld a, l
    ld [wBQ], a
    ld a, h
    ld [wBQ + 1], a
    ld a, [wBCents]
    or a
    jr z, .grid
    ld a, 12
    call BSteps                 ; the undetuned q
    ld a, [wBQ]
    cp l
    jr nz, .grid
    ld a, [wBQ + 1]
    cp h
    jr nz, .grid
    ld a, [wBCents]             ; the pair would merge: move the detuned voice one step off
    bit 7, a
    jr nz, .flat
    ld hl, wBQ
    inc [hl]
    jr nz, .grid
    inc hl
    inc [hl]
    jr .grid
.flat:
    ld a, [wBQ]
    sub 1
    ld [wBQ], a
    ld a, [wBQ + 1]
    sbc 0
    ld [wBQ + 1], a
    ld hl, wBQ + 1
    ld a, [wBQ]
    or [hl]
    jr nz, .grid
    ld a, B_CAR
    scf
    ret
.grid:
    ld a, [wBQ]
    ld l, a
    ld a, [wBQ + 1]
    ld h, a
    ld a, [wBNum]
    ld c, a
    call BMul8
    jr nc, .modOk
    ld a, B_MOD
    ret
.modOk:
    ld a, l
    ld [wBMod], a
    ld a, h
    ld [wBMod + 1], a
    ld a, [wBQ]
    ld l, a
    ld a, [wBQ + 1]
    ld h, a
    ld a, [wBDen]
    ld c, a
    call BMul8
    jr nc, .carOk
    ld a, B_CAR
    ret
.carOk:
    ld a, [wBOut]
    ld e, a
    ld a, [wBOut + 1]
    ld d, a
    ld a, l
    ld [de], a
    inc de
    ld a, h
    ld [de], a
    inc de
    ld a, [wBMod]
    ld [de], a
    inc de
    ld a, [wBMod + 1]
    ld [de], a
    inc de
    ld a, [wBIndex]
    ld [de], a
    inc de
    ld a, [wBIn]
    ld l, a
    ld a, [wBIn + 1]
    ld h, a
    ld b, 14
.env:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .env
    ld a, e
    ld [wBOut], a
    ld a, d
    ld [wBOut + 1], a
    or a
    ret
.range:
    ld a, B_RANGE
    scf
    ret

; A = a detune row (cents + 12): HL = (table[row][wBN] + 4 den) / (8 den), at least 1.
BSteps:
    ld hl, 0
    ld de, B_NOTES
    or a
    jr z, .row
.mul:
    add hl, de
    dec a
    jr nz, .mul
.row:
    ld a, [wBN]
    ld e, a
    ld d, 0
    add hl, de
    add hl, hl
    ld de, BNoteTable
    add hl, de
    ld a, [hl+]
    ld e, a
    ld d, [hl]
    ld a, [wBDen]
    add a
    add a
    ld l, a
    ld h, 0
    add hl, de                  ; inc + 4 den
    ld a, [wBDen]
    add a
    add a
    add a
    ld c, a                     ; 8 den (at most 120, so the remainder shifts without overflow)
    call BDiv
    ld a, h
    or l
    ret nz
    inc l
    ret

; HL = HL / C (C at most 127); A is the remainder.
BDiv:
    xor a
    ld b, 16
.bit:
    add hl, hl
    rla
    cp c
    jr c, .low
    sub c
    inc l
.low:
    dec b
    jr nz, .bit
    ret

; HL = HL * C * 8; carry set when that passes 65,535 (HL * C stays under 8,192 until the last shift).
BMul8:
    ld d, h
    ld e, l
    ld hl, 0
    ld b, 8
.bit:
    add hl, hl
    rlc c
    jr nc, .skip
    add hl, de
.skip:
    ld a, h
    cp $20
    jr nc, .over
    dec b
    jr nz, .bit
    add hl, hl
    add hl, hl
    add hl, hl
    or a
    ret
.over:
    scf
    ret
