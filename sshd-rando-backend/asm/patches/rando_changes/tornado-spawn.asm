; Tornadoes Don't Spawn cheat.
;
; The tornado spawner FUN_7100e97b4c (Ghidra; runtime = Ghidra + 0x4000) only
; creates a new tornado while the live count (x19+0x3CC, w9) is below the cap
; (x19+0x3C8, w10). That check is `cmp w9, w10` at runtime 0x7100e9bc84, followed
; by `b.ge` to the no-spawn path at 0x7100e9bfa0. The spawn radius (the 20032.0
; constant set in loftwing-speed.asm) is not touched here.
;
; The patch site branches to the stub below. The stub asks Rust through landingpad
; index 126 (tornado_spawn_gate_hook in cheats.rs) whether the cheat is on.
;   - Cheat on:  the flags are set to NZCV = 0, so `b.ge` always takes the no-spawn path.
;   - Cheat off: the original `cmp w9, w10` runs unchanged.
; Tornadoes already on screen are left alone.
;
; The stub sits in the free space between the grass A and B stubs (0x7100659e80-0x7100659ebf). x19
; (the tornado actor) is callee-saved across the landingpad call, so w9/w10 are reloaded from it. Only
; x8 needs saving, since the code after the branch uses it as the game global base.

; Stub, in the free space between the grass A stub (ends 0x7100659e78) and the grass B stub
; (0x7100659ec0).
.offset 0x7100659e80
stp x29, x30, [sp, #-32]!
str x8, [sp, #16]
mov w8, #126
bl additions_jumptable
ldr x8, [sp, #16]
ldp x29, x30, [sp], #32
ldr w9, [x19, #0x3cc]
ldr w10, [x19, #0x3c8]
cmp w0, #0
ccmp w9, w10, #0, eq
b 0x7100e9bc88

; Patch site: Ghidra 0x7100e97c84 + 0x4000 (the `cmp w9, w10` before the spawn `b.ge`).
.offset 0x7100e9bc84
b 0x7100659e80
