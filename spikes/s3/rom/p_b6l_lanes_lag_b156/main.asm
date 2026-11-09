; Probe: p_b6_lanes_b156 under forced lag: lanes, flips and `pending` must
; not depend on lag frames (tick-locked drain, 04 §7).
DEF DRAIN_B EQU 156
DEF B3_HUD EQU 1
DEF HUD_TEXT EQU 1
DEF LANES EQU 1
DEF GROUP_CHARGE EQU 8
DEF FLIP_CHARGE EQU 11
DEF LAG_BURN EQU 1
INCLUDE "b3_double.inc"
