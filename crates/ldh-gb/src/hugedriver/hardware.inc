; LoadHigh's own, not hUGEDriver's (see SOURCE): the hardware register names
; hUGEDriver.asm reads through its `include "include/hardware.inc"`, and no
; others, with their addresses from Pan Docs (Audio Registers). The driver is
; written against gbdev's hardware.inc, whose names these are; LoadHigh's
; runtime defines its own registers, so the driver's unit gets this file.

def rAUD1SWEEP equ $FF10
def rAUD1LEN equ $FF11
def rAUD1ENV equ $FF12
def rAUD1LOW equ $FF13
def rAUD1HIGH equ $FF14
def rAUD2LEN equ $FF16
def rAUD2ENV equ $FF17
def rAUD2LOW equ $FF18
def rAUD2HIGH equ $FF19
def rAUD3ENA equ $FF1A
def rAUD3LEN equ $FF1B
def rAUD3LEVEL equ $FF1C
def rAUD3LOW equ $FF1D
def rAUD3HIGH equ $FF1E
def rAUD4LEN equ $FF20
def rAUD4ENV equ $FF21
def rAUD4POLY equ $FF22
def rAUD4GO equ $FF23
def rAUDVOL equ $FF24
def rAUDTERM equ $FF25
; Wave RAM, $FF30-$FF3F, by the name the driver gives it (gbcli's starter
; defines the same in its music.asm).
def _AUD3WAVERAM equ $FF30
