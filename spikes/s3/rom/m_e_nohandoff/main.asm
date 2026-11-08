; S3(e) mutation: e_bare with the handoff's skip removed, so the first VBlank
; after LCD-on always ticks the driver. Must fail check (b): a doubled tick.
DEF CUT_FADE EQU 0
DEF WAIT_W EQU 63
DEF MUT_NO_HANDOFF EQU 1
INCLUDE "e_cut.inc"
