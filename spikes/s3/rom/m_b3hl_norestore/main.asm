; Mutation of b3hl_double_hud_lag: a lag frame does not re-apply the split's
; registers, so WX stays 167, OBJ stays on and LYC stays past the schedule.
DEF B3_HUD EQU 1
DEF TICK_LOCK EQU 1
DEF LAG_BURN EQU 1
DEF MUT_NO_LAG_RESTORE EQU 1
INCLUDE "b3_double.inc"
