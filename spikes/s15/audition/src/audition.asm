; The audition's player: walks Segments (score.asm) a step every 7.466
; frames, strikes each voice's note with its creature's handles (cast.asm),
; and on the frames between steps carries them: pulse one's slide-in, the
; wave's level steps, and every pitched voice's wobble.
;
; Voices: 0 lead on pulse one (duty a half), 1 harmony on pulse two (a
; quarter), 2 bass on the wave (a triangle), 3 drums on noise (long).

include "hardware.inc"
include "audition.inc"

DEF STEP_LEN EQU 1911           ; a step in 1/256 frames: 59.7275 fps / (120 bpm x 4 steps / 60 s) = 7.466 frames
DEF LEAD_DUTY EQU $80           ; half
DEF HARM_DUTY EQU $40           ; a quarter
DEF CH_ON EQU $80               ; NRx4 trigger; NR30 DAC on
DEF LEN_ON EQU $40              ; NRx4: the length ends the note
DEF SWEEP_DOWN EQU $08          ; NR10's way bit

; A voice's state; the creature's cast entry is copied to VS_K.
DEF VS_BASE EQU 0               ; the note's period (2 bytes)
DEF VS_GAP EQU 2                ; the period's rise to the next semitone
DEF VS_AGE EQU 3                ; frames since the strike, to 255
DEF VS_TURN EQU 4               ; the wobble's phase, 256ths of a turn
DEF VS_ACTIVE EQU 5             ; nonzero while a note is struck
DEF VS_FRESH EQU 6              ; nonzero on the strike's own frame
DEF VS_SLIDE EQU 7              ; nonzero while pulse one's sweep runs
DEF VS_LENBIT EQU 8             ; LEN_ON or 0, kept in later NRx4 writes
DEF VS_ON EQU 9                 ; nonzero: the segment casts this voice
DEF VS_K EQU 16
DEF VS_SIZE EQU 32

SECTION "Audition", ROM0

AudInit::
	ld a, $80
	ldh [rNR52], a
	ld a, $77
	ldh [rNR50], a
	ld a, $FF
	ldh [rNR51], a
	xor a
	ldh [rNR10], a
	ldh [rNR30], a              ; the wave DAC off while its RAM is written
	ld hl, Triangle
	ld c, LOW(rAUD3WAVE_0)
.wave
	ld a, [hli]
	ldh [c], a
	inc c
	ld a, c
	cp LOW(rAUD3WAVE_F) + 1
	jr nz, .wave
	call SilenceAll
	ld hl, Segments
	call LoadSegment
	ld a, 1
	ld [wStepNow], a            ; step 0 on the first frame
	ret

; One frame: a step when one is due, then the voices' later ticks.
AudTick::
	ld a, [wDone]
	and a
	ret nz
	ld a, [wStepNow]
	and a
	jr nz, .step
	ld hl, wAcc
	ld a, [hli]
	ld h, [hl]
	ld l, a
	inc h                       ; one frame more
	ld a, l
	sub LOW(STEP_LEN)
	ld e, a
	ld a, h
	sbc HIGH(STEP_LEN)
	ld d, a
	jr c, .store
	ld h, d
	ld l, e
	ld a, 1
	ld [wStepNow], a
.store
	ld a, l
	ld [wAcc], a
	ld a, h
	ld [wAcc + 1], a
	ld a, [wStepNow]
	and a
	jr z, .carry
.step
	xor a
	ld [wStepNow], a
	call DoStep
	ld a, [wDone]
	and a
	ret nz
.carry
	call CarryLead
	call CarryHarm
	jp CarryBass

; ---------------------------------------------------------------------------
; Steps and segments.

DoStep:
	ld a, [wPlay]
	ld b, a
	ld a, [wRest]
	add b
	ld b, a
	ld a, [wSegStep]
	cp b
	jr c, .inSeg
	ld hl, wSegPtr              ; the segment is over: the next
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld de, SEG_SIZE
	add hl, de
	call LoadSegment
	xor a
	ld [wSegStep], a
	ld hl, wSeg
	inc [hl]
	ld a, [wPlay]
	and a
	jr nz, .inSeg
	ld a, 1                     ; the end
	ld [wDone], a
	jp SilenceAll
.inSeg
	ld a, [wPlay]
	ld b, a
	ld a, [wSegStep]
	cp b
	jr c, .play
	call z, SilenceAll          ; the rest's first step
	jr .count
.play
	and 31
	ld [wPatStep], a
	ld a, [wV0 + VS_ON]
	and a
	jr z, .harm
	ld hl, LeadPat
	call PatEvent
	cp NONE
	call nz, StrikeLead
.harm
	ld a, [wV1 + VS_ON]
	and a
	jr z, .bass
	ld hl, HarmPat
	call PatEvent
	cp NONE
	call nz, StrikeHarm
.bass
	ld a, [wV2 + VS_ON]
	and a
	jr z, .drums
	ld hl, BassPat
	call PatEvent
	cp NONE
	call nz, StrikeBass
.drums
	ld a, [wV3 + VS_ON]
	and a
	jr z, .count
	ld hl, BeatPat
	call PatEvent
	cp NONE
	call nz, StrikeDrum
.count
	ld hl, wSegStep
	inc [hl]
	ret

; HL = a pattern -> A = its event at wPatStep.
PatEvent:
	ld a, [wPatStep]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	ret

; HL = a segment: casts the four voices and reads its lengths and label.
LoadSegment:
	ld a, l
	ld [wSegPtr], a
	ld a, h
	ld [wSegPtr + 1], a
	ld de, wV0
	call LoadVoice
	call LoadVoice
	call LoadVoice
	call LoadVoice
	ld a, [hli]
	ld [wPlay], a
	ld a, [hli]
	ld [wRest], a
	ld a, [hl]
	ld [wLabel], a
	ld a, 1
	ld [wLabelNew], a
	ret

; HL = a segment's creature byte, DE = its voice: copies the creature's cast
; entry in, or marks the voice uncast. Moves HL on a byte, DE on a voice.
LoadVoice:
	ld a, [hli]
	push hl
	push de
	ld b, a
	ld hl, VS_ACTIVE
	add hl, de
	ld [hl], 0
	ld hl, VS_ON
	add hl, de
	ld a, b
	cp NONE
	jr z, .none
	ld [hl], 1
	ld hl, VS_K
	add hl, de
	ld d, h
	ld e, l
	ld a, b
	swap a                      ; x CAST_SIZE: fewer than 16 creatures
	ld l, a
	ld h, 0
	ld bc, Cast
	add hl, bc
	ld b, CAST_SIZE
.copy
	ld a, [hli]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	jr .out
.none
	ld [hl], 0
.out
	pop de
	ld hl, VS_SIZE
	add hl, de
	ld d, h
	ld e, l
	pop hl
	ret

; A zero envelope turns a channel's DAC, and so the channel, off.
SilenceAll:
	xor a
	ldh [rNR12], a
	ldh [rNR22], a
	ldh [rNR30], a
	ldh [rNR42], a
	ld [wV0 + VS_ACTIVE], a
	ld [wV1 + VS_ACTIVE], a
	ld [wV2 + VS_ACTIVE], a
	ret

; ---------------------------------------------------------------------------
; Striking.

; A = a note (table index) -> DE = its period, B = the rise to the next.
PeriodOf:
	bit 7, a
	jr z, .notBelow
	xor a
.notBelow
	cp 72
	jr c, .inTable
	ld a, 71
.inTable
	ld l, a
	ld h, 0
	add hl, hl
	ld de, Periods
	add hl, de
	ld a, [hli]
	ld e, a
	ld a, [hli]
	ld d, a
	ld a, [hl]
	sub e
	ld b, a
	ret

; STRIKE_PULSE voice, NRx1, duty, sweeps: A = the pattern's note.
MACRO STRIKE_PULSE
	ld hl, \1 + VS_K + PU_OCTAVE
	add [hl]
	call PeriodOf
	ld hl, \1 + VS_BASE
	ld [hl], e
	inc hl
	ld [hl], d
	inc hl
	ld [hl], b                  ; VS_GAP
	xor a
	ld [\1 + VS_AGE], a
	ld [\1 + VS_TURN], a
	ld [\1 + VS_SLIDE], a
	inc a
	ld [\1 + VS_ACTIVE], a
	ld [\1 + VS_FRESH], a
	ld a, [\1 + VS_K + PU_LEN]
	and a
	ld b, 0
	jr z, .ring\@
	cpl
	inc a
	and 63                      ; NRx1 counts 64 - length
	ld b, LEN_ON
.ring\@
	or \3
	ldh [\2], a
	ld a, b
	ld [\1 + VS_LENBIT], a
IF \4
	ld a, [\1 + VS_K + PU_SWEEP]
	ldh [rNR10], a
	and a
	jr z, .plain\@
	call SlideStart
	ld a, 1
	ld [\1 + VS_SLIDE], a
.plain\@
ENDC
	ld a, [\1 + VS_K + PU_ENV]
	ldh [\2 + 1], a
	ld a, e
	ldh [\2 + 2], a
	ld a, [\1 + VS_LENBIT]
	or d
	or CH_ON
	ldh [\2 + 3], a
	ret
ENDM

StrikeLead:
	STRIKE_PULSE wV0, rNR11, LEAD_DUTY, 1
StrikeHarm:
	STRIKE_PULSE wV1, rNR21, HARM_DUTY, 0

; DE = the note's period -> DE = where the slide starts: PU_STEPS sweep
; steps back from it, so the sweep (p +- p >> shift a step) lands on it.
; A step back from p is about p -+ p >> shift + p >> 2 shift.
SlideStart:
	ld a, [wV0 + VS_K + PU_STEPS]
	and a
	ret z
	ld [wCount], a
.back
	ld a, [wV0 + VS_K + PU_SWEEP]
	and 7
	ld b, a
	ld h, d
	ld l, e
	call ShiftRight             ; p >> shift
	push hl
	call ShiftRight             ; p >> 2 shift
	add hl, de                  ; p + p >> 2 shift
	pop de
	ld a, [wV0 + VS_K + PU_SWEEP]
	and SWEEP_DOWN
	jr nz, .fromAbove
	ld a, l                     ; from below: less p >> shift
	sub e
	ld e, a
	ld a, h
	sbc d
	ld d, a
	jr .next
.fromAbove
	add hl, de                  ; from above: plus p >> shift
	ld a, h
	cp HIGH(2048)
	jr c, .fits
	ld hl, 2047
.fits
	ld d, h
	ld e, l
.next
	ld hl, wCount
	dec [hl]
	jr nz, .back
	ret

; HL >>= B; keeps B.
ShiftRight:
	ld a, b
	and a
	ret z
	ld c, a
.shift
	srl h
	rr l
	dec c
	jr nz, .shift
	ret

; A = the pattern's note.
StrikeBass:
	ld hl, wV2 + VS_K + WV_OCTAVE
	add [hl]
	call PeriodOf
	ld hl, wV2 + VS_BASE
	ld [hl], e
	inc hl
	ld [hl], d
	inc hl
	ld [hl], b
	xor a
	ld [wV2 + VS_AGE], a
	ld [wV2 + VS_TURN], a
	ldh [rNR30], a              ; off first: a DMG corrupts wave RAM on a trigger while the wave plays
	inc a
	ld [wV2 + VS_ACTIVE], a
	ld [wV2 + VS_FRESH], a
	ld a, CH_ON
	ldh [rNR30], a
	ld a, [wV2 + VS_K + WV_LEN]
	and a
	ld b, 0
	jr z, .ring
	cpl
	inc a                       ; NR31 counts 256 - length
	ld b, LEN_ON
.ring
	ldh [rNR31], a
	ld a, b
	ld [wV2 + VS_LENBIT], a
	ld a, [wV2 + VS_K + WV_LEVELS]
	ldh [rNR32], a
	ld a, e
	ldh [rNR33], a
	ld a, b
	or d
	or CH_ON
	ldh [rNR34], a
	ret

; A = the lane: 0 kick, 1 snare, 2 hat, from the creature's kit.
StrikeDrum:
	ld b, a
	add a
	add b
	ld hl, wV3 + VS_K + NS_KIT
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hli]
	ld c, a                     ; NR43
	ld a, [hli]
	ld b, a                     ; pace
	ld a, [wV3 + VS_K + NS_LEVEL]
	or b                        ; way down
	ldh [rNR42], a
	ld a, c
	ldh [rNR43], a
	ld a, [hl]
	and a
	ld b, CH_ON
	jr z, .ring
	cpl
	inc a
	and 63
	ld b, CH_ON | LEN_ON
.ring
	ldh [rNR41], a
	ld a, b
	ldh [rNR44], a
	ret

; ---------------------------------------------------------------------------
; Carrying: the frames after a strike.

; CARRY voice, NRx3, kind (0 pulse two, 1 pulse one, 2 wave), wobble field
MACRO CARRY
	ld a, [\1 + VS_ACTIVE]
	and a
	ret z
	ld hl, \1 + VS_FRESH
	ld a, [hl]
	and a
	jr z, .old\@
	ld [hl], 0
	ret
.old\@
	ld hl, \1 + VS_AGE
	inc [hl]
	jr nz, .aged\@
	dec [hl]
.aged\@
IF (\3) == 1
	ld a, [\1 + VS_SLIDE]
	and a
	jr z, .noSlide\@
	ld a, [\1 + VS_K + PU_TICKS]
	cp [hl]
	ret nz                      ; still sliding
	xor a
	ld [\1 + VS_SLIDE], a
	ld a, [\1 + VS_K + PU_SWEEP]
	and SWEEP_DOWN              ; stop the sweep but keep its way: clearing the way bit after a downward step turns the channel off
	ldh [rNR10], a
	ld hl, \1 + VS_BASE
	ld a, [hli]
	ld e, a
	ld d, [hl]
	jr .write\@
.noSlide\@
ENDC
IF (\3) == 2
	ld a, [\1 + VS_K + WV_STAGE]
	and a
	jr z, .staged\@
	ld b, a
	ld a, [hl]
	cp b
	jr nz, .second\@
	ld a, [\1 + VS_K + WV_LEVELS + 1]
	ldh [rNR32], a
	jr .staged\@
.second\@
	ld c, a
	ld a, b
	add a
	cp c
	jr nz, .staged\@
	ld a, [\1 + VS_K + WV_LEVELS + 2]
	ldh [rNR32], a
.staged\@
ENDC
	ld a, [\1 + VS_K + \4]
	and a
	ret z
	ld hl, \1
	call Wobble
.write\@
	ld a, [\1 + VS_LENBIT]
	ld b, a
	ld c, LOW(\2)
	ld a, e
	ldh [c], a
	inc c
	ld a, d
	or b
	ldh [c], a
	ret
ENDM

CarryLead:
	CARRY wV0, rNR13, 1, PU_WOBBLE
CarryHarm:
	CARRY wV1, rNR23, 0, PU_WOBBLE
CarryBass:
	CARRY wV2, rNR33, 2, WV_WOBBLE

; A = the wobble (1-3), HL = the voice -> DE = its period this frame: the
; kernel's waver turning 24/256 a frame (std.sequencer ▸ carry), but
; WOBBLE_BOOST times deeper: (WAVER - 4) << (wobble + 2) 256ths of a
; semitone, as a share of this semitone's gap. At the kernel's depth a
; pulse note at G4 or above moved at most one period unit: not heard.
DEF WOBBLE_BOOST EQU 2          ; extra left shifts: x4
Wobble:
	add WOBBLE_BOOST
	ld b, a
	push hl
	ld de, VS_TURN
	add hl, de
	ld a, [hl]
	add 24
	ld [hl], a
	swap a
	rrca
	and 7                       ; turn >> 5
	ld e, a
	ld d, 0
	ld hl, Waver
	add hl, de
	ld a, [hl]
	sub 4
	ld [wSign], a
	bit 7, a
	jr z, .abs
	cpl
	inc a
.abs
	ld c, 0
	and a
	jr z, .apply
.shl
	add a
	dec b
	jr nz, .shl
	ld c, a                     ; |offset| in 256ths of a semitone
	pop hl
	push hl
	ld de, VS_GAP
	add hl, de
	ld e, [hl]
	ld d, 0
	ld hl, 0
.mul
	add hl, de
	dec c
	jr nz, .mul
	ld c, h                     ; gap x |offset| / 256
.apply
	pop hl
	ld a, [hli]                 ; VS_BASE
	ld e, a
	ld d, [hl]
	ld a, [wSign]
	bit 7, a
	jr nz, .below
	ld a, e
	add c
	ld e, a
	ret nc
	inc d
	ret
.below
	ld a, e
	sub c
	ld e, a
	ret nc
	dec d
	ret

; ---------------------------------------------------------------------------
; Data.

; Pulse periods from C2 (the wave's from C1), a semitone apart:
; scripts/sound_periods.py's table (std.sound's PERIODS), and C#8 for the gap.
Periods:
	dw 44, 157, 263, 363, 457, 547, 631, 711, 786, 856, 923, 986
	dw 1046, 1102, 1155, 1205, 1253, 1297, 1339, 1379, 1417, 1452, 1486, 1517
	dw 1547, 1575, 1602, 1627, 1650, 1673, 1694, 1714, 1732, 1750, 1767, 1783
	dw 1798, 1812, 1825, 1837, 1849, 1860, 1871, 1881, 1890, 1899, 1907, 1915
	dw 1923, 1930, 1936, 1943, 1949, 1954, 1959, 1964, 1969, 1974, 1978, 1982
	dw 1985, 1989, 1992, 1995, 1998, 2001, 2004, 2006, 2009, 2011, 2013, 2015
	dw 2017, 2018

Waver:                          ; std.sequencer's WAVER: a triangle around 4
	db 4, 6, 8, 6, 4, 2, 0, 2

Triangle:
	db $01, $23, $45, $67, $89, $AB, $CD, $EF, $FE, $DC, $BA, $98, $76, $54, $32, $10

SECTION "Audition variables", WRAM0

wAcc: dw                        ; 1/256 frames into the step
wStepNow: db                    ; nonzero: a step this frame
wDone:: db                      ; nonzero: the audition is over
wSeg:: db                       ; the segment playing: `--until '[wSeg] == 1'`
wSegStep:: db                   ; steps into it
wSegPtr: dw
wPlay: db
wRest: db
wPatStep: db
wCount: db
wSign: db
wV0:: ds VS_SIZE                ; lead, pulse one
wV1:: ds VS_SIZE                ; harmony, pulse two
wV2:: ds VS_SIZE                ; bass, the wave
wV3:: ds VS_SIZE                ; drums, noise
