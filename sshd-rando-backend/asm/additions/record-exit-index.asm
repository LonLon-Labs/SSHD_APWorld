; Exit index recorder for GameReloader__triggerExit. Hook: asm/patches/rando_fixes/record-exit-index.asm
;
; Entered through the landingpad (index 127) with the triggerExit arguments still in x0-x7 and
; x30 pointing back into triggerExit. The hook overwrote the next two instructions, so this
; routine runs them itself before returning:
;   mov w22, w2   (exit index)
;   mov w23, w1   (room)
;
; Free space: the landingpad's dispatch chain ends well before 0x712e0a6500 (ac-boko-item-flag.asm),
; and ac-boko is ~0x30 bytes, so 0x712e0a6600 is past it.
.offset 0x712e0a6600
.global exit_index_hook
exit_index_hook:
    stp x29, x30, [sp, #-0x10]!
    stp x0, x1, [sp, #-0x10]!
    stp x2, x3, [sp, #-0x10]!
    stp x4, x5, [sp, #-0x10]!
    stp x6, x7, [sp, #-0x10]!
    mov w0, w1              ; room
    mov w1, w2              ; exit index
    bl record_exit_index
    ldp x6, x7, [sp], #0x10
    ldp x4, x5, [sp], #0x10
    ldp x2, x3, [sp], #0x10
    ldp x0, x1, [sp], #0x10
    ldp x29, x30, [sp], #0x10
    mov w22, w2             ; replaced instruction
    mov w23, w1             ; replaced instruction
    ret
