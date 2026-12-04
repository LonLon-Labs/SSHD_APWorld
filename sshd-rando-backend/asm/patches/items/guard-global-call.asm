; Guard for the global-object call in Ghidra 0x7100e3a000 (the blr at 0x7100e3a014, object loaded from
; the global at 0x7102BF9CE0, vtable +0x30). Valid objects have zero high 32 bits; the call is skipped
; when those bits are set. Restored: the earlier startup crash was caused by the item scan, not this guard.
;
; Runtime address of the call: 0x7100e3a014 + 0x4000 = 0x7100e3e014. The blr is replaced by a bl to
; the stub, so the stub returns to the same place as the original call (the stub only uses x9 as scratch).
;
; Stub layout (4 bytes each, from 0x710065a260): 260 lsr, 264 cbz (valid -> 26c), 268 ret (skip), 26c br x8 (call).
.offset 0x7100e3e014
bl 0x710065a260

.offset 0x710065a260
lsr x9, x0, #32
cbz x9, 0x710065a26c
ret
br x8
