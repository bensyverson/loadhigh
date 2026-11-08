; Mutation: the split writes LCDC from a table constant (bit 3 as built),
; not rLCDC | OBJ read before the wait (K3).
DEF B3_HUD EQU 1
DEF MUT_SPLIT_CONST EQU 1
DEF SPLIT_LCDC_CONST EQUS "(LCDC_BASE | LCDC_WIN_ON)"
INCLUDE "b3_double.inc"
