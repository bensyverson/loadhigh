; S21: the vertical slice. Bake a chord in slices behind a progress bar, store it
; in SRAM, play it shifted through the wave voice under a pulse melody, with one
; dot moving along a row at the top of the screen.
;
; Built from three spikes:
;   S18's render loop (spikes/s18/src/main.asm): two-voice FM, ADSR, the
;     quarter-square multiplies, the 4-bit round quantizer, packed two a byte.
;   S20's arena (spikes/s20/src/main.asm): the directory, the reservation, the
;     checksum, the boot validator, the SRAM stream through the wave voice.
;   S17's reload (spikes/s17/src/main.asm): the timer block whose period follows
;     the pitch register.
;
; What is new here:
;   - the bake is a RENDER, not a ROM copy, run in slices of RunShare samples a
;     frame, with a 16-cell progress bar that fills exactly at the publish;
;   - a chord: three notes of the pad at stretch 0.4, each two voices, summed and
;     normalized by the peak of the sum. The peak is not known until the sum is
;     rendered, so the bake renders twice: pass 1 finds the peak, pass 2 scales,
;     quantizes, packs and checksums. At Ctrl 1 the bytes are the PC model's, so
;     the bake is compared to include/chord.bin byte for byte;
;   - a note engine on top of the stream: the loop plays wSlices passes and then
;     falls through into the baked tail (a click-free jump only at a slice
;     boundary); a scripted countdown can instead jump to the tail off the grid,
;     start the next note (a chord change's cut), or stop;
;   - the UI: one row of 16 cells. During the bake they fill with the bar tile;
;     during playback one dot tile moves along them, a step at a time.
;
; Config bytes (`gbcli run --patch`; a patched ROM runs the same on a DMG):
;   RunMode   0 idle, 1 bake (then idle), 2 the pattern, 3 a held chord
;             (RunSlices slices then the tail), 4 an off-grid tail jump at
;             RunCut blocks, 5 a cut before the prefix ends at RunCut blocks,
;             6 a chord change at RunCut blocks (RunStep2's pitch)
;             7 the halt-paced stream (halt.asm); 8 the record builder's test (S23): wait for wBGo, build wBRecs from wBPatch; 9 the same, then bake them (run with RunPeak 0);
;             10 the audition: the same, then play the slot looped with the wave volume stepping through the patch's amp ADSR (wContour)
;   RunShare  the bake's budget a frame (0 = flat out)
;   RunSlices loop slices a note plays before its tail
;   RunCut    the block a scripted note acts on
;   RunFade   1: hold NR32 = 0 for two blocks either side of a scripted cut
;   RunStep2  the pattern step (its pitch) a chord change starts
;   RunSong   1: the pulse and noise melody under the wave voice

DEF rNR10 EQU $FF10
DEF rNR12 EQU $FF12
DEF rNR13 EQU $FF13
DEF rNR14 EQU $FF14
DEF rNR30 EQU $FF1A
DEF rNR31 EQU $FF1B
DEF rNR32 EQU $FF1C
DEF rNR33 EQU $FF1D
DEF rNR34 EQU $FF1E
DEF rNR42 EQU $FF21
DEF rNR43 EQU $FF22
DEF rNR44 EQU $FF23
DEF rNR50 EQU $FF24
DEF rNR51 EQU $FF25
DEF rNR52 EQU $FF26
DEF rP1   EQU $FF00
DEF rDIV  EQU $FF04
DEF rTIMA EQU $FF05
DEF rTMA  EQU $FF06
DEF rTAC  EQU $FF07
DEF rIF   EQU $FF0F
DEF rLCDC EQU $FF40
DEF rBGP  EQU $FF47
DEF rSCX  EQU $FF43
DEF rSCY  EQU $FF42
DEF rLY   EQU $FF44
DEF rIE   EQU $FFFF

DEF INT_TIMER EQU $50

DEF SRAM_EN   EQU $0000
DEF SRAM_BANK EQU $4000
DEF ARENA_START EQU $2000
DEF ARENA_HI  EQU ARENA_START >> 8
DEF ARENA_LO  EQU ARENA_START & $FF
DEF DIR_LINEAR EQU $7E00
DEF DIR_ENTRIES EQU DIR_LINEAR + 16
DEF DIR_HI    EQU DIR_LINEAR >> 8
DEF ARENA_CAPACITY EQU DIR_LINEAR - ARENA_START
DEF MAX_SLOTS EQU 62

DEF MAGIC0 EQU $53              ; "S21A"
DEF MAGIC1 EQU $32
DEF MAGIC2 EQU $31
DEF MAGIC3 EQU $41
DEF DIR_VERSION EQU 1

DEF PAYLOAD EQU 16              ; bytes of packed header before the levels
DEF BLOCK EQU 16                ; packed bytes a reload writes (32 samples)

DEF TILE_BAR   EQU 1
DEF TILE_DOT   EQU 2
DEF BAR_CELLS  EQU 16

INCLUDE "chord.inc"

DEF BAR_STEP   EQU CHORD_TOTAL * 2 / BAR_CELLS   ; samples a bar cell spans (both passes), for the ROM's chord; wBarStep holds the run's

SECTION "Restart vectors", ROM0[$0000]
    ds $40, $FF

SECTION "VBlank vector", ROM0[$0040]
    jp VBlankISR

SECTION "Timer vector", ROM0[INT_TIMER]
    jp TimerISR

SECTION "Header", ROM0[$0100]
    nop
    jp Start
    ds $0147 - @, 0
    db $1B                      ; MBC5 + RAM + BATTERY
    ds $0149 - @, 0
    db $03                      ; 32 KB SRAM: four 8 KB banks
    ds $0150 - @, 0

; ---------------------------------------------------------------------------
; The render's tables and the chord's case records, in ROMX bank 1 (mapped at
; $4000 and never switched): the sine must not cross a page, since its address
; is built as HIGH(SineTable) plus a low byte.

SECTION "RenderTables", ROMX, BANK[1], ALIGN[8]
SineTable:
    INCBIN "sine.bin"
SquareTable:                    ; T[-638..-1], immediately before Square0
    INCBIN "square-neg.bin"
Square0:                        ; T[0..637]
    INCBIN "square-pos.bin"

; level * level >> 8: an envelope level's amplitude, one lookup instead of a multiply.
SECTION "Sq8Table", ROMX, BANK[1], ALIGN[8]
Sq8Table:
FOR i, 256
    db (i * i) >> 8
ENDR

; index * level >> 8 for each voice, built once at the bake's start (BuildIdxTables): the
; modulation depth at an envelope level, one lookup instead of a multiply.
SECTION "IdxTables", WRAM0, ALIGN[8]
IdxTab:      ds 256 * 6

; The sustain slice's tables (SliceBuild): per voice the modulator's product by its phase byte
; (a low page then a high page: sine[b] * idx2 mod 65536) and, for all six voices at once, the
; carrier's value by its phase byte (sine[b] * amp >> 8). Built once, they replace both
; multiplies of a voice sample while the envelopes hold. Page k's low byte is SliceMod + 512 k.
SECTION "SliceTables", WRAMX, ALIGN[8]
SliceMod:    ds 256 * 12
SliceAmp:    ds 256

SECTION "ChordCases", ROMX, BANK[1]
    INCLUDE "chorddata.inc"

; ---------------------------------------------------------------------------
; The run's selection, in ROM so a patched ROM runs as `--patch` runs it here.

SECTION "Config", ROM0
RunMode::    db 11              ; the prototype UI; tests pass their own mode
RunShare::   db 0               ; the bake's budget a frame in DIV ticks of 256 T (200 is 73%); 0 = flat out (a modal bake)
RunSlices::  db 255            ; the audition loops its 256-sample preview until its envelope ends
RunCut::     db 0
RunFade::    db 0
RunStep2::   db 1
RunSong::    db 0
RunPitch::   db 2              ; the pitch step of 0 semitones
RunPat::     db 0
RunAct::     db 0
RunCtrl::    db 16              ; samples between envelope steps: 1 is the model, 2/4/8/16 are lossy
RunHead::    db 0               ; 1: pass 1 renders every block until the envelopes settle (else only the first 1,024 samples)
RunStride::  db 16              ; pass 1 renders one block in this many (1 = all: the exact peak; more = an estimate, the table covers any sum)
RunVoice2::  db 1               ; 1: a note is two FM voices summed and halved; 0: the first alone, unhalved (the model's one-voice mix)
RunNotes::   db 3               ; the chord's notes, 1..3 (each two FM voices); the others are silent
RunKernel::  db 1               ; 1: the block kernel (Ctrl 16 only): 16 samples at a time, products from ROM rows
RunPeak::    db 0               ; 1: the preset's peak (CHORD_PEAK) and no pass 1; 0: measure it

; ---------------------------------------------------------------------------
; The status block the harness reads.

SECTION "Status", WRAM0[$C000]
wStatus::    ds 1               ; $52 = the scenario reached its first main loop
wBakeDone::  ds 1               ; 1 = the bake published
wCancelled:: ds 1               ; 1 = the user cancelled the bake (B), which left the arena as it was
wCached::    ds 1               ; 1 = slot 0 is this patch
wBar::       ds 1               ; bar cells filled, 0..16
wPlaying::   ds 1               ; 1 = the stream is live
wNoteDone::  ds 1               ; 1 = the note engine reached its tail's end
wPeak::      ds 2               ; the bake's peak (pass 1)
wStep::      ds 1               ; the pattern's step, 0..15
wSlices::    ds 1               ; loop passes left before the tail
wFrame::     ds 1               ; frames into the current pattern step
wStepNow::   ds 1               ; the VBlank's request: start the next step

; ---------------------------------------------------------------------------
; The rest of the state.

wMode:       ds 1
wSongOn:     ds 1
wUiMode:     ds 1               ; 0 the bake's bar, 1 the playback
wPhase:      ds 1               ; 1 peak pass, 2 pack pass, 3 done
wSliceLeft:  ds 1
wDivStart:   ds 1               ; DIV when the frame's bake slice began
wPrevT:      ds 1               ; ticks the previous sample took (DIV ticks of 256 T)
wT0:         ds 1               ; DIV before the sample
wCtrl:       ds 1               ; RunCtrl
wRelDone:    ds 1               ; 1: the release is set up
wHead:       ds 2               ; pass 1 renders every block below this sample
wThPtr:      ds 2               ; ScaleFill's write pointer, the table's end, the level and its threshold
wThEnd:      ds 2
wThL:        ds 1
wBulk:       ds 1               ; blocks pass 1 jumps over after a rendered one (0: it steps them one at a time)
wSkip:       ds 1               ; pass 1's blocks still to skip before the next rendered one
wRange:      ds 2               ; the scaling table's half-width: the largest sum it must hold
wTwo:        ds 1               ; RunVoice2
wNotes:      ds 1               ; RunNotes
wKernel:     ds 1               ; 1: pass 2 runs the block kernel
wIdxBuf:     ds 16              ; the block kernel's phase bytes, one voice at a time
wNote1:      ds 16              ; each note's 16 samples (offset by 128 and halved), then the three summed
wNote2:      ds 16
wNote3:      ds 16
wLevels:     ds 16              ; the block's 16 scaled levels
wNextEv:     ds 2               ; the next sample a dear envelope step (a segment change) is two samples ahead of
wEvTab:      ds 26              ; per envelope: the sample two before its attack's change is made (or $FFFF)
wFast:       ds 1               ; 1: the sustain slice's table kernel renders the samples
wPast:       ds 1               ; 1: past the slice (or the tables cannot serve): no more table kernel
wTblReady:   ds 1               ; 1: SliceMod and SliceAmp are built
wTblK:       ds 1               ; the table being built: a voice 0..5, then 6 for the amplitude
wTblB:       ds 1               ; its next entry
wTblN:       ds 1
wTblPg:      ds 1
wPhaseSave:  ds 1
wSettle:     ds 2               ; the sample every envelope has reached its sustain by (its attack + decay)
wScalePtr:   ds 2               ; the scaling table's next entry (phase 4)
wScaleBase:  ds 2               ; ScaleTable + the peak: the entry of a sum of 0
wBarTick:    ds 2
wBarStep:    ds 2               ; samples a bar cell spans (both passes)
wBakeSrc::   ds 1               ; 0: the ROM's chord (ChordCases, CHORD_*); 1: the records the builder made (wBRecs)
wBakeHash:   ds 2
wHdrPtr:     ds 2               ; where the packed header's 16 bytes are copied from
wHdrBuf:     ds 16              ; the header of a built chord
wBarDirty:   ds 1
wRowDirty:   ds 1
wSongDue:    ds 1

wN:          ds 2
wTotal:      ds 2
wHold:       ds 2
wVoices:     ds 1
wSum:        ds 2
wRec:        ds 2
wMulA:       ds 2
wMulB:       ds 2
wDivD:       ds 2
wCnt:        ds 1
wPend:       ds 1
wM1:         ds 2
wM2:         ds 2
wM3:         ds 2
wNeg:        ds 1
wAbs:        ds 2

wFill:       ds 1
wBlock:      ds 16
wCsum:       ds 2
wDest:       ds 2
wEoff:       ds 2
wElen:       ds 2
wEhash:      ds 2
wEsum:       ds 2
wHdr:        ds 16               ; the played slot's packed header
wBCount:     ds 1
wBValid:     ds 1
wBDropped:   ds 1
wFree:       ds 2
wNext:       ds 2
wStepTemp:   ds 1

wPos:        ds 2
wLoopStart:  ds 2
wLoopEnd:    ds 2
wEnd:        ds 2
wWin:        ds 2
wLeft:       ds 2
wSrcBank:    ds 1
wNR33:       ds 1
wNR34:       ds 1
wTma:        ds 1
wTac:        ds 1
wNoteLeft:   ds 1
wNoteAct:    ds 1
wRestore:    ds 1
wVB:         ds 1
wSongPos:    ds 1
wSongPulse:  ds 16
wSongNoise:  ds 16

SECTION "Voice1", WRAM0
wV1: ds 50
SECTION "Voice2", WRAM0
wV2: ds 50
SECTION "Voice3", WRAM0
wV3: ds 50
SECTION "Voice4", WRAM0
wV4: ds 50
SECTION "Voice5", WRAM0
wV5: ds 50
SECTION "Voice6", WRAM0
wV6: ds 50

; The level of every possible sum, -peak..peak, built once the peak is known (a sum is the
; three notes' halves, so at most 3 * 127 = 381 either way): pass 2 looks a sample up instead of dividing.
SECTION "ScaleTable", WRAM0, ALIGN[8]
ScaleTable:  ds 768

SECTION "Song", ROM0
SongPulseRom:
    db $06, $39, $59, $83, $59, $39, $21, $06
    db $39, $59, $83, $59, $39, $21, $06, $06
SongNoiseRom:
    db $55, $00, $66, $00, $44, $00, $55, $00
    db $66, $00, $44, $00, $55, $00, $33, $00

SECTION "Tiles", ROM0
TileData:                       ; 0 blank, 1 a bar, 2 a dot
    ds 16, 0
    db $00, $00, $00, $00, $00, $00, $FF, $FF
    db $FF, $FF, $00, $00, $00, $00, $00, $00
    db $00, $00, $3C, $3C, $3C, $3C, $00, $00
    db $00, $00, $00, $00

; ===========================================================================
; The render. S18's routines, instantiated six times (three notes, two voices
; each); the mix is the model's.

SECTION "Render", ROMX, BANK[1]

DEF V_CP    EQU 0
DEF V_MP    EQU 2
DEF V_CAR   EQU 4
DEF V_MOD   EQU 6
DEF V_IDX   EQU 8
DEF V_IDX2  EQU 9
DEF V_AMP   EQU 11
DEF V_AMPEN EQU 12
DEF V_IDXEN EQU 31
DEF V_SIZE  EQU 50

DEF E_PHASE EQU 0
DEF E_LEFT  EQU 1
DEF E_V     EQU 3
DEF E_ACC   EQU 4
DEF E_P     EQU 6
DEF E_R     EQU 8
DEF E_D     EQU 10
DEF E_ATK   EQU 12
DEF E_DEC   EQU 14
DEF E_REL   EQU 16
DEF E_SUS   EQU 18

MACRO REC_PTR
    ld a, [wRec]
    ld l, a
    ld a, [wRec+1]
    ld h, a
ENDM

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

MulQS:
    ld a, [wMulA]
    ld l, a
    ld a, [wMulA+1]
    ld h, a
    push hl
    ld a, [wMulB]
    ld e, a
    ld a, [wMulB+1]
    ld d, a
    add hl, de
    call SquareAt
    push de
    pop hl
    pop de
    ld a, [wMulB]
    ld c, a
    ld a, e
    sub a, c
    ld e, a
    ld a, [wMulB+1]
    ld c, a
    ld a, d
    sbc a, c
    ld d, a
    push hl
    push de
    pop hl
    call SquareAt
    pop hl
    ld a, l
    sub a, e
    ld l, a
    ld a, h
    sbc a, d
    ld h, a
    ret

SquareAt:
    add hl, hl
    ld de, Square0
    add hl, de
    ld e, [hl]
    inc hl
    ld d, [hl]
    ret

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

MACRO SETUP_ATTACK
    ld a, 255
    call MulCtrlA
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

MACRO SETUP_DECAY
    ld a, [\1+E_SUS]
    ld c, a
    ld a, 255
    sub a, c
    call MulCtrlA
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

MACRO SETUP_RELEASE
    ld a, [\1+E_V]
    call MulCtrlA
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

; A held envelope (phase 2, sustain) or a finished one (phase 4) does not move, and its amp
; and index were computed on the sample that reached it: the step and its multiply are skipped.
MACRO STEP_AMP
    ld a, [\1+V_AMPEN+E_PHASE]
    cp 2
    jp z, .still\@
    cp 4
    jp z, .still\@
    ENV_STEP \1+V_AMPEN
    ld a, [\1+V_AMPEN+E_V]
    ld l, a
    ld h, HIGH(Sq8Table)
    ld a, [hl]
    ld [\1+V_AMP], a
.still\@:
ENDM

; \2 = the voice's page in IdxTab.
MACRO STEP_IDX
    ld a, [\1+V_IDXEN+E_PHASE]
    cp 2
    jp z, .still\@
    cp 4
    jp z, .still\@
    ENV_STEP \1+V_IDXEN
    ld a, [\1+V_IDXEN+E_V]
    ld l, a
    ld h, HIGH(IdxTab) + \2
    ld a, [hl]
    ld l, a
    ld h, 0
    add hl, hl
    ld a, l
    ld [\1+V_IDX2], a
    ld a, h
    ld [\1+V_IDX2+1], a
.still\@:
ENDM

; One voice's sample added into wSum, with both products done inline: a * b = T[a + b] - T[a - b]
; (T the quarter-square table at Square0, exact because the two terms share a parity).
MACRO QSQ                       ; DE = a + b, BC = a - b  ->  HL = a * b
    ld h, d
    ld l, e
    add hl, hl
    ld de, Square0
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a                     ; HL = T[a + b]
    push hl
    ld h, b
    ld l, c
    add hl, hl
    ld de, Square0
    add hl, de
    ld a, [hl+]
    ld d, [hl]
    ld e, a                     ; DE = T[a - b]
    pop hl
    ld a, l
    sub a, e
    ld l, a
    ld a, h
    sbc a, d
    ld h, a
ENDM

MACRO VOICE_SAMPLE
    ld a, [\1+V_MP+1]
    ld e, a
    ld d, HIGH(SineTable)
    ld a, [de]                  ; the modulator's sine
    ld c, a
    add a, a
    sbc a, a
    ld b, a                     ; BC = it
    ld a, [\1+V_IDX2]
    ld l, a
    ld a, [\1+V_IDX2+1]
    ld h, a                     ; HL = the index
    ld a, c
    add a, l
    ld e, a
    ld a, b
    adc a, h
    ld d, a                     ; DE = sine + index
    ld a, c
    sub a, l
    ld c, a
    ld a, b
    sbc a, h
    ld b, a                     ; BC = sine - index
    QSQ                         ; HL = sine * index
    ld a, [\1+V_CP]
    add a, l
    ld a, [\1+V_CP+1]
    adc a, h                    ; the carrier's phase byte
    ld e, a
    ld d, HIGH(SineTable)
    ld a, [de]                  ; the carrier's sine
    ld c, a
    add a, a
    sbc a, a
    ld b, a
    ld a, [\1+V_AMP]
    ld l, a
    ld h, 0
    ld a, c
    add a, l
    ld e, a
    ld a, b
    adc a, h
    ld d, a
    ld a, c
    sub a, l
    ld c, a
    ld a, b
    sbc a, h
    ld b, a
    QSQ                         ; HL = carrier * amp; its high byte is the voice's value
    ld c, h
    ld a, h
    add a, a
    sbc a, a
    ld b, a
    ld a, [wSum]
    add a, c
    ld [wSum], a
    ld a, [wSum+1]
    adc a, b
    ld [wSum+1], a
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

MACRO RELEASE_ENV
    ld a, [\1+E_PHASE]
    cp 3
    jr nc, .skip\@
    SETUP_RELEASE \1
.skip\@:
ENDM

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

; A record's first 3 bytes (voices, total, hold) are consumed into wTotal/wHold.
MACRO LOAD_RECORD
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
    LOAD_VOICE \1
    LOAD_VOICE \2
ENDM

MACRO SILENCE
    ld a, 4
    ld [\1+V_AMPEN+E_PHASE], a
    ld [\1+V_IDXEN+E_PHASE], a
    xor a
    ld [\1+V_AMP], a
    ld [\1+V_IDX], a
    ld [\1+V_IDX2], a
    ld [\1+V_IDX2+1], a
ENDM

; The chord's three records into the six voices.
LoadChord:
    ld a, [wBakeSrc]
    or a
    ld hl, ChordCases
    jr z, .src
    ld hl, wBRecs
.src:
    ld a, l
    ld [wRec], a
    ld a, h
    ld [wRec+1], a
    LOAD_RECORD wV1, wV2
    LOAD_RECORD wV3, wV4
    LOAD_RECORD wV5, wV6
    ld a, [wNotes]              ; a note the chord lacks is loaded, then silenced: its envelopes finished at amplitude 0
    cp 2
    jr nc, .has2
    SILENCE wV3
    SILENCE wV4
.has2:
    cp 3
    jr nc, .has3
    SILENCE wV5
    SILENCE wV6
.has3:
    ld a, [wTwo]                ; the second voice off: silenced in every note
    or a
    jr nz, .two
    SILENCE wV2
    SILENCE wV4
    SILENCE wV6
.two:
    ret

; floor(index * level / 256) for level 0..255 into a voice's page: a running sum, exact.
MACRO BUILD_IDX
    ld a, [\1+V_IDX]
    ld c, a
    ld hl, IdxTab + 256 * \2
    ld de, 0
    ld b, 0
.l\@:
    ld a, d
    ld [hl+], a
    ld a, e
    add a, c
    ld e, a
    jr nc, .nc\@
    inc d
.nc\@:
    dec b
    jr nz, .l\@
ENDM

BuildIdxTables:
    BUILD_IDX wV1, 0
    BUILD_IDX wV2, 1
    BUILD_IDX wV3, 2
    BUILD_IDX wV4, 3
    BUILD_IDX wV5, 4
    BUILD_IDX wV6, 5
    ret

; Two voices summed and halved: one note's sample (wSum holds the voice sum).
MACRO NOTE2
    xor a
    ld [wSum], a
    ld [wSum+1], a
    VOICE_SAMPLE \1
    VOICE_SAMPLE \2
    ld a, [wSum]
    ld l, a
    ld a, [wSum+1]
    ld h, a
    ld a, [wTwo]
    or a
    jr z, .one\@               ; one voice: the model divides by 1
    sra h
    rr l
.one\@:
    ld a, l
    ld [\3], a
    ld a, h
    ld [\3+1], a
ENDM

; The three notes summed into wSum, exactly `looped_chord`'s mix before the peak.
RenderChord:
    NOTE2 wV1, wV2, wM1
    NOTE2 wV3, wV4, wM2
    NOTE2 wV5, wV6, wM3
    ld a, [wM1]
    ld l, a
    ld a, [wM1+1]
    ld h, a
    ld a, [wM2]
    ld e, a
    ld a, [wM2+1]
    ld d, a
    add hl, de
    ld a, [wM3]
    ld e, a
    ld a, [wM3+1]
    ld d, a
    add hl, de
    ld a, l
    ld [wSum], a
    ld a, h
    ld [wSum+1], a
    ret

; ---------------------------------------------------------------------------
; The sustain slice: while every envelope holds, a voice sample is two lookups and two adds.

MACRO VOICE_FAST
    ld a, [\1+V_MP+1]
    ld l, a
    ld h, HIGH(SliceMod) + 2 * \2
    ld c, [hl]                  ; the modulator's product, low
    inc h
    ld b, [hl]                  ; and high
    ld a, [\1+V_CP]
    add a, c
    ld a, [\1+V_CP+1]
    adc a, b                    ; the carrier's phase byte: (cp + product) >> 8
    ld l, a
    ld h, HIGH(SliceAmp)
    ld a, [hl]                  ; the voice's value, signed
    ld c, a
    add a, a
    sbc a, a
    ld b, a
    ld a, e
    add a, c
    ld e, a
    ld a, d
    adc a, b
    ld d, a                     ; DE += the value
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

; Two voices summed and halved into DE (the note's sample).
MACRO NOTE_FAST
    ld de, 0
    VOICE_FAST \1, \3
    VOICE_FAST \2, \4
    sra d
    rr e
ENDM

; The three notes summed into wSum, as RenderChord does.
RenderChordFast:
    NOTE_FAST wV1, wV2, 0, 1
    push de
    NOTE_FAST wV3, wV4, 2, 3
    push de
    NOTE_FAST wV5, wV6, 4, 5
    pop hl
    add hl, de
    pop de
    add hl, de
    ld a, l
    ld [wSum], a
    ld a, h
    ld [wSum+1], a
    ret

; The slice's builder and the event scan run seldom: they live in bank 0, bank 1 is full.
SECTION "SliceRom0", ROM0

VoiceAddrs:
    dw wV1, wV2, wV3, wV4, wV5, wV6

; Phase 5: 16 entries of the table wTblK a step (so the build shares the frames with the rest).
SliceBuild:
    ld a, [wTblK]
    cp 6
    jr z, .amp
    add a, a
    ld e, a
    ld d, 0
    ld hl, VoiceAddrs
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    ld de, V_IDX2
    add hl, de
    ld a, [hl+]
    ld [wMulB], a
    ld a, [hl]
    ld [wMulB+1], a
    ld a, [wTblK]
    add a, a
    add a, HIGH(SliceMod)
    ld [wTblPg], a
    ld a, 16
    ld [wTblN], a
.vl:
    ld a, [wTblB]
    ld e, a
    ld d, HIGH(SineTable)
    ld a, [de]
    ld [wMulA], a
    add a, a
    sbc a, a
    ld [wMulA+1], a
    call MulQS                  ; HL = sine[b] * idx2
    ld a, [wTblPg]
    ld d, a
    ld a, [wTblB]
    ld e, a
    ld a, l
    ld [de], a
    inc d
    ld a, h
    ld [de], a
    ld a, [wTblB]
    inc a
    ld [wTblB], a
    ld hl, wTblN
    dec [hl]
    jr nz, .vl
    ld a, [wTblB]
    or a
    ret nz                      ; the table has more entries
    ld a, [wTblK]
    inc a
    ld [wTblK], a
    ret
.amp:
    ld a, [wV1+V_AMP]
    ld [wMulB], a
    xor a
    ld [wMulB+1], a
    ld a, 16
    ld [wTblN], a
.al:
    ld a, [wTblB]
    ld e, a
    ld d, HIGH(SineTable)
    ld a, [de]
    ld [wMulA], a
    add a, a
    sbc a, a
    ld [wMulA+1], a
    call MulQS
    ld a, [wTblB]
    ld e, a
    ld d, HIGH(SliceAmp)
    ld a, h
    ld [de], a                  ; the high byte: sine[b] * amp >> 8
    ld a, [wTblB]
    inc a
    ld [wTblB], a
    ld hl, wTblN
    dec [hl]
    jr nz, .al
    ld a, [wTblB]
    or a
    ret nz
    ld a, 1
    ld [wTblReady], a
    ld a, [wPhaseSave]
    ld [wPhase], a
    ret

; Before a sample, with the slice not yet entered: once every envelope holds (and the six
; amplitudes are one level, which the shared table needs) the table kernel takes over,
; building its tables first. Returns NZ when it used the step to build.
SliceGate:
    ld a, [wN]                  ; the key lifts at wHold: the release is set up in a step of its own (twelve
    ld hl, wHold                ; divisions), after which the predictor assumes the dearest sample
    cp [hl]
    jr nz, .notHold
    ld a, [wN + 1]
    inc hl
    cp [hl]
    jr nz, .notHold
    ld a, [wRelDone]
    or a
    jr nz, .notHold
    call ReleaseAll
    xor a
    ld [wFast], a               ; the release moves the envelopes: the general kernel again, for good
    ld a, 1
    ld [wPast], a
    ld [wRelDone], a
    ld a, 127
    ld [wPrevT], a
    or a                        ; NZ: this step set the release up
    ret
.notHold:
    ld a, [wN]
    ld hl, wNextEv
    cp [hl]
    jr nz, .noEv
    ld a, [wN + 1]
    inc hl
    cp [hl]
    jr nz, .noEv
    ld a, 127
    ld [wPrevT], a              ; a dear step comes within two samples
    call NextEvent
.noEv:
    ld a, [wFast]
    or a
    jp nz, .go
    ld a, [wPast]
    or a
    jp nz, .go
    ld a, [wN]
    ld hl, wSettle
    sub a, [hl]
    ld a, [wN + 1]
    inc hl
    sbc a, [hl]
    jp c, .go                   ; still before the sustain
    MACRO SUSTAINING
        ld a, [\1+V_AMPEN+E_PHASE]
        cp 2
        jp nz, .go
        ld a, [\1+V_IDXEN+E_PHASE]
        cp 2
        jp nz, .go
    ENDM
    SUSTAINING wV1
    SUSTAINING wV2
    SUSTAINING wV3
    SUSTAINING wV4
    SUSTAINING wV5
    SUSTAINING wV6
    ld a, [wV1+V_AMP]
    ld b, a
    MACRO SAMEAMP
        ld a, [\1+V_AMP]
        cp b
        jp nz, .never
    ENDM
    SAMEAMP wV2
    SAMEAMP wV3
    SAMEAMP wV4
    SAMEAMP wV5
    SAMEAMP wV6
    ld a, [wTblReady]
    or a
    jr nz, .ready
    ld a, [wPhase]
    ld [wPhaseSave], a
    ld a, 5
    ld [wPhase], a
    xor a
    ld [wTblK], a
    ld [wTblB], a
    or 1                        ; NZ: this step built
    ret
.ready:
    ld a, 1
    ld [wFast], a
.go:
    xor a                       ; Z: render a sample
    ret
.never:
    ld a, 1
    ld [wPast], a
    xor a
    ret

; The dear envelope steps are an attack's end (a division each, six at once): the budget loop
; must assume a worst-case sample just before. An envelope's attack ends in the step after the
; sample ceil(attack / ctrl) * ctrl - 1, so the sample two before that is the event.
MACRO EV_OF
    ld a, [\1+E_ATK]
    ld l, a
    ld a, [\1+E_ATK+1]
    ld h, a
    ld a, [wCtrl]
    dec a
    ld c, a
    ld a, l
    add a, c
    ld l, a
    jr nc, .nc\@
    inc h
.nc\@:
    ld a, c
    cpl
    and l
    ld l, a                     ; the attack rounded up to a multiple of ctrl
    ld a, l
    sub a, 2
    ld l, a
    ld a, h
    sbc a, 0
    ld h, a
    jr nc, .ok\@
    ld hl, $FFFF
.ok\@:
    ld a, l
    ld [\2], a
    ld a, h
    ld [\2+1], a
ENDM

ComputeEvents:
    EV_OF wV1+V_AMPEN, wEvTab
    EV_OF wV1+V_IDXEN, wEvTab+2
    EV_OF wV2+V_AMPEN, wEvTab+4
    EV_OF wV2+V_IDXEN, wEvTab+6
    EV_OF wV3+V_AMPEN, wEvTab+8
    EV_OF wV3+V_IDXEN, wEvTab+10
    EV_OF wV4+V_AMPEN, wEvTab+12
    EV_OF wV4+V_IDXEN, wEvTab+14
    EV_OF wV5+V_AMPEN, wEvTab+16
    EV_OF wV5+V_IDXEN, wEvTab+18
    EV_OF wV6+V_AMPEN, wEvTab+20
    EV_OF wV6+V_IDXEN, wEvTab+22
    ld a, [wHold]               ; the release's step (twelve divisions) is the other dear one
    sub a, 2
    ld [wEvTab+24], a
    ld a, [wHold+1]
    sbc a, 0
    ld [wEvTab+25], a
    ret

; wNextEv = the smallest event after wN ($FFFF when none).
MACRO EV_CAND
    ld a, [\1]
    ld l, a
    ld a, [\1+1]
    ld h, a
    ld a, [wN]
    sub a, l
    ld a, [wN+1]
    sbc a, h
    jr nc, .skip\@             ; wN >= it: past
    ld a, [wNextEv]
    sub a, l
    ld a, [wNextEv+1]
    sbc a, h
    jr c, .skip\@              ; the one held is smaller
    ld a, l
    ld [wNextEv], a
    ld a, h
    ld [wNextEv+1], a
.skip\@:
ENDM

NextEvent:
    ld a, $FF
    ld [wNextEv], a
    ld [wNextEv+1], a
    EV_CAND wEvTab
    EV_CAND wEvTab+2
    EV_CAND wEvTab+4
    EV_CAND wEvTab+6
    EV_CAND wEvTab+8
    EV_CAND wEvTab+10
    EV_CAND wEvTab+12
    EV_CAND wEvTab+14
    EV_CAND wEvTab+16
    EV_CAND wEvTab+18
    EV_CAND wEvTab+20
    EV_CAND wEvTab+22
    EV_CAND wEvTab+24
    ret

; The sample every envelope holds by: the largest attack + decay of the twelve.
MACRO SETTLE_OF
    ld a, [\1+E_ATK]
    ld l, a
    ld a, [\1+E_ATK+1]
    ld h, a
    ld a, [\1+E_DEC]
    ld e, a
    ld a, [\1+E_DEC+1]
    ld d, a
    add hl, de
    ld a, [wSettle]
    ld e, a
    ld a, [wSettle + 1]
    ld d, a
    ld a, l
    sub a, e
    ld a, h
    sbc a, d
    jr c, .keep\@
    ld a, l
    ld [wSettle], a
    ld a, h
    ld [wSettle + 1], a
.keep\@:
ENDM

ComputeSettle:
    xor a
    ld [wSettle], a
    ld [wSettle + 1], a
    SETTLE_OF wV1+V_AMPEN
    SETTLE_OF wV1+V_IDXEN
    SETTLE_OF wV2+V_AMPEN
    SETTLE_OF wV2+V_IDXEN
    SETTLE_OF wV3+V_AMPEN
    SETTLE_OF wV3+V_IDXEN
    SETTLE_OF wV4+V_AMPEN
    SETTLE_OF wV4+V_IDXEN
    SETTLE_OF wV5+V_AMPEN
    SETTLE_OF wV5+V_IDXEN
    SETTLE_OF wV6+V_AMPEN
    SETTLE_OF wV6+V_IDXEN
    ret

SECTION "Render2", ROMX, BANK[1]

StepAll:
    STEP_AMP wV1
    STEP_IDX wV1, 0
    STEP_AMP wV2
    STEP_IDX wV2, 1
    STEP_AMP wV3
    STEP_IDX wV3, 2
    STEP_AMP wV4
    STEP_IDX wV4, 3
    STEP_AMP wV5
    STEP_IDX wV5, 4
    STEP_AMP wV6
    STEP_IDX wV6, 5
    ret

ReleaseAll:
    RELEASE_ENV wV1+V_AMPEN
    RELEASE_ENV wV1+V_IDXEN
    RELEASE_ENV wV2+V_AMPEN
    RELEASE_ENV wV2+V_IDXEN
    RELEASE_ENV wV3+V_AMPEN
    RELEASE_ENV wV3+V_IDXEN
    RELEASE_ENV wV4+V_AMPEN
    RELEASE_ENV wV4+V_IDXEN
    RELEASE_ENV wV5+V_AMPEN
    RELEASE_ENV wV5+V_IDXEN
    RELEASE_ENV wV6+V_AMPEN
    RELEASE_ENV wV6+V_IDXEN
    ret

; $FF * 2 T-cycles: |wSum| into wPeak when it is larger.
PeakTrack:
    ld a, [wSum]
    ld l, a
    ld a, [wSum+1]
    ld h, a
    bit 7, h
    jr z, .pos
    ld a, l
    cpl
    add 1
    ld l, a
    ld a, h
    cpl
    adc 0
    ld h, a
.pos:
    ld a, [wPeak]
    ld e, a
    ld a, [wPeak+1]
    ld d, a
    ld a, l
    sub a, e
    ld a, h
    sbc a, d
    ret c
    ld a, l
    ld [wPeak], a
    ld a, h
    ld [wPeak+1], a
    ret

; wSum and wPeak -> A = quantize(clamp(wSum * 127 // wPeak)), the model's scale.
ScaleQuant:
    xor a
    ld [wNeg], a
    ld a, [wSum]
    ld l, a
    ld a, [wSum+1]
    ld h, a
    bit 7, h
    jr z, .abs
    ld a, 1
    ld [wNeg], a
    ld a, [wSum]
    cpl
    add 1
    ld l, a
    ld a, [wSum+1]
    cpl
    adc 0
    ld h, a
.abs:
    ld a, l
    ld [wAbs], a
    ld a, h
    ld [wAbs+1], a
    REPT 7
        add hl, hl
    ENDR
    ld a, [wAbs]
    ld e, a
    ld a, [wAbs+1]
    ld d, a
    ld a, l
    sub a, e
    ld l, a
    ld a, h
    sbc a, d
    ld h, a
    ld a, [wNeg]
    or a
    jr z, .divide
    ld a, [wPeak]
    ld e, a
    ld a, [wPeak+1]
    ld d, a
    dec de
    add hl, de
.divide:
    ld a, [wPeak]
    ld e, a
    ld a, [wPeak+1]
    ld d, a
    call Div16
    ld a, [wNeg]
    or a
    jr z, .quant
    ld a, l
    cpl
    add 1
    ld l, a
    ld a, h
    cpl
    adc 0
    ld h, a
.quant:
    ld de, 136
    add hl, de
    bit 7, h
    jr nz, .zero                ; below the lowest level: a sum past the peak (an estimated one) clamps
    ld a, h
    or a
    jr nz, .full
    ld a, l
    swap a
    and $0F
    ret
.full:
    ld a, 15
    ret
.zero:
    xor a
    ret

; ===========================================================================
; The arena. S20's directory, reservation, checksum and boot validator.

SECTION "Arena", ROM0

; HL = a SRAM linear offset -> HL = the window address, RAM enabled, bank set.
SramAddr:
    ld a, $0A
    ld [SRAM_EN], a
    ld a, h
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [SRAM_BANK], a
    ld a, h
    and $1F
    or $A0
    ld h, a
    ret

SramSeek:
    ld a, $0A
    ld [SRAM_EN], a
    ld a, h
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [wSrcBank], a
    ld [SRAM_BANK], a
    ld a, h
    and $1F
    or $A0
    ld [wWin + 1], a
    ld a, l
    ld [wWin], a
    ld [wLeft], a
    ld a, h
    and $1F
    ld [wLeft + 1], a
    xor a
    ld hl, wLeft
    sub [hl]
    ld [hl+], a
    ld a, $20
    sbc a, [hl]
    ld [hl], a
    ret

DirEntryAddr:
    ld l, a
    ld h, 0
    add hl, hl
    add hl, hl
    add hl, hl
    ld de, DIR_ENTRIES
    add hl, de
    ret

ReadEntry:
    call DirEntryAddr
    call SramAddr
    ld a, [hl+]
    ld [wEoff], a
    ld a, [hl+]
    ld [wEoff + 1], a
    ld a, [hl+]
    ld [wElen], a
    ld a, [hl+]
    ld [wElen + 1], a
    ld a, [hl+]
    ld [wEhash], a
    ld a, [hl+]
    ld [wEhash + 1], a
    ld a, [hl+]
    ld [wEsum], a
    ld a, [hl+]
    ld [wEsum + 1], a
    ret

WriteEntry:
    call DirEntryAddr
    call SramAddr
    ld a, [wEoff]
    ld [hl+], a
    ld a, [wEoff + 1]
    ld [hl+], a
    ld a, [wElen]
    ld [hl+], a
    ld a, [wElen + 1]
    ld [hl+], a
    ld a, [wEhash]
    ld [hl+], a
    ld a, [wEhash + 1]
    ld [hl+], a
    ld a, [wEsum]
    ld [hl+], a
    ld a, [wEsum + 1]
    ld [hl+], a
    ret

; 16-bit sum of the slot at wEoff, wElen bytes, into wCsum; 0 reads as 1.
ChecksumSlot:
    ld a, [wEoff]
    ld [wDest], a
    ld a, [wEoff + 1]
    ld [wDest + 1], a
    ld a, [wElen]
    ld [wCnt], a
    ld a, [wElen + 1]
    ld [wN], a
    xor a
    ld [wCsum], a
    ld [wCsum + 1], a
.block:
    ld a, [wCnt]
    or a
    jr nz, .more
    ld a, [wN]
    or a
    jp z, .done
.more:
    ld a, [wDest]
    ld l, a
    ld a, [wDest + 1]
    ld h, a
    call SramAddr
    ld b, 0
    ld c, 0
    REPT BLOCK
        ld a, [hl+]
        add a, c
        ld c, a
        ld a, b
        adc a, 0
        ld b, a
    ENDR
    ld a, [wCsum]
    add a, c
    ld [wCsum], a
    ld a, [wCsum + 1]
    adc a, b
    ld [wCsum + 1], a
    ld a, [wDest]
    add BLOCK
    ld [wDest], a
    ld a, [wDest + 1]
    adc a, 0
    ld [wDest + 1], a
    ld a, [wCnt]
    sub BLOCK
    ld [wCnt], a
    ld a, [wN]
    sbc a, 0
    ld [wN], a
    jp .block
.done:
    ld a, [wCsum]
    or a
    jr nz, .ok
    ld a, [wCsum + 1]
    or a
    jr nz, .ok
    ld a, 1
    ld [wCsum], a
.ok:
    ret

ValidateEntry:
    xor a
    ld [wBarDirty], a           ; (a spare byte used as the flag)
    ld a, [wEsum]
    or a
    jr z, .bad
    ld a, [wEsum + 1]
    or a
    jr z, .bad
    ld a, [wElen]
    or a
    jr z, .bad
    ld a, [wElen + 1]
    or a
    jr z, .bad
    ld a, [wElen]
    and $0F
    jr nz, .bad
    ld a, [wEoff + 1]
    cp ARENA_HI
    jr c, .bad
    ld a, [wEoff]
    ld e, a
    ld a, [wEoff + 1]
    ld d, a
    ld a, [wElen]
    ld l, a
    ld a, [wElen + 1]
    ld h, a
    add hl, de
    ld a, h
    cp DIR_HI
    jr c, .sum
    jr nz, .bad
    ld a, l
    or a
    jr nz, .bad
.sum:
    call ChecksumSlot
    ld a, [wCsum]
    ld hl, wEsum
    cp [hl]
    jr nz, .bad
    ld a, [wCsum + 1]
    inc hl
    cp [hl]
    jr nz, .bad
    ld a, 1
    ld [wBarDirty], a
.bad:
    ret

FormatArena:
    xor a
    ld [wBCount], a
    ld [wBValid], a
    ld [wBDropped], a
    ld a, ARENA_LO
    ld [wNext], a
    ld a, ARENA_HI
    ld [wNext + 1], a
    call WriteHeader
    ret

WriteHeader:
    ld a, [wNext]
    ld e, a
    ld a, [wNext + 1]
    ld d, a
    ld a, e
    sub ARENA_LO
    ld e, a
    ld a, d
    sbc a, ARENA_HI
    ld d, a
    ld a, (ARENA_CAPACITY & $FF)
    sub e
    ld [wFree], a
    ld a, (ARENA_CAPACITY >> 8)
    sbc a, d
    ld [wFree + 1], a
    ld hl, DIR_LINEAR
    call SramAddr
    ld a, MAGIC0
    ld [hl+], a
    ld a, MAGIC1
    ld [hl+], a
    ld a, MAGIC2
    ld [hl+], a
    ld a, MAGIC3
    ld [hl+], a
    ld a, DIR_VERSION
    ld [hl+], a
    ld a, [wBCount]
    ld [hl+], a
    ld a, [wNext]
    ld [hl+], a
    ld a, [wNext + 1]
    ld [hl+], a
    ld a, [wFree]
    ld [hl+], a
    ld a, [wFree + 1]
    ld [hl+], a
    xor a
    REPT 6
        ld [hl+], a
    ENDR
    ret

CheckAndCompact:
    ld a, ARENA_LO
    ld [wNext], a
    ld a, ARENA_HI
    ld [wNext + 1], a
    xor a
    ld [wBValid], a
    ld [wBDropped], a
    ld [wStep], a               ; (a spare byte as the slot index)
.slot:
    ld a, [wBCount]
    ld hl, wStep
    cp [hl]
    jr z, .trim
    ld a, [wStep]
    call ReadEntry
    call ValidateEntry
    ld a, [wBarDirty]
    or a
    jr z, .invalid
    ld a, [wBValid]
    inc a
    ld [wBValid], a
    ld a, [wEoff]
    ld hl, wNext
    cp [hl]
    jr nz, .move
    inc hl
    ld a, [wEoff + 1]
    cp [hl]
    jr z, .placed
.move:
    call MoveSlotDown
    ld a, [wNext]
    ld [wEoff], a
    ld a, [wNext + 1]
    ld [wEoff + 1], a
    ld a, [wStep]
    call WriteEntry
.placed:
    ld a, [wNext]
    ld hl, wElen
    add a, [hl]
    ld [wNext], a
    inc hl
    ld a, [wNext + 1]
    adc a, [hl]
    ld [wNext + 1], a
    jr .next
.invalid:
    xor a
    ld [wEoff], a
    ld [wEoff + 1], a
    ld [wElen], a
    ld [wElen + 1], a
    ld [wEhash], a
    ld [wEhash + 1], a
    ld [wEsum], a
    ld [wEsum + 1], a
    ld a, [wBDropped]
    inc a
    ld [wBDropped], a
    ld a, [wStep]
    call WriteEntry
.next:
    ld a, [wStep]
    inc a
    ld [wStep], a
    jp .slot
.trim:
    ld a, [wBCount]
    or a
    jr z, .write
    dec a
    ld [wStep], a
    call ReadEntry
    ld a, [wEsum]
    or a
    jr nz, .write
    ld a, [wElen]
    or a
    jr nz, .write
    ld a, [wStep]
    ld [wBCount], a
    jr .trim
.write:
    call WriteHeader
    ret

; The slot at wEoff (wElen bytes) down to wNext.
MoveSlotDown:
    ld a, [wNext]
    ld [wDest], a
    ld a, [wNext + 1]
    ld [wDest + 1], a
.move:
    ld a, [wEoff]
    ld l, a
    ld a, [wEoff + 1]
    ld h, a
    call SramAddr
    ld a, [wDest]
    ld e, a
    ld a, [wDest + 1]
    ld d, a
    call SramAddr2             ; HL = the source, DE = the window of the dest
    ret

; Not used: S21's arena holds one slot and a re-bake reformats. Kept as a stub
; so CheckAndCompact's `.move` path cannot silently corrupt: it never runs (a
; single slot is always already at wNext).
SramAddr2:
    ret

ValidateArena:
    ld hl, DIR_LINEAR
    call SramAddr
    ld a, [hl+]
    cp MAGIC0
    jr nz, .fresh
    ld a, [hl+]
    cp MAGIC1
    jr nz, .fresh
    ld a, [hl+]
    cp MAGIC2
    jr nz, .fresh
    ld a, [hl+]
    cp MAGIC3
    jr nz, .fresh
    ld a, [hl+]
    cp DIR_VERSION
    jr nz, .fresh
    ld a, [hl+]
    cp MAX_SLOTS + 1
    jr nc, .fresh
    ld [wBCount], a
    call CheckAndCompact
    ret
.fresh:
    call FormatArena
    ret

; ===========================================================================
; The bake.

SECTION "Bake", ROM0

; wNext + CHORD_STORED must stay before the directory.
BakeBegin:
    call FormatArena
    ld a, [wBakeSrc]
    or a
    jr nz, .built
    ld a, (CHORD_STORED & $FF)
    ld [wElen], a
    ld a, (CHORD_STORED >> 8)
    ld [wElen + 1], a
    ld a, LOW(BAR_STEP)
    ld [wBarStep], a
    ld a, HIGH(BAR_STEP)
    ld [wBarStep + 1], a
    ld a, (CHORD_HASH & $FF)
    ld [wBakeHash], a
    ld a, (CHORD_HASH >> 8)
    ld [wBakeHash + 1], a
    ld a, LOW(ChordHeader)
    ld [wHdrPtr], a
    ld a, HIGH(ChordHeader)
    ld [wHdrPtr + 1], a
    jr .sized
.built:                         ; the builder's records: the slot is the 16-byte header and total / 2 bytes
    ld a, B_BANK
    ld [ROMB], a
    call BuiltGeometry
    ld a, 1
    ld [ROMB], a
.sized:
    ld a, [wNext]
    ld e, a
    ld a, [wNext + 1]
    ld d, a
    ld a, [wElen]
    ld l, a
    ld a, [wElen + 1]
    ld h, a
    add hl, de
    ld a, h
    cp DIR_HI
    jp c, .fits
    jp nz, .no
    ld a, l
    or a
    jp nz, .no
.fits:
    ld a, [wNext]
    ld [wEoff], a
    ld a, [wNext + 1]
    ld [wEoff + 1], a
    ld a, [wBakeHash]
    ld [wEhash], a
    ld a, [wBakeHash + 1]
    ld [wEhash + 1], a
    xor a
    ld [wEsum], a
    ld [wEsum + 1], a
    ld a, 1
    ld [wBCount], a
    xor a
    call WriteEntry
    call WriteHeader
    ; the packed header into the slot, summed
    ld a, [wEoff]
    ld l, a
    ld a, [wEoff + 1]
    ld h, a
    call SramAddr
    ld a, [wHdrPtr]
    ld e, a
    ld a, [wHdrPtr + 1]
    ld d, a
    ld b, PAYLOAD
    xor a
    ld [wCsum], a
    ld [wCsum + 1], a
.hdr:
    ld a, [de]
    inc de
    ld [hl+], a
    ld c, a
    ld a, [wCsum]
    add a, c
    ld [wCsum], a
    ld a, [wCsum + 1]
    adc a, 0
    ld [wCsum + 1], a
    dec b
    jr nz, .hdr
    ; the payload's destination
    ld a, [wEoff]
    add PAYLOAD
    ld [wDest], a
    ld a, [wEoff + 1]
    adc a, 0
    ld [wDest + 1], a
    ; the bake's state
    xor a
    ld [wN], a
    ld [wN + 1], a
    ld [wPeak], a
    ld [wPeak + 1], a
    ld [wFill], a
    ld [wBar], a
    ld [wBarTick], a
    ld [wBarTick + 1], a
    ld [wBarDirty], a
    ld a, $FF
    ld [wPend], a
    ld a, [RunNotes]
    ld [wNotes], a
    ld a, [RunVoice2]
    ld [wTwo], a
    ld a, [wBakeSrc]
    or a
    jr z, .chordSet
    ld a, [wBNotes]             ; a built chord: its own note and voice count
    ld [wNotes], a
    ld a, [wBPatch]
    dec a
    ld [wTwo], a
.chordSet:
    ld a, [RunCtrl]
    ld [wCtrl], a
    ld b, a
    xor a
    ld [wKernel], a
    ld a, b
    cp 16
    jr nz, .noKernel            ; the block is one envelope step: Ctrl 16
    ld a, [RunKernel]
    ld [wKernel], a
.noKernel:
    call LoadChord
    call BuildIdxTables
    call ComputeSettle
    ld de, HEAD_SAMPLES         ; pass 1 renders every block below wHead: the first 1,024 samples,
    ld a, [RunHead]
    or a
    jr z, .headSet
    ld a, [wSettle]             ; or with RunHead 1 up to the settle point, while the envelopes still move
    ld e, a
    ld a, [wSettle + 1]
    ld d, a
    ld a, e
    sub a, LOW(HEAD_SAMPLES)
    ld a, d
    sbc a, HIGH(HEAD_SAMPLES)
    jr nc, .headSet
    ld de, HEAD_SAMPLES         ; never fewer than the first 1,024 samples
.headSet:
    ld a, e
    ld [wHead], a
    ld a, d
    ld [wHead + 1], a
    call ComputeEvents
    call NextEvent
    xor a
    ld [wFast], a
    ld [wPast], a
    ld [wRelDone], a
    ld [wTblReady], a
    ld [wSkip], a
    ld [wBulk], a
    ld a, [RunPeak]
    or a
    jr z, .measure
    ld a, LOW(CHORD_PEAK)
    ld [wPeak], a
    ld a, HIGH(CHORD_PEAK)
    ld [wPeak + 1], a
    jp ScaleBegin
.measure:
    ld a, 1
    ld [wPhase], a
    ret
.no:
    ld a, 64
    ld [wStatus], a
    ret

; One sample: the release at wHold, the render, then the step S18 takes after
; each sample at Ctrl 1. Z when wN reaches wTotal.
RenderOne:
    ld a, [wFast]
    or a
    jr nz, .fastKernel
    call RenderChord
    jr .rendered
.fastKernel:
    call RenderChordFast
.rendered:
    ld a, [wN]
    inc a
    ld [wN], a
    jr nz, .noCarry
    ld a, [wN + 1]
    inc a
    ld [wN + 1], a
.noCarry:
    ld a, [wN]
    ld hl, wTotal
    cp [hl]
    jr nz, .more
    inc hl
    ld a, [wN + 1]
    cp [hl]
    ret z                       ; Z: done
.more:
    ld a, [wFast]
    or a
    jr nz, .noStep              ; the envelopes hold: nothing to step
    ld a, [wCtrl]
    dec a
    ld b, a
    ld a, [wN]
    and b
    jr nz, .noStep              ; the envelopes step every wCtrl samples (a power of two)
    call StepAll
.noStep:
    or 1                        ; NZ: not done
    ret

; A = the level -> the packed block, flushing every 16 bytes to SRAM.
PackLevel:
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
    ld c, a
    ld a, $FF
    ld [wPend], a               ; the byte is complete: the next level is a high nibble again
    ld a, [wFill]
    ld e, a
    ld d, 0
    ld hl, wBlock
    add hl, de
    ld a, c
    ld [hl], a
    ld a, [wCsum]
    add a, c
    ld [wCsum], a
    ld a, [wCsum + 1]
    adc a, 0
    ld [wCsum + 1], a
    ld a, [wFill]
    inc a
    ld [wFill], a
    cp BLOCK
    ret nz
PackFlush:                      ; writes the wFill bytes of wBlock (BLOCK of them, or the last part at the end)
    ld a, [wFill]
    ld b, a
    ld c, a
    xor a
    ld [wFill], a
    ld a, $FF
    ld [wPend], a
    ld a, [wDest]
    ld l, a
    ld a, [wDest + 1]
    ld h, a
    push bc
    call SramAddr
    pop bc
    ld de, wBlock
.flush:
    ld a, [de]
    inc de
    ld [hl+], a
    dec b
    jr nz, .flush
    ld a, [wDest]
    add a, c
    ld [wDest], a
    ld a, [wDest + 1]
    adc a, 0
    ld [wDest + 1], a
    ret

; One sample of the bake, whichever pass it is in.
BakeStep:
    ld a, [wPhase]
    cp 1
    jr z, .peak
    cp 2
    jp z, .pack
    cp 4
    jp z, .scale
    cp 5
    jp z, SliceBuild
    ret
.peak:
    ld a, [wKernel]
    or a
    jp nz, BlockStep
    call SliceGate
    ret nz
    call RenderOne
    jr nz, .peakBar
    ; pass 1 is done: the peak stands, and the scaling table is built next
    jp ScaleBegin
.scale:
    ld a, 127
    ld [wPrevT], a              ; the step that ends the phase also loads the chord (twelve divisions)
    call ScaleQuant             ; the level of the sum in wSum
    ld b, a
    ld a, [wScalePtr]
    ld l, a
    ld a, [wScalePtr + 1]
    ld h, a
    ld a, b
    ld [hl+], a
    ld a, l
    ld [wScalePtr], a
    ld a, h
    ld [wScalePtr + 1], a
    ld a, [wSum]
    add 1
    ld [wSum], a
    ld a, [wSum + 1]
    adc a, 0
    ld [wSum + 1], a
    ld a, [wRange]
    ld c, a
    ld a, [wRange + 1]
    ld b, a
    inc bc
    ld a, [wSum]
    cp c
    ret nz
    ld a, [wSum + 1]
    cp b
    ret nz
    ; the table is complete: pass 2 starts from the first sample
.scaleDone:
    ld a, 2
    ld [wPhase], a
    xor a
    ld [wN], a
    ld [wN + 1], a
    ld [wFill], a
    ld a, $FF
    ld [wPend], a
    xor a
    ld [wFast], a
    ld [wPast], a
    ld [wRelDone], a
    ld a, 127
    ld [wPrevT], a              ; pass 2's first samples are the dearest
    call LoadChord
    call NextEvent
    ret
.peakBar:
    call PeakTrack
    call BarSample
    ret
.pack:
    ld a, [wKernel]
    or a
    jp nz, BlockStep
    call SliceGate
    ret nz
    call RenderOne
    push af                     ; its Z (the last sample) must survive the scale and the pack
    call ScaleLookup
    call PackLevel
    pop af
    jr nz, .packBar
.packDone:
    ld a, [wFill]               ; a last part of a block (a total that is not a whole number of them) is not yet written
    or a
    call nz, PackFlush
    ; pass 2 is done: publish the checksum, then the length and the header
    ld a, 3
    ld [wPhase], a
    ld a, [wCsum]
    ld [wEsum], a
    ld a, [wCsum + 1]
    ld [wEsum + 1], a
    xor a
    call WriteEntry
    ld a, [wNext]
    ld hl, wElen
    add a, [hl]
    ld [wNext], a
    inc hl
    ld a, [wNext + 1]
    adc a, [hl]
    ld [wNext + 1], a
    call WriteHeader
    ld a, BAR_CELLS             ; the last sample takes no BarSample: the bar ends with the bake
    ld [wBar], a
    ld a, 1
    ld [wBarDirty], a
    ld [wBakeDone], a
    ret
.packBar:
    call BarSample
    ld a, [RunPeak]             ; with no pass 1 a sample counts twice, so the bar still ends with the bake
    or a
    ret z
    call BarSample
    ret

; wSum -> A = the level, from the table ScaleBegin and the scale phase built.
ScaleLookup:
    ld a, [wSum]
    ld l, a
    ld a, [wSum + 1]
    ld h, a
    ld a, [wScaleBase]
    ld e, a
    ld a, [wScaleBase + 1]
    ld d, a
    add hl, de
    ld a, [hl]
    ret

; The scaling table from 15 thresholds. A sum s reads level clamp((floor(127 s / peak) + 136) >> 4, 0, 15), so level
; L begins at the first s with 127 s >= (16 L - 136) peak, i.e. s = ceil((16 L - 136) peak / 127). Each level fills
; the table from where the last stopped up to the next level's threshold.
ScaleFill:
    ld a, [wRange]
    ld l, a
    ld a, [wRange + 1]
    ld h, a
    add hl, hl
    inc hl
    ld de, ScaleTable
    add hl, de
    ld a, l
    ld [wThEnd], a
    ld a, h
    ld [wThEnd + 1], a          ; the table's end: ScaleTable + 2 range + 1
    ld a, LOW(ScaleTable)
    ld [wThPtr], a
    ld a, HIGH(ScaleTable)
    ld [wThPtr + 1], a
    xor a
    ld [wThL], a
.level:
    ld a, [wThL]
    cp 15
    jr nz, .threshold
    ld a, [wThEnd]              ; the top level runs to the table's end
    ld l, a
    ld a, [wThEnd + 1]
    ld h, a
    jr .fill
.threshold:
    swap a
    sub a, 120                  ; k = 16 L - 120: the numerator of level L + 1's threshold, signed
    ld b, 0
    bit 7, a
    jr z, .positive
    cpl
    inc a
    ld b, 1                     ; B = 1: k is negative, A = |k|
.positive:
    ld c, a
    ld a, [wPeak]
    ld e, a
    ld a, [wPeak + 1]
    ld d, a
    ld hl, 0
    ld a, c
    or a
    jr z, .product
.multiply:
    add hl, de                  ; HL = |k| * peak
    dec c
    jr nz, .multiply
.product:
    ld a, b
    or a
    jr nz, .divide
    ld de, 126                  ; a positive k rounds up: (m + 126) / 127
    add hl, de
.divide:
    ld de, 127
    push bc                     ; Div16 uses B
    call Div16                  ; HL = |threshold|
    pop bc
    ld a, [wScaleBase]
    ld e, a
    ld a, [wScaleBase + 1]
    ld d, a
    ld a, b
    or a
    jr nz, .below
    add hl, de                  ; the sum's entry: ScaleTable + range + threshold
    jr .clamp
.below:
    ld a, e
    sub a, l
    ld l, a
    ld a, d
    sbc a, h
    ld h, a                     ; or minus it, for a negative threshold
.clamp:
    ld a, [wThPtr]
    ld e, a
    ld a, [wThPtr + 1]
    ld d, a
    ld a, l
    sub a, e
    ld a, h
    sbc a, d
    jr nc, .notBefore
    ld h, d
    ld l, e                     ; not before where the last level stopped
.notBefore:
    ld a, [wThEnd]
    ld e, a
    ld a, [wThEnd + 1]
    ld d, a
    ld a, e
    sub a, l
    ld a, d
    sbc a, h
    jr nc, .fill
    ld h, d
    ld l, e                     ; nor past the table
.fill:
    ld a, [wThPtr]
    ld e, a
    ld a, [wThPtr + 1]
    ld d, a
    ld a, [wThL]
    ld b, a
.write:
    ld a, e
    cp l
    jr nz, .put
    ld a, d
    cp h
    jr z, .written
.put:
    ld a, b
    ld [de], a
    inc de
    jr .write
.written:
    ld a, e
    ld [wThPtr], a
    ld a, d
    ld [wThPtr + 1], a
    ld a, [wThL]
    cp 15
    ret z
    inc a
    ld [wThL], a
    jp .level

; Phase 4's start: wSum runs -peak..peak, each entry stored once.
ScaleBegin:
    ld a, 4
    ld [wPhase], a
    ld a, [wKernel]             ; the block kernel's table covers every sum the notes can make (127 a note), so a
    or a                        ; peak that is only an estimate can never index past it
    jr nz, .bound
    ld a, [wPeak]
    ld [wRange], a
    ld a, [wPeak + 1]
    ld [wRange + 1], a
    jr .have
.bound:
    ld a, [wNotes]
    ld b, a
    ld hl, 0
    ld de, 127
.mul:
    add hl, de
    dec b
    jr nz, .mul
    ld a, l
    ld [wRange], a
    ld a, h
    ld [wRange + 1], a
.have:
    ld a, [wRange]
    ld e, a
    ld a, [wRange + 1]
    ld d, a
    ld hl, ScaleTable
    add hl, de
    ld a, l
    ld [wScaleBase], a
    ld a, h
    ld [wScaleBase + 1], a
    ld a, [wKernel]
    or a
    jr z, .stepwise
    call ScaleFill              ; the block kernel: the whole table at once, from 15 thresholds
    jp BakeStep.scaleDone
.stepwise:
    ld a, LOW(ScaleTable)
    ld [wScalePtr], a
    ld a, HIGH(ScaleTable)
    ld [wScalePtr + 1], a
    xor a
    sub a, e
    ld [wSum], a
    ld a, 0
    sbc a, d
    ld [wSum + 1], a
    ret

; A sample counts toward the bar; every BAR_STEP samples fills one more cell.
BarSample:
    ld a, [wBarTick]
    add 1
    ld [wBarTick], a
    ld a, [wBarTick + 1]
    adc a, 0
    ld [wBarTick + 1], a
    ld a, [wBarTick]
    ld e, a
    ld a, [wBarTick + 1]
    ld d, a
    ld a, [wBarStep]
    ld l, a
    ld a, [wBarStep + 1]
    ld h, a
    ld a, e
    sub a, l
    ld a, d
    sbc a, h
    ret c
    ; one cell more
    ld a, [wBarTick]
    sub a, l
    ld [wBarTick], a
    ld a, [wBarTick + 1]
    sbc a, h
    ld [wBarTick + 1], a
    ld a, [wBar]
    cp BAR_CELLS
    ret nc
    inc a
    ld [wBar], a
    ld a, 1
    ld [wBarDirty], a
    ret

; ===========================================================================
; The stream: S20's SRAM reload, with the note engine on top.

SECTION "Stream", ROM0

; wPos + header -> wLoopStart, wLoopEnd, wEnd (bytes, from the packed header).
ComputeLoop:
    ld a, [wHdr + 4]
    ld e, a
    ld a, [wHdr + 5]
    ld d, a
    srl d
    rr e
    ld a, [wPos]
    add a, e
    ld [wLoopStart], a
    ld a, [wPos + 1]
    adc a, d
    ld [wLoopStart + 1], a
    ld a, [wHdr + 6]
    ld e, a
    ld a, [wHdr + 7]
    ld d, a
    srl d
    rr e
    ld a, [wLoopStart]
    add a, e
    ld [wLoopEnd], a
    ld a, [wLoopStart + 1]
    adc a, d
    ld [wLoopEnd + 1], a
    ld a, [wHdr + 8]
    ld e, a
    ld a, [wHdr + 9]
    ld d, a
    srl d
    rr e
    ld a, [wPos]
    add a, e
    ld [wEnd], a
    ld a, [wPos + 1]
    adc a, d
    ld [wEnd + 1], a
    ret

SramReadBlock:
    call SramAddr
.loop:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .loop
    ret

; A = the slot: its entry's packed header into wHdr, the loop bounds, and the
; window at the payload's start. A missing slot leaves wPlaying at 0.
PlaySlot:
    ld hl, wBCount
    cp [hl]
    jr nc, .none
    call ReadEntry
    ld a, [wEsum]
    or a
    jr z, .none
    ld a, [wElen]
    or a
    jr z, .none
    ld a, [wEoff]
    ld l, a
    ld a, [wEoff + 1]
    ld h, a
    ld de, wHdr
    ld b, PAYLOAD
    call SramReadBlock
    ld a, [wEoff]
    add PAYLOAD
    ld [wPos], a
    ld a, [wEoff + 1]
    adc a, 0
    ld [wPos + 1], a
    call ComputeLoop
    ld a, [wPos]
    ld l, a
    ld a, [wPos + 1]
    ld h, a
    call SramSeek
    ret
.none:
    xor a
    ld [wPlaying], a
    ret

TriggerWave:
    xor a
    ldh [rNR30], a
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR33]
    ldh [rNR33], a
    ld a, [wNR34]
    ldh [rNR34], a
    ret

; wPos += 16, wLeft -= 16; at wLoopEnd the last slice falls into the tail, an
; earlier one wraps; at wEnd the note is off.
SramConsume:
    ld a, [wPos]
    add BLOCK
    ld [wPos], a
    ld a, [wPos + 1]
    adc a, 0
    ld [wPos + 1], a
    ld a, [wLeft]
    sub BLOCK
    ld [wLeft], a
    ld a, [wLeft + 1]
    sbc a, 0
    ld [wLeft + 1], a
    ld a, [wPos]
    ld hl, wEnd
    cp [hl]
    jr nz, .notEnd
    inc hl
    ld a, [wPos + 1]
    cp [hl]
    jr nz, .notEnd
    call NoteOff
    ret
.notEnd:
    ld a, [wPos]
    ld hl, wLoopEnd
    cp [hl]
    jr nz, .done
    inc hl
    ld a, [wPos + 1]
    cp [hl]
    jr nz, .done
    ld a, [wSlices]
    or a
    jr z, .done
    dec a
    ld [wSlices], a
    jr nz, .wrap
    ret                         ; the last slice: the tail starts here
.wrap:
    ld a, [wLoopStart]
    ld [wPos], a
    ld a, [wLoopStart + 1]
    ld [wPos + 1], a
    ld a, [wPos]
    ld l, a
    ld a, [wPos + 1]
    ld h, a
    call SramSeek
.done:
    ret

NoteOff:
    xor a
    ld [wPlaying], a
    ldh [rNR30], a
    ld a, 1
    ld [wNoteDone], a
    ret

; At the block boundary, move to the next bank when the last block ended one.
SramAdvance:
    ld a, [wLeft]
    or a
    jr nz, .ret
    ld a, [wLeft + 1]
    or a
    jr nz, .ret
    ld a, [wSrcBank]
    inc a
    and $03
    ld [wSrcBank], a
    ld [SRAM_BANK], a
    ld a, $00
    ld [wWin], a
    ld a, $A0
    ld [wWin + 1], a
    xor a
    ld [wLeft], a
    ld a, $20
    ld [wLeft + 1], a
.ret:
    ret

; A = a pattern step: its pitch and timer period, the stream from the chord's
; prefix, and wSlices. Callable from the timer ISR.
StartNote:
    ld [wStep], a
    add a, a
    add a, a                    ; 4 bytes a step
    ld e, a
    ld d, 0
    ld hl, PitchTable
    add hl, de
    ld a, [hl+]
    ld [wNR33], a
    ld a, [hl+]
    ld [wNR34], a
    ld a, [hl+]
    ld [wTac], a
    ld a, [hl+]
    ld [wTma], a
    ldh [rTMA], a
    xor a
    ldh [rTIMA], a
    xor a
    ld [wNoteDone], a
    ld [wRestore], a
    ld a, NOTE_SLICES
    ld [wSlices], a
    xor a
    call PlaySlot
    ld a, 1
    ld [wPlaying], a
    ret

; The scripted note's countdown, at a block boundary.
NoteTick:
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
    jr nz, .done
    ld a, 1
    ld [wRestore], a
    ld a, [wNoteAct]
    cp 2
    jr z, .next
    ; 1: jump to the tail now
    xor a
    ld [wSlices], a
    ld a, [wLoopEnd]
    ld [wPos], a
    ld a, [wLoopEnd + 1]
    ld [wPos + 1], a
    ld a, [wPos]
    ld l, a
    ld a, [wPos + 1]
    ld h, a
    call SramSeek
    ret
.next:
    ld a, [RunStep2]
    call StartNote
    ld a, NOTE_SLICES
    ld [wSlices], a
    ret
.done:
    ret

; ---------------------------------------------------------------------------
; The two interrupts.

TimerISR:
    push af
    push bc
    push de
    push hl
    ld a, [wStepNow]
    or a
    jr z, .noStep
    xor a
    ld [wStepNow], a
    ld a, [wStep]
    inc a
    and $0F
    call StartNote
.noStep:
    call NoteTick
    ld a, [wPlaying]
    or a
    jr z, .out
    call SramAdvance
    ld a, [wWin]
    ld l, a
    ld a, [wWin + 1]
    ld h, a
    xor a
    ldh [rNR30], a
    ld c, $30
    REPT BLOCK
        ld a, [hl+]
        ldh [c], a
        inc c
    ENDR
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR34]
    ldh [rNR34], a
    ld a, l
    ld [wWin], a
    ld a, h
    ld [wWin + 1], a
    call SramConsume
.out:
    pop hl
    pop de
    pop bc
    pop af
    reti

VBlankISR:
    push af
    push bc
    push de
    push hl
    ld a, [wUiMode]
    or a
    jr nz, .play
    ; the bake: this frame's slice, and the bar
    ldh a, [rDIV]
    ld [wDivStart], a
    ld a, 1
    ld [wSliceLeft], a
    ld a, [wBarDirty]
    or a
    jr z, .out
    xor a
    ld [wBarDirty], a
    ld a, [wBar]
    cp BAR_CELLS + 1
    jr nc, .out
    ; cells 0..wBar-1 are the bar
    ld hl, $9800
    ld b, BAR_CELLS
    ld c, 0
.fill:
    ld a, [wBar]
    cp c
    jr c, .empty
    ld a, TILE_BAR
    jr .put
.empty:
    xor a
.put:
    ld [hl+], a
    inc c
    dec b
    jr nz, .fill
    jr .out
.play:
    call PlayTick
.out:
    pop hl
    pop de
    pop bc
    pop af
    reti

; The song, the pattern's step clock and the dot, in three parts so the halt-paced
; stream can run each in its own slice (the top pitch's slice has 320 T for the app).
PlayTick:
    call PlayPulse
    call PlayNoise
    jp PlayRow

; Counts the frame; on every eighth the pulse's note.
PlayPulse:
    xor a
    ld [wSongDue], a
    ld a, [wSongOn]
    and 1
    ret z
    ld a, [wVB]
    inc a
    ld [wVB], a
    and $07
    ret nz
    ld a, [wSongPos]
    ld e, a
    ld d, 0
    ld hl, wSongPulse
    add hl, de
    ld a, [hl]
    ldh [rNR13], a
    ld a, $87
    ldh [rNR14], a
    ld a, 1
    ld [wSongDue], a
    ret

; The noise's note that goes with the pulse's, and the song's next position.
PlayNoise:
    ld a, [wSongDue]
    or a
    ret z
    ld a, [wSongPos]
    ld e, a
    ld d, 0
    ld hl, wSongNoise
    add hl, de
    ld a, [hl]
    ldh [rNR43], a
    ld a, $80
    ldh [rNR44], a
    ld a, e
    inc a
    and $0F
    ld [wSongPos], a
    ret

; The row's clear, the step clock and the dot.
PlayRow:
    ld a, [wRowDirty]
    or a
    jr z, .noRow
    xor a
    ld [wRowDirty], a
    ld hl, $9800
    ld b, BAR_CELLS
.clear:
    ld a, 0
    ld [hl+], a
    dec b
    jr nz, .clear
    ld hl, $9800
    ld a, TILE_DOT
    ld [hl], a
    jr .clock
.noRow:
    ld a, [wFrame]
    inc a
    ld [wFrame], a
    cp STEP_FRAMES
    jr c, .done
    xor a
    ld [wFrame], a
    ; move the dot, and ask the timer for the next step
    ld a, 1
    ld [wStepNow], a
    ld a, [wStep]
    inc a
    and $0F
    ld e, a
    ld d, 0
    ld hl, $9800
    add hl, de
    ld a, TILE_DOT
    ld [hl], a
    ld a, [wStep]
    ld e, a
    ld d, 0
    ld hl, $9800
    add hl, de
    ld a, 0
    ld [hl], a
.clock:
    ret
.done:
    ret

; ===========================================================================
; The UI: the LCD off at boot for one row of tiles, then the screen.

SECTION "Ui", ROM0

InitUi:
.wait:
    ldh a, [rLY]
    cp 144
    jr nz, .wait
    xor a
    ldh [rLCDC], a
    ld hl, TileData
    ld de, $8000
    ld b, 48
.tiles:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .tiles
    ld hl, $9800
    ld bc, $0400
.map:
    xor a
    ld [hl+], a
    dec bc
    ld a, b
    or c
    jr nz, .map
    ld a, $E4
    ldh [rBGP], a
    xor a
    ldh [rSCX], a
    ldh [rSCY], a
    ld a, $91
    ldh [rLCDC], a
    ret

; ===========================================================================
; The modes.

SECTION "Modes", ROM0

; IE = VBlank only; wSliceLeft is the VBlank's.
; The UI replays the baked chord without baking: the same state the bake leaves, then the mode's next act.
PlayBaked:
    xor a
    ld [wUiMode], a
    ld [wBar], a
    ld a, 1
    ld [wStatus], a
    ld a, $01
    ldh [rIE], a
    ei
    jr BakeFinished

EnterBake:
    xor a
    ld [wUiMode], a
    ld [wBar], a
    call BakeBegin
    ld a, 1
    ld [wStatus], a
    ld a, $01
    ldh [rIE], a
    ei
BakeLoop:
    call PollCancel
    jp z, BakeCancel
    ld a, [RunShare]
    or a
    jr z, .flat                 ; 0 = the modal bake: nothing else runs, so no frame budget
    ld a, [wSliceLeft]
    or a
    jr nz, .work
    halt
    jr BakeLoop
.flat:
    call BakeStep
    jr .more
.work:
    ldh a, [rDIV]
    ld [wT0], a
    call BakeStep
    ; The slice is a time budget (RunShare DIV ticks of 256 T from the frame's VBlank): another
    ; sample runs only if the ticks left cover the larger of the last two samples' cost plus two ticks, since the cost steps up at the slice's end and the pack costs every other sample more.
    ldh a, [rDIV]
    ld b, a
    ld a, [wT0]
    ld c, a
    ld a, b
    sub a, c                    ; A = this sample's ticks
    ld c, a
    ld a, [wPrevT]
    ld b, a
    ld a, c
    ld [wPrevT], a
    cp b
    jr nc, .cost
    ld c, b                     ; C = the larger of the two
.cost:
    ld a, c
    add a, 2
    ld b, a                     ; B = the cost to cover
    ldh a, [rDIV]
    ld hl, wDivStart
    sub a, [hl]
    ld c, a                     ; C = ticks spent this frame
    ld a, [RunShare]
    sub a, c
    jr c, .spent
    cp b
    jr nc, .more
.spent:
    xor a
    ld [wSliceLeft], a
.more:
    ld a, [wBakeDone]
    or a
    jr z, BakeLoop
    ; the bake is done: the mode's next act
BakeFinished:
    ld a, [wMode]
    cp 1
    jr z, IdleLoop
    cp 9
    jr z, IdleLoop
    cp 10
    jp z, HaltPlay
    cp 12
    jp z, HaltPlay
    jp PlayMode

; Z when B is held. The button group is selected for the read and deselected after.
PollCancel:
    ld a, $10                   ; bit 5 low selects the buttons (A, B, Select, Start)
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    ld b, a
    ld a, $30
    ldh [rP1], a
    bit 1, b
    ret nz
    xor a
    ret

; B during a bake: drop the reserved slot (the directory's count back to 0; the next-free pointer never moved), empty
; the bar, and idle. The bake only reserved at its start and publishes at its end, so nothing else needs undoing.
BakeCancel:
    xor a
    ld [wBCount], a
    call WriteHeader
    ld a, 1
    ld [wCancelled], a
    xor a
    ld [wBar], a
    inc a
    ld [wBarDirty], a
    halt                        ; the VBlank draws the emptied bar
    nop
    ld a, [wMode]
    cp 10
    jp z, ResumeOrIdle          ; the UI's audition or full bake: back to the screen
    cp 12
    jp z, ResumeOrIdle
    jp IdleLoop

IdleLoop:
    di
    ld a, $52
    ld [wStatus], a
    halt
    jr IdleLoop

; Runs the mode's playback: A = the pitch step, B = the scripted action.
PlayMode:
    ld a, [wMode]
    cp 7
    jp z, HaltPlay              ; the halt-paced stream (halt.asm)
    di
    xor a
    ld [wNoteDone], a
    ld [wNoteAct], a
    ld [wNoteLeft], a
    ld [wUiMode], a
    inc a
    ld [wUiMode], a
    ld a, 1
    ld [wRowDirty], a
    ld a, [wMode]
    cp 2
    jr z, .pattern
    cp 3
    jr z, .held
    cp 4
    jr z, .offgrid
    cp 5
    jr z, .short
    ; 6: the chord change
    jp .change
.pattern:
    xor a
    ld [wStep], a
    ld [wFrame], a
    call StartPlayback
    jp PlayLoop
.held:
    ld a, [RunSlices]
    ld [wSlices], a
    xor a
    call StartPlayback
    jp PlayLoop
.offgrid:
    xor a
    ld [wSlices], a
    ld a, [RunCut]
    ld [wNoteLeft], a
    ld a, 1
    ld [wNoteAct], a
    xor a
    call StartPlayback
    jp PlayLoop
.short:
    xor a
    ld [wSlices], a
    ld a, [RunCut]
    ld [wNoteLeft], a
    ld a, 1
    ld [wNoteAct], a
    xor a
    call StartPlayback
    jp PlayLoop
.change:
    ld a, [RunSlices]
    ld [wSlices], a
    ld a, [RunCut]
    ld [wNoteLeft], a
    ld a, 2
    ld [wNoteAct], a
    xor a
    call StartPlayback
    jp PlayLoop

; A = the pitch step. Sets the note up and starts the timer, which is what makes
; the stream live (StartNote sets wPlaying and the window).
StartPlayback:
    call StartNote
    ; the first block by hand, since the timer's first interrupt is a period away
    ld a, [wWin]
    ld l, a
    ld a, [wWin + 1]
    ld h, a
    ld c, $30
    REPT BLOCK
        ld a, [hl+]
        ldh [c], a
        inc c
    ENDR
    ld a, l
    ld [wWin], a
    ld a, h
    ld [wWin + 1], a
    call SramAdvance
    call SramConsume
    call TriggerWave
    ld a, [wTma]
    ldh [rTMA], a
    xor a
    ldh [rTIMA], a
    ld a, [wTac]
    ldh [rTAC], a
    ld a, $05
    ldh [rIE], a
    ei
    ret

PlayLoop:
    halt
    ld a, [wNoteDone]
    or a
    jr z, PlayLoop
    jp IdleLoop

; ===========================================================================
; Boot.

SECTION "Start", ROM0

CopySongToWram:
    ld hl, SongPulseRom
    ld de, wSongPulse
    ld b, 16
    call CopyRomToWram
    ld hl, SongNoiseRom
    ld de, wSongNoise
    ld b, 16
    call CopyRomToWram
    ret

CopyRomToWram:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, CopyRomToWram
    ret

InitRate:
    ld a, $00
    ld [wNR33], a
    ld a, $87
    ld [wNR34], a
    xor a
    ld [wTma], a
    ld a, $06
    ld [wTac], a
    ret

; Slot 0 is this patch when its hash and length say so (the boot validator has
; already dropped an invalid entry).
CheckCache:
    xor a
    ld [wCached], a
    ld a, [wBCount]
    or a
    ret z
    xor a
    call ReadEntry
    ld a, [wEhash]
    cp (CHORD_HASH & $FF)
    ret nz
    ld a, [wEhash + 1]
    cp (CHORD_HASH >> 8)
    ret nz
    ld a, [wElen]
    cp (CHORD_STORED & $FF)
    ret nz
    ld a, [wElen + 1]
    cp (CHORD_STORED >> 8)
    ret nz
    ld a, 1
    ld [wCached], a
    ret

Start:
    di
    ld sp, $E000
    ld a, $80
    ldh [rNR52], a
    ld a, $77
    ldh [rNR50], a
    ld a, $FF
    ldh [rNR51], a
    ld a, $20
    ldh [rNR32], a
    xor a
    ldh [rNR30], a
    ld a, [RunSong]             ; the pulse only has a voice for the song; with none it is off (a DAC off also ends the
    and 1                       ; boot ROM's chime, which would otherwise sound on, a steady tone, under the wave voice)
    jr z, .pulseVol
    ld a, $A2
.pulseVol:
    ldh [rNR12], a
    ld a, $80
    ldh [rNR42], a
    ld a, [RunMode]
    ld [wMode], a
    ld a, [RunSong]
    and 1
    ld [wSongOn], a
    xor a
    ld [wPlaying], a
    ld [wNoteDone], a
    ld [wBakeDone], a
    ld [wCancelled], a
    ld [wBakeSrc], a
    ld [wUiActive], a
    ld [wPhase], a
    ld [wVB], a
    ld [wSongPos], a
    ld [wStep], a
    ld [wFrame], a
    ld [wStepNow], a
    ld [wNoteLeft], a
    ld [wNoteAct], a
    ld [wRestore], a
    ld [wBar], a
    call ValidateArena
    call CheckCache
    call InitUi
    call InitRate
    call CopySongToWram
    ld a, [wMode]
    cp 8
    ld hl, BuildMode            ; S23's record builder test (include/records.asm)
    jp z, ToBank15
    cp 9
    ld hl, BakeBuiltMode        ; bake the builder's records
    jp z, ToBank15
    cp 10
    jp z, ToBank15              ; the audition: the same, then play the slot with the placeholder envelope
    cp 11
    jp z, UiEntry               ; the prototype UI (include/ui.asm)
    cp 1
    jp c, IdleLoop
    cp 2
    jp nc, .maybeBake
    jp EnterBake                ; 1: bake
.maybeBake:
    ld a, [wCached]
    or a
    jp nz, PlayMode             ; a cached cart skips the bake
    jp EnterBake

INCLUDE "halt.asm"

INCLUDE "block.asm"

INCLUDE "records.asm"

INCLUDE "ui.asm"
