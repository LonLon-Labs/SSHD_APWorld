; triggerEntrance recorder. Hook: asm/patches/rando_fixes/record-entrance.asm (landingpad index 128).
;
; Entered from the hook with the triggerEntrance arguments still in x0-x7 (plus stack args, untouched),
; x9 holding the caller's return address, and x30 holding the continuation (the hook's bl return address).
; The hook replaced the first three instructions of triggerEntrance, so this routine runs them itself
; and then resumes at the continuation. No absolute addresses: main is not loaded at a fixed base.
;
; Arguments to record_entrance(caller, stage, entrance, arg6, arg7):
;   x0 = caller (x9), x1 = stage (unchanged), w2 = spawn entrance (w7 = param_8),
;   w3 = arg6 (w5 = param_6), w4 = arg7 (w6 = param_7).
;
; Free space: 0x712e0a6700 is past the exit recorder cave at 0x712e0a6600 (about 0x60 bytes).
.offset 0x712e0a6700
entrance_hook:
    stp x29, x30, [sp, #-0x10]!
    stp x0, x1, [sp, #-0x10]!
    stp x2, x3, [sp, #-0x10]!
    stp x4, x5, [sp, #-0x10]!
    stp x6, x7, [sp, #-0x10]!
    stp x8, x9, [sp, #-0x10]!
    mov x0, x9
    mov w2, w7
    mov w3, w5
    mov w4, w6
    bl record_entrance
    ldp x8, x9, [sp], #0x10
    ldp x6, x7, [sp], #0x10
    ldp x4, x5, [sp], #0x10
    ldp x2, x3, [sp], #0x10
    ldp x0, x1, [sp], #0x10
    ldp x29, x30, [sp], #0x10 ; x30 is the continuation: the landingpad's bl return address
    mov x16, x30              ; resume address, taken from memory at runtime (no absolute address)
    mov x30, x9               ; the caller's return address, which the prologue saves with stp x29, x30
    sub sp, sp, #0x80         ; replaced: sub sp, sp, #0x80
    stp x28, x27, [sp, #0x20] ; replaced
    stp x26, x25, [sp, #0x30] ; replaced
    br x16
