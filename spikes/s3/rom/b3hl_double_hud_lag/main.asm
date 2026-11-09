; S3(b) run 3 under a top HUD and forced lag, tick-locked: every lag frame
; must re-apply the split's registers (StatLagRestore, R18; rulings ▸ Tenth
; round 3) while flips and the split share LCDC.
DEF B3_HUD EQU 1
DEF TICK_LOCK EQU 1
DEF LAG_BURN EQU 1
INCLUDE "b3_double.inc"
