; Records the exit index GameReloader__triggerExit is called with (AP_IPC_ROOT.last_exit).
; Handler: asm/additions/record-exit-index.asm (landingpad index 127).
;
; Runtime address = Ghidra address + 0x4000. triggerExit is Ghidra 0x7100df5478 (runtime 0x7100df9478).
; The two replaced instructions are "mov w22, w2" and "mov w23, w1", which the handler runs itself.
.offset 0x7100df9494
mov w8, #127
bl additions_jumptable
