; The music: a 2-bar phrase per family (32 sixteenth-note steps, looped in
; a band), and the order the audition plays them in. C major, 120 bpm.

include "audition.inc"

DEF _ EQU NONE

SECTION "Score", ROM0

; Each pattern is 32 bytes, a step each: a note (or drum lane) to strike,
; or _ to leave the voice alone. A note rings into the next unless its
; creature's length or fade ends it.

; Pulse one: the lead melody.
LeadPat::
	db G4, _, C5, _, E5, _, G5, _,   E5, _, C5, _, D5, _, _, _
	db E5, _, D5, _, C5, _, A4, _,   G4, _, _, _, C5, _, _, _
; Pulse two: the harmony, a third or so below.
HarmPat::
	db E4, _, G4, _, C5, _, E5, _,   C5, _, G4, _, B4, _, _, _
	db C5, _, B4, _, A4, _, F4, _,   E4, _, _, _, E4, _, _, _
; Wave: the bass line.
BassPat::
	db WC3, _, _, WC3, _, _, WG2, _,   WA2, _, _, WA2, _, _, WE3, _
	db WF2, _, _, WF2, _, _, WC3, _,   WG2, _, _, WG2, _, _, WG2, _
; Noise: the beat.
BeatPat::
	db KICK, _, HAT, _, SNARE, _, HAT, _,   KICK, _, HAT, _, SNARE, _, HAT, _
	db KICK, _, HAT, _, SNARE, _, HAT, _,   KICK, _, KICK, _, SNARE, _, HAT, HAT

; SEGMENT lead, harmony, bass, drums, play steps, rest steps, label
;   creatures by cast number (NONE: the voice is silent); the patterns loop
;   for play steps, then every voice is silenced for rest steps. The label
;   is main.asm's Labels entry the screen shows.
MACRO SEGMENT
	db \1, \2, \3, \4, \5, \6, \7
ENDM

DEF SOLO EQU 32                       ; two bars
DEF BEAT EQU 4                        ; a beat's silence after each
DEF BAND EQU 64                       ; four bars

Segments::
	; Each creature alone, in roster order.
	SEGMENT 0, NONE, NONE, NONE, SOLO, BEAT, 0      ; Froggy
	SEGMENT 1, NONE, NONE, NONE, SOLO, BEAT, 1      ; Big Miss Amelia
	SEGMENT 2, NONE, NONE, NONE, SOLO, BEAT, 2      ; Sophia
	SEGMENT 3, NONE, NONE, NONE, SOLO, BEAT, 3      ; Breadcat
	SEGMENT 4, NONE, NONE, NONE, SOLO, BEAT, 4      ; Huggy
	SEGMENT 5, NONE, NONE, NONE, SOLO, BEAT, 5      ; Zoey
	SEGMENT NONE, NONE, 6, NONE, SOLO, BEAT, 6      ; Floppy
	SEGMENT NONE, NONE, 7, NONE, SOLO, BEAT, 7      ; Cinnamon
	SEGMENT NONE, NONE, 8, NONE, SOLO, BEAT, 8      ; Snowy
	SEGMENT NONE, NONE, 9, NONE, SOLO, BEAT, 9      ; Sunny
	SEGMENT NONE, NONE, 10, NONE, SOLO, BEAT, 10    ; Beijo
	SEGMENT NONE, NONE, NONE, 11, SOLO, BEAT, 11    ; Stripey
	SEGMENT NONE, NONE, NONE, 12, SOLO, BEAT, 12    ; Chocolate
	SEGMENT NONE, NONE, NONE, 13, SOLO, BEAT, 13    ; Jizo
	SEGMENT NONE, NONE, NONE, 14, SOLO, BEAT, 14    ; Ketchup
	; Band A: Froggy, Big Miss Amelia, Cinnamon, Stripey.
	SEGMENT 0, 1, 7, 11, BAND, BEAT, 15
	; Band B: Huggy, Zoey (on pulse two, so without her slide-in), Snowy, Chocolate.
	SEGMENT 4, 5, 8, 12, BAND, BEAT * 2, 16
	; The end: silence, for good.
	SEGMENT NONE, NONE, NONE, NONE, 0, 0, 17
