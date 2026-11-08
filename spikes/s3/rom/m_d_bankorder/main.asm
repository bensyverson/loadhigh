; S3(d) mutation: main code writes the MBC register before wCurBank, so an
; interrupt between the two restores the old bank; BankSpin must see it.
DEF MUT_BANK_ORDER EQU 1
INCLUDE "d_split.inc"
