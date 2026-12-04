; in dAcItem::stateWaitGetDemoUpdate
.offset 0x71004df098
mov w9, w8
mov w8, #16
bl additions_jumptable
tbnz w8, #2, 0x71004df0b8 ; don't set event name if anim index == 4

.offset 0x71004df0b4
nop ; don't set default item get eventFlags


; in dAcItem::stateWaitForcedGetDemoUpdate
.offset 0x71004df2c0
mov w9, w8
mov w8, #16
bl additions_jumptable
tbnz w8, #2, 0x71004df0b8 ; don't set event name if anim index == 4

.offset 0x71004df2dc
mov w24, w25 ; move returned event flags into correct register

; in the flow executor's type-1 dispatch (Ghidra 0xdb34a4): replaces the handler load
; (ldr x8, [x23]; ldr x8, [x8, #0x40]; b 0xdb34f0). The hook returns the handler in x8, or a
; no-op that continues when a silent item-get message is skipped.
.offset 0x7100db74a4
mov w8, #125
bl additions_jumptable
b 0x7100db74f0
