# S6 freeze (2026-11-08)

Frozen at commit f117cad by the main thread, after an independent review (Opus, read-only) and the fixes it called for. The primer is 1,500 tokens by `python3 -I scripts/tokcount.py spikes/s6/primer.md` (its regex approximation; harness.md ▸ Freeze note). Nothing below may change before S6(3) reports; a change re-opens S6(1) and voids runs made against the old hashes. KEY.md is not frozen and is never shown to a subject.

SHA-256 (`shasum -a 256`):

```
2001462af8611b7e7a8e0640b53628395a415733b8c0155548d96e99470c44e0  spikes/s6/primer.md
9f8c0186564465c19638392f79f05c0aeddf0dc50ac0b58197e183482a6b106b  spikes/s6/harness.md
2b8f703475d37eed173d1b11b11ae272bcb2dad55f162713c02408c1e973d421  spikes/s6/diagnostics.md
f6af6553e959ca7ad99396d3e9badd5f11ac6ab65c90c996628e94f551d36bd4  spikes/s6/errors/01.ldh
b879e6b3c930487d355e4a2fcabc209cb0cb4909d4b5654b7b15017e72cfdef5  spikes/s6/errors/02.ldh
3e3f8c4dc0a690f8d1c4bce6b734a369c107de6d17349f5fb604a27251fb8cf6  spikes/s6/errors/03.ldh
f3d6c6768be578a1af9f13d011a4d4fe5f524b792b5d8e0b6863d9a3a8201ba6  spikes/s6/errors/04.ldh
125f5a289ce5763f7b4cff606bd4bf7c26760deab1f431611c55e6a864c6c858  spikes/s6/errors/05.ldh
f3935887e85a1565fd868fdad0f13664642eac194efa22c54552bf2e6acc0650  spikes/s6/errors/06.ldh
b419f2d501b2d8b5cd3abf22a7f8f2b528a83e7b0fbe37e4738505e27c043249  spikes/s6/errors/07.ldh
97158ee3a1030f2430f01ce1f980acca4521ff10f82a101001ce7d531129d4d0  spikes/s6/errors/08.ldh
0133046a9c2c35b9c84d0966d6a3fefc0d4486de8b1c9546caa322c579a14862  spikes/s6/errors/09.ldh
f4a141857d89a2bccac6c11845e4c782cf2fed82fa01eaec52d81b4505fb8683  spikes/s6/errors/10.ldh
```
