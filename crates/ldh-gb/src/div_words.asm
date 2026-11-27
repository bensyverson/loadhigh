; Unsigned `/` and `%` of one or two bytes (patterns.md Errata 43; 04 §6:
; an integer quotient truncates): restoring division, a bit a step. A
; divisor of 0, which the interpreter stops, leaves a quotient of $FFFF
; and the dividend as the remainder.

SECTION "div.asm:@LINE@:division words", HRAM
hDivN:: ds 2            ; the dividend, then the quotient
hDivD:: ds 2            ; the divisor
hDivR:: ds 2            ; the remainder

