; The cast: one entry of CAST_SIZE bytes a creature, in the roster's order
; (project/2026-11-14-creature-sounds-proposal.md). Each family has its own
; handles (rulings ▸ Eighty-fourth round 4); the hat (waveform) is fixed per
; family for the audition and is not here.
;
; Units are the kernel's (crates/ldh-std/std/sound.ldh): a level 0-15; an
; envelope pace 0-7, a step every pace/64 s (0 holds); a length in 256ths
; of a second (0 rings until the next note); a wobble 0-3, the kernel's
; waver of (WAVER - 4) << wobble 256ths of a semitone; an octave in
; semitones; a noise rate 0-59 (higher is brighter), as `sound.noise` maps it.

include "audition.inc"

; PULSE level, way, pace, length, wobble, octave, slide, slide pace, slide shift, slide ticks
;   slide: SLIDE_NONE, SLIDE_UP (from below, pitch rising) or SLIDE_DOWN
;   (from above); pace 1-7 (a sweep step every pace/128 s) and shift 1-7 are
;   NR10's; ticks is how many frames the sweep runs before the program stops
;   it and sets the note's own period. The note starts as many sweep steps
;   away as the sweep makes in those ticks, so it lands on the note.
MACRO PULSE
	db FAMILY_PULSE
	db ((\1) << 4) | ((\2) << 3) | (\3)            ; NRx2
	db \4, \5, \6
	IF (\7) == SLIDE_NONE
		db 0, 0, 0
	ELSE
		db ((\8) << 4) | (((\7) == SLIDE_DOWN) << 3) | (\9)   ; NR10
		db (((\<10>) * 2143 / (\8)) + 500) / 1000             ; sweep steps in the ticks: 128 / 59.73 = 2.143 a frame at pace 1
		db \<10>
	ENDC
	ds CAST_SIZE - 8, 0
ENDM

; WAVE first, second, third, stage ticks, length, wobble, octave
;   the levels the note steps through (LV_FULL, LV_HALF, LV_QUARTER), each
;   held for stage ticks frames, the third until the note ends.
MACRO WAVE
	db FAMILY_WAVE
	db \1, \2, \3, \4, \5, \6, \7
	ds CAST_SIZE - 8, 0
ENDM

; NOISE level, then rate, fade (pace), length for kick, snare and hat.
MACRO NOISE
	db FAMILY_NOISE
	db (\1) << 4
	DRUM \2, \3, \4
	DRUM \5, \6, \7
	DRUM \8, \9, \<10>
	ds CAST_SIZE - 11, 0
ENDM

; One drum: NR43 from the kernel's rate (sound.noise), the pace, the length.
MACRO DRUM
	IF (\1) >= 56
		db 59 - (\1)
	ELSE
		db ((13 - ((\1) >> 2)) << 4) | (7 - ((\1) & 3))
	ENDC
	db \2, \3
ENDM

SECTION "Cast", ROM0

Cast::
	;      level way      pace len wob oct  slide       pace shift ticks
	PULSE  15,  ENV_DOWN, 1,   24, 0,  0,   SLIDE_NONE, 0,   0,    0    ; Froggy: a short, bright pluck
	PULSE  6,   ENV_DOWN, 5,   0,  0,  12,  SLIDE_NONE, 0,   0,    0    ; Big Miss Amelia: soft and high
	PULSE  10,  ENV_DOWN, 6,   0,  2,  0,   SLIDE_NONE, 0,   0,    0    ; Sophia: a watery waver
	PULSE  2,   ENV_UP,   2,   0,  0,  0,   SLIDE_NONE, 0,   0,    0    ; Breadcat: a swell, rising like dough
	PULSE  12,  ENV_DOWN, 0,   0,  3,  0,   SLIDE_DOWN, 2,   7,    5    ; Huggy: held, a deep waver, sliding down into the note
	PULSE  15,  ENV_DOWN, 3,   0,  0,  0,   SLIDE_UP,   1,   6,    2    ; Zoey: a bark, chirping up into the note
	;      first      second     third       stage len  wob oct
	WAVE   LV_FULL,   LV_HALF,   LV_QUARTER, 2,    40,  0,  0           ; Floppy: short, springy
	WAVE   LV_HALF,   LV_HALF,   LV_HALF,    0,    0,   0,  0           ; Cinnamon: soft and round, rings
	WAVE   LV_FULL,   LV_FULL,   LV_FULL,    0,    0,   0,  -12         ; Snowy: the deepest, full and held
	WAVE   LV_FULL,   LV_HALF,   LV_QUARTER, 5,    0,   0,  12          ; Sunny: higher, a plucked start
	WAVE   LV_QUARTER, LV_HALF,  LV_FULL,    4,    0,   2,  0           ; Beijo: a purr, swelling, wavering
	;      level  kick: rate fade len  snare: rate fade len  hat: rate fade len
	NOISE  15,    36,   1,   24,       46,   2,   0,         56,  1,   6    ; Stripey: punchy
	NOISE  10,    32,   4,   0,        40,   5,   0,         48,  3,   0    ; Chocolate: deep, soft thumps, long fades
	NOISE  8,     37,   1,   12,       50,   3,   0,         58,  1,   3    ; Jizo: light, brushed, short hats
	NOISE  15,    40,   1,   6,        52,   1,   6,         59,  1,   2    ; Ketchup: splats, very short and bright
	; A rate below about 32 is silent at first: a trigger fills the noise
	; register with ones, and the voice sounds only after 15 of its clocks
	; (a rate of 14, the kernel's kick, waits 290 ms; 32 waits 13 ms).
