; Mutation of p_b6_lanes_b156: one FIFO queue (no lanes), tick-locked, so
; the HUD write queues behind the catch-up twins. One queue holds both
; lanes' traffic (about 2,200 bytes at tick 18), so QSIZE is 2,560.
DEF DRAIN_B EQU 156
DEF QSIZE EQU 2560
DEF B3_HUD EQU 1
DEF HUD_TEXT EQU 1
DEF TICK_LOCK EQU 1
DEF GROUP_CHARGE EQU 8
DEF FLIP_CHARGE EQU 11
INCLUDE "b3_double.inc"
