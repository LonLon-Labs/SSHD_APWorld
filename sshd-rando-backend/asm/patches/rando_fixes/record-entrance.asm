; Records each GameReloader__triggerEntrance call (AP_IPC_ROOT.last_entrance).
; Handler: asm/additions/record-entrance.asm (landingpad index 128).
;
; Runtime address = Ghidra address + 0x4000. triggerEntrance is Ghidra 0x7100df4dfc (runtime 0x7100df8dfc).
; The three replaced instructions are "sub sp, sp, #0x80", "stp x28, x27, [sp, #0x20]", and
; "stp x26, x25, [sp, #0x30]"; the handler runs them itself and resumes at the continuation (x30 from the bl).
; "mov x9, x30" saves the caller's return address before the bl overwrites x30.
.offset 0x7100df8dfc
mov x9, x30
mov w8, #128
bl additions_jumptable
