; Rows of spikes/patterns.md (SHA-256 ce0e0b69…, Errata 2) that S1's
; include/rows.inc predates. rows.inc's T6 stores the resume first (the
; retired 4-byte record); the table's T6 stores the timer first, at t, in a
; T record. Spike S0 (job Cq2plK) lowers T6 from this macro and every other
; row from rows.inc / rows2.inc.

; T6 WaitTicks(n, resume = label) on a T record at offset t (timer first).
; 5 + 3+1+3+1+3+1+3 + 4 = 24 M.
MACRO T6E2 ; t, label, n
	A1 \1
	ld [hl], LOW(\3)
	A2
	ld [hl], HIGH(\3)
	A2
	ld [hl], HIGH(\2)
	A2
	ld [hl], LOW(\2)
	ret
ENDM
