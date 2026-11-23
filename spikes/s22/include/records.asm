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
; wBNotes (1..3), wBOffs (signed). Output: wBRecs (three records: the wBNotes built ones, then copies of the first, which the
; bake loads and silences) and wBErr (0 or an error code).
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
DEF RECORD_BYTES EQU 43

SECTION "BuilderRam", WRAM0
wBPatch::   ds 37
wBTonic::   ds 1
wBNotes::   ds 1
wBOffs::    ds 3
wBPreview:: ds 1                ; 1: the audition's timbre preview: attack, decay and release cut to 16 samples, sustain 255 (after the contour reads the envelopes)
wBSlice::   ds 2                ; the loop slice in samples: 256, 512 .. 8192 (the note's phase steps repeat every slice)
wBShift:    ds 1                ; log2 of the steps' grid: 3 for 8,192 .. 8 for 256
wBLimit:    ds 1                ; the high byte a product before its shift must stay under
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
wBSave:     ds 37               ; the patch as the UI had it: the builder edits wBPatch in place (a one-voice copy, the preview's envelopes)
wContour::  ds 128              ; the placeholder envelope: NR32 for each 128 samples (see BuildContour)
wCa:        ds 1
wCd:        ds 1
wCr:        ds 1
wCs:        ds 1
wCg:        ds 1
wCad:       ds 1
wCRa:       ds 2
wCRd:       ds 2
wCRr:       ds 2
wCi:        ds 1
wCL:        ds 2

SECTION "BuilderModes", ROMX, BANK[B_BANK]
; The test mode (RunMode 8): wait for wBGo, build in this bank, say so, wait again. (These modes sit in the builder's bank, behind
; the trampolines in UiStubs, to spare ROM0.)
BuildMode:
    xor a
    ld [wBGo], a
    ld [wBDone], a
    ld [wBErr], a
    ld [wBPreview], a
.wait:
    ld a, [wBGo]
    or a
    jr z, .wait
    xor a
    ld [wBGo], a
    ld [wBDone], a
    call BuildRecords
    ld a, 1
    ld [wBDone], a
    jr .wait

; Mode 9: build, then bake what was built (EnterBake with wBakeSrc 1). Run it with RunPeak 0: a built chord's peak is measured.
BakeBuiltMode:
    xor a
    ld [wBGo], a
    ld [wBDone], a
    ld [wBErr], a
    ld [wBPreview], a
.wait:
    ld a, [wBGo]
    or a
    jr z, .wait
    xor a
    ld [wBGo], a
    call BuildRecords
    ld a, [wBErr]
    or a
    jr nz, .fail
    ld a, 1
    ld [wBakeSrc], a
    ld hl, EnterBake
    jp ToBank1
.fail:
    ld a, 1
    ld [wBDone], a
    jr .wait

; Copies the 37 bytes of a patch, HL to DE.
BCopyPatch:
    ld b, 37
.byte:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .byte
    ret

; A = 10 (the audition) or 12 (the full bake and play) in B: build for it, bake, and let the mode's flow play it.
UiRun:
    ld a, b
    ld [wMode], a
    xor a
    ld [wBakeDone], a           ; each run is a fresh bake
    ld [wCancelled], a
    ld a, [wMode]
    cp 10
    ld hl, 256
    ld a, 1
    jr z, .set
    ld hl, 8192
    xor a
.set:
    ld [wBPreview], a
    ld a, l
    ld [wBSlice], a
    ld a, h
    ld [wBSlice + 1], a
    ld hl, wBPatch              ; the builder edits the patch it is given: the user's survives in wBSave
    ld de, wBSave
    call BCopyPatch
    call BuildRecords
    ld hl, wBSave
    ld de, wBPatch
    call BCopyPatch
    ld a, [wBErr]
    ld [wUiErr], a
    or a
    jp nz, UiResume
    ld a, 1
    ld [wBakeSrc], a
    ld hl, EnterBake
    jp ToBank1

; The built chord's slot: its length (16 + total / 2), the bar's step (total / 8), a hash, and the packed header
; (LDP1, the loop's start, slice, total, the rate; the root's millihertz are not used by the player and stay 0).
BuiltGeometry:
    ld a, [wBTotal]
    ld l, a
    ld a, [wBTotal + 1]
    ld h, a
    srl h
    rr l
    ld de, PAYLOAD
    add hl, de
    ld a, l
    ld [wElen], a
    ld a, h
    ld [wElen + 1], a
    ld a, [wBTotal]
    ld l, a
    ld a, [wBTotal + 1]
    ld h, a
    srl h
    rr l
    srl h
    rr l
    srl h
    rr l
    ld a, l
    ld [wBarStep], a
    ld a, h
    ld [wBarStep + 1], a
    ld a, 1
    ld [wBakeHash], a
    xor a
    ld [wBakeHash + 1], a
    ld hl, wHdrBuf
    ld a, $4C                  ; L
    ld [hl+], a
    ld a, $44                  ; D
    ld [hl+], a
    ld a, $50                  ; P
    ld [hl+], a
    ld a, $31                  ; 1
    ld [hl+], a
    ld a, [wBHold]
    ld c, a
    ld a, [wBHold + 1]
    ld b, a
    ld a, [wBSlice]
    ld e, a
    ld a, [wBSlice + 1]
    ld d, a
    ld a, c
    sub e
    ld [hl+], a                 ; the loop's start: hold - slice
    ld a, b
    sbc d
    ld [hl+], a
    ld a, e
    ld [hl+], a
    ld a, d
    ld [hl+], a
    ld a, [wBTotal]
    ld [hl+], a
    ld a, [wBTotal + 1]
    ld [hl+], a
    ld a, LOW(8192)
    ld [hl+], a
    ld a, HIGH(8192)
    ld [hl+], a
    xor a
    ld [hl+], a
    ld [hl+], a
    ld [hl+], a
    ld [hl], a
    ld a, LOW(wHdrBuf)
    ld [wHdrPtr], a
    ld a, HIGH(wHdrBuf)
    ld [wHdrPtr + 1], a
    ret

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
    call BSliceSetup
    jr c, .range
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
    call BuildContour           ; reads the real envelopes; the preview then cuts them before the lengths are taken
    ld a, [wBPreview]
    or a
    call nz, BSettle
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
.pad:                           ; the bake loads three records whatever the note count: the unused ones repeat the first
    ld a, [wBK]
    cp 3
    ret nc
    ld hl, wBRecs
    ld a, [wBOut]
    ld e, a
    ld a, [wBOut + 1]
    ld d, a
    ld b, RECORD_BYTES
.dup:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .dup
    ld a, e
    ld [wBOut], a
    ld a, d
    ld [wBOut + 1], a
    ld a, [wBK]
    inc a
    ld [wBK], a
    jr .pad
.range:
    ld a, B_RANGE
.fail:
    ld [wBErr], a
    ret

; The preview's sample is the patch at full level: cut each envelope's attack, decay and release to 16 samples and hold
; its sustain at 255.
BSettle:
    ld c, 0
.env:
    ld hl, BEnvAddrs
    ld b, 0
    add hl, bc
    add hl, bc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    ld a, 16
    ld [hl+], a
    xor a
    ld [hl+], a                 ; attack
    ld a, 16
    ld [hl+], a
    xor a
    ld [hl+], a                 ; decay
    ld a, 255                   ; held at full: the bake scales by the sample's own peak, so a low sustain would leave the loop flat
    ld [hl], a
    inc hl
    ld a, 16
    ld [hl+], a
    xor a
    ld [hl], a                  ; release
    inc c
    ld a, c
    cp 4
    jr nz, .env
    ret

; The shift and limit for wBSlice: carry when it is not a power of two from 256 to 8,192.
BSliceSetup:
    ld a, [wBSlice]
    ld l, a
    ld a, [wBSlice + 1]
    ld h, a
    or l
    jr z, .bad
    ld c, 0
.shift:
    inc c
    add hl, hl
    jr nc, .shift
    ld a, h
    or l
    jr nz, .bad                 ; a bit was left behind: not a power of two
    ld a, c
    cp 3
    jr c, .bad
    cp 9
    jr nc, .bad
    ld [wBShift], a
    ld a, 8
    sub c
    ld b, a
    ld a, 1
    inc b
    jr .more
.limit:
    sla a
.more:
    dec b
    jr nz, .limit
    ld [wBLimit], a
    or a
    ret
.bad:
    scf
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
    ld a, [wBSlice]
    ld c, a
    ld a, [wBSlice + 1]
    ld b, a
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

; A = a detune row (cents + 12): HL = (table[row][wBN] + den/2 grid) / (grid den), at least 1, as a shift and a divide.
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
    ld a, [wBShift]
    dec a
    ld b, a
    ld a, [wBDen]
    ld l, a
    ld h, 0
.half:
    add hl, hl
    dec b
    jr nz, .half                ; den << (shift - 1): half a grid step of den
    add hl, de                  ; inc + half
    ld a, [wBShift]
    ld b, a
.down:
    srl h
    rr l
    dec b
    jr nz, .down
    ld a, [wBDen]
    ld c, a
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

; HL = HL * C << wBShift; carry set when that passes 65,535 (HL * C stays under 65,536 >> shift until the last shift).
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
    ld a, [wBLimit]
    cp h
    jr z, .over
    jr c, .over
    dec b
    jr nz, .bit
    ld a, [wBShift]
    ld b, a
.up:
    add hl, hl
    dec b
    jr nz, .up
    or a
    ret
.over:
    scf
    ret

; The audition's placeholder envelope (records.py has the model): wContour[i], i = 0..127, is the wave volume (NR32) for
; samples 128 i on, stepped through the first voice's amp ADSR. Each segment has a fixed 8.8 rate, so a level is an
; accumulator: attack adds, decay subtracts from 255.0, the sustain holds for 16 steps after the decay, release subtracts
; down to 0. The code is the level squared (as the render does) against 182, 90 and 32 for 100%, 50% and 25%; else mute.

; HL = samples: A = clamp((HL + 127) >> 7, 1, 127).
CSteps:
    ld bc, 127
    add hl, bc
    jr c, .max
    add hl, hl
    jr c, .max
    ld a, h
    or a
    jr nz, .some
    ld a, 1
.some:
    cp 128
    ret c
.max:
    ld a, 127
    ret

BuildContour:
    ld a, [wBPatch + 5]
    ld l, a
    ld a, [wBPatch + 6]
    ld h, a
    call CSteps
    ld [wCa], a
    ld a, [wBPatch + 7]
    ld l, a
    ld a, [wBPatch + 8]
    ld h, a
    call CSteps
    ld [wCd], a
    ld a, [wBPatch + 10]
    ld l, a
    ld a, [wBPatch + 11]
    ld h, a
    call CSteps
    ld [wCr], a
    ld a, [wBPatch + 9]
    ld [wCs], a
    ld a, [wCa]
    ld hl, wCd
    add [hl]
    ld [wCad], a                ; a + d, at most 254
    add 16
    jr nc, .gate
    ld a, 255
.gate:
    ld [wCg], a
    ld hl, $FF00                ; 255.0 in 8.8
    ld a, [wCa]
    ld c, a
    call BDiv
    ld a, l
    ld [wCRa], a
    ld a, h
    ld [wCRa + 1], a
    ld a, [wCs]
    cpl                         ; 255 - sustain
    ld h, a
    ld l, 0
    ld a, [wCd]
    ld c, a
    call BDiv
    ld a, l
    ld [wCRd], a
    ld a, h
    ld [wCRd + 1], a
    ld a, [wCs]
    ld h, a
    ld l, 0
    ld a, [wCr]
    ld c, a
    call BDiv
    ld a, l
    ld [wCRr], a
    ld a, h
    ld [wCRr + 1], a
    xor a
    ld [wCi], a
    ld [wCL], a
    ld [wCL + 1], a
.step:
    ld a, [wCi]
    ld hl, wCa
    cp [hl]
    jr nc, .notAttack
    ld a, [wCRa]
    ld hl, wCL
    add [hl]
    ld [hl+], a
    ld a, [wCRa + 1]
    adc [hl]
    ld [hl], a
    jr .emit
.notAttack:
    ld hl, wCad
    cp [hl]
    jr nc, .notDecay
    ld hl, wCa
    cp [hl]
    jr nz, .decay
    xor a                       ; the decay starts from 255.0
    ld [wCL], a
    ld a, $FF
    ld [wCL + 1], a
.decay:
    ld a, [wCL]
    ld hl, wCRd
    sub [hl]
    ld [wCL], a
    ld a, [wCL + 1]
    inc hl
    sbc [hl]
    ld [wCL + 1], a
    jr .emit
.notDecay:
    ld hl, wCg
    cp [hl]
    jr nc, .release
.sustain:
    xor a
    ld [wCL], a
    ld a, [wCs]
    ld [wCL + 1], a
    jr .emit
.release:
    jr nz, .fall                ; the flags are those of the compare with the gate: Z on its first step
    xor a
    ld [wCL], a
    ld a, [wCs]
    ld [wCL + 1], a
.fall:
    ld a, [wCL]
    ld hl, wCRr
    sub [hl]
    ld e, a
    ld a, [wCL + 1]
    inc hl
    sbc [hl]
    jr nc, .above
    xor a
    ld [wCL], a
    ld [wCL + 1], a
    jr .emit
.above:
    ld [wCL + 1], a
    ld a, e
    ld [wCL], a
.emit:
    ld a, [wCL + 1]
    ld c, a
    ld e, a
    ld d, 0
    ld hl, 0
    ld b, 8
.square:
    add hl, hl
    rlc c
    jr nc, .sq
    add hl, de
.sq:
    dec b
    jr nz, .square
    ld a, h                     ; level * level >> 8
    ld b, $20
    cp 182
    jr nc, .store
    ld b, $40
    cp 90
    jr nc, .store
    ld b, $60
    cp 32
    jr nc, .store
    ld b, 0
.store:
    ld a, LOW(wContour)
    ld hl, wCi
    add [hl]
    ld e, a
    ld a, HIGH(wContour)
    adc 0
    ld d, a
    ld a, b
    ld [de], a
    ld a, [hl]
    inc a
    ld [hl], a
    cp 128
    jp nz, .step
    ret
