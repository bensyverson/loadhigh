; S3(b) run 3 under forced lag (every odd tick overruns its frame) with the
; tick-locked drain (04 §7, 06 step 3): the flip ticks must equal the no-lag
; run's (R17; rec-double-flip probe (ii), brought into the tree).
DEF TICK_LOCK EQU 1
DEF LAG_BURN EQU 1
INCLUDE "b3_double.inc"
