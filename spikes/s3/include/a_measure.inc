; S3(a): every tick queues one group of ENTRY_N visible entries of
; ENTRY_LEN bytes (row k of $9800, column 0), then LAST_LEN bytes if > 0.
; Define ENTRY_LEN, ENTRY_N, optionally LAST_LEN, DRAIN_B, DRAIN_E, then
; include this file.

IF !DEF(LAST_LEN)
DEF LAST_LEN EQU 0
ENDC

INCLUDE "harness.inc"

SECTION "test", ROM0
TestInit:
TestCutBody:
	ret

TestTick:
	xor a
	call QAppendGroup
FOR K, ENTRY_N
	ld de, $9800 + (K % 32) * 32
	ld hl, FillSrc
	ld c, ENTRY_LEN
	call QAppendCopy
ENDR
IF LAST_LEN > 0
	ASSERT LAST_LEN <= 32
	ld de, $9800 + (ENTRY_N % 32) * 32
	ld hl, FillSrc
	ld c, LAST_LEN
	call QAppendCopy
ENDC
	ret
