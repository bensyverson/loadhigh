; S3(e) mutation: e_bare_tiles with no timer pacing. Must fail check (b):
; the LCD is off for about two frames and the driver ticks once.
DEF CUT_FADE EQU 0
DEF WAIT_W EQU 63
DEF TILE_LOAD EQU 1
DEF MUT_NO_TIMER EQU 1
INCLUDE "e_cut.inc"
