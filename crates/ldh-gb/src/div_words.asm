; The division routines' HRAM words (div_u8.asm, div_u16.asm, div_s16.asm),
; linked wherever any of them is (arith.rs ▸ Division).

SECTION "div_words.asm:@LINE@:division words", HRAM
hDivN:: ds 2            ; the dividend, then the quotient
hDivD:: ds 2            ; the divisor
hDivR:: ds 2            ; the remainder

