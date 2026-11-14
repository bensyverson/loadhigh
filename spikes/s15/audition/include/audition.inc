; Shared by cast.asm, score.asm and audition.asm.

IF !DEF(AUDITION_INC)
DEF AUDITION_INC EQU 1

DEF CAST_SIZE EQU 16
DEF SEG_SIZE EQU 7                     ; score.asm's SEGMENT

DEF FAMILY_PULSE EQU 0
DEF FAMILY_WAVE EQU 1
DEF FAMILY_NOISE EQU 2

; A cast entry's bytes after the family byte.
DEF PU_ENV EQU 1                      ; NRx2
DEF PU_LEN EQU 2                      ; 256ths of a second, 0 rings
DEF PU_WOBBLE EQU 3
DEF PU_OCTAVE EQU 4                   ; signed semitones
DEF PU_SWEEP EQU 5                    ; NR10, 0 for no slide-in
DEF PU_STEPS EQU 6                    ; sweep steps from the start to the note
DEF PU_TICKS EQU 7                    ; frames before the sweep is stopped
DEF WV_LEVELS EQU 1                   ; three NR32 values
DEF WV_STAGE EQU 4                    ; frames each of the first two is held
DEF WV_LEN EQU 5
DEF WV_WOBBLE EQU 6
DEF WV_OCTAVE EQU 7
DEF NS_LEVEL EQU 1                    ; NR42's high nibble
DEF NS_KIT EQU 2                      ; kick, snare, hat: NR43, pace, length each

DEF ENV_DOWN EQU 0
DEF ENV_UP EQU 1
DEF SLIDE_NONE EQU 0
DEF SLIDE_UP EQU 1
DEF SLIDE_DOWN EQU 2
DEF LV_FULL EQU $20                   ; NR32
DEF LV_HALF EQU $40
DEF LV_QUARTER EQU $60

DEF NONE EQU $FF                      ; no creature; in a pattern, no event

; Pattern notes: semitones in the period table, 0 = C2 on a pulse and C1
; on the wave (it sounds an octave below a pulse at the same period), so
; pitch 0 (C4 on a pulse, C3 on the wave) is 24 on both. The wave's names
; start with W.
DEF WF2 EQU 17
DEF WG2 EQU 19
DEF WA2 EQU 21
DEF WC3 EQU 24
DEF WE3 EQU 28
DEF C4 EQU 24
DEF E4 EQU 28
DEF F4 EQU 29
DEF G4 EQU 31
DEF A4 EQU 33
DEF B4 EQU 35
DEF C5 EQU 36
DEF D5 EQU 38
DEF E5 EQU 40
DEF F5 EQU 41
DEF G5 EQU 43

; Drum lanes.
DEF KICK EQU 0
DEF SNARE EQU 1
DEF HAT EQU 2

ENDC
