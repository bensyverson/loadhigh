; The band's four voices: lead on pulse 1, harmony on pulse 2, bass on the
; wave channel, drums on noise. Each step, PlayStep reads every voice's byte
; in VoiceEvents (gen.inc) and starts or stops its note; a voice sitting out
; is skipped and kept silent.

include "hardware.inc"

DEF EV_NONE EQU $FF
DEF EV_OFF EQU $FE

DEF LEAD_DUTY EQU $80           ; half: the square-wave glyph
DEF LEAD_ENV EQU $F3            ; full volume, fading: a pluck
DEF HARM_DUTY EQU $40           ; a quarter: the narrow-pulse glyph
DEF HARM_ENV EQU $90            ; steady, quieter
DEF WAVE_FULL EQU $20           ; NR32: full volume
DEF CH_ON EQU $80               ; NRx4 trigger; NR30 DAC on

SECTION "Sound", ROM0

SoundInit::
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
	jp SilenceAll

; Starts or stops every voice's note for wStep.
PlayStep::
	ld a, [wStep]
	ld e, a
	ld d, 0
	ld b, 0
.voice
	ld a, b
	call VoiceMuted
	jr nz, .next
	ld hl, VoiceEvents
	add hl, de
	ld a, b
	swap a                      ; voice * 16
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	cp EV_NONE
	jr z, .next
	push bc
	push de
	ld c, a
	ld hl, OnOff
	cp EV_OFF
	jr nz, .on
	ld hl, OnOff + 8
.on
	ld a, b
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hli]
	ld h, [hl]
	ld l, a
	ld a, c
	call .jump
	pop de
	pop bc
.next
	inc b
	ld a, b
	cp 4
	jr nz, .voice
	ret
.jump
	jp hl

; A = voice: NZ if it sits out.
VoiceMuted:
	push bc
	inc a
	ld b, a
	ld a, [wMuted]
.shift
	dec b
	jr z, .bit
	rrca
	jr .shift
.bit
	and 1
	pop bc
	ret

OnOff:
	dw LeadOn, HarmOn, BassOn, DrumOn
	dw LeadOff, HarmOff, BassOff, DrumOff

; A = scale degree -> DE = its period.
PeriodOf:
	add a
	ld hl, Periods
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hli]
	ld e, a
	ld d, [hl]
	ret

LeadOn:
	call PeriodOf
	ld a, LEAD_DUTY
	ldh [rNR11], a
	ld a, LEAD_ENV
	ldh [rNR12], a
	ld a, e
	ldh [rNR13], a
	ld a, d
	or CH_ON
	ldh [rNR14], a
	ret

HarmOn:
	call PeriodOf
	ld a, HARM_DUTY
	ldh [rNR21], a
	ld a, HARM_ENV
	ldh [rNR22], a
	ld a, e
	ldh [rNR23], a
	ld a, d
	or CH_ON
	ldh [rNR24], a
	ret

BassOn:
	call PeriodOf
	ld a, CH_ON
	ldh [rNR30], a
	xor a
	ldh [rNR31], a
	ld a, WAVE_FULL
	ldh [rNR32], a
	ld a, e
	ldh [rNR33], a
	ld a, d
	or CH_ON
	ldh [rNR34], a
	ret

; A = lane: 0 kick, 1 snare, 2 hat.
DrumOn:
	ld e, a
	ld d, 0
	ld hl, DrumEnv
	add hl, de
	ld a, [hl]
	ldh [rNR42], a
	ld hl, DrumPoly
	add hl, de
	ld a, [hl]
	ldh [rNR43], a
	xor a
	ldh [rNR41], a
	ld a, CH_ON
	ldh [rNR44], a
	ret

DrumEnv:
	db $F1, $C2, $71
DrumPoly:
	db $72, $52, $10

; A zero envelope turns a channel's DAC, and so the channel, off.
LeadOff:
	xor a
	ldh [rNR12], a
	ret
HarmOff:
	xor a
	ldh [rNR22], a
	ret
BassOff:
	xor a
	ldh [rNR30], a
	ret
DrumOff:
	xor a
	ldh [rNR42], a
	ret

; A = voice: silences it.
SilenceVoice::
	add a
	add 8
	ld hl, OnOff
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hli]
	ld h, [hl]
	ld l, a
	jp hl

SilenceAll::
	call LeadOff
	call HarmOff
	call BassOff
	jp DrumOff

Triangle:
	db $01, $23, $45, $67, $89, $AB, $CD, $EF, $FE, $DC, $BA, $98, $76, $54, $32, $10
