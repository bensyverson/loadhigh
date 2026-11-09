; S3(b) run 3 under a top HUD with two lanes (04 §7, Revision 3): a 4-byte
; HUD write every tick goes to the visible lane, the redraws, flips and twins
; to the double lane; H = 8 and F = 11; `pending` is logged at each Publish.
DEF B3_HUD EQU 1
DEF HUD_TEXT EQU 1
DEF LANES EQU 1
DEF GROUP_CHARGE EQU 8
DEF FLIP_CHARGE EQU 11
INCLUDE "b3_double.inc"
