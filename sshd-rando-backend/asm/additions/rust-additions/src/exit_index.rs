//! Records the room and exit index `GameReloader__triggerExit` was called
//! with.
//!
//! `record_exit_index` is called from the cave in
//! asm/additions/record-exit-index.asm, which runs from a hook at the start of
//! triggerExit (asm/patches/rando_fixes/ record-exit-index.asm). The client
//! reads `AP_IPC_ROOT.last_exit` to work out which physical exit the player
//! took.

use core::ptr::{addr_of, addr_of_mut, read_unaligned, write_unaligned};

use crate::ipc;

#[no_mangle]
pub extern "C" fn record_exit_index(room: u32, exit_index: u32) {
    unsafe {
        let root = addr_of_mut!(ipc::AP_IPC_ROOT);
        let last = addr_of_mut!((*root).last_exit);
        let seq = read_unaligned(addr_of!((*last).seq));
        write_unaligned(addr_of_mut!((*last).room), room);
        write_unaligned(addr_of_mut!((*last).exit_index), exit_index);
        write_unaligned(addr_of_mut!((*last).seq), seq.wrapping_add(1));
    }
}

/// Called from asm/additions/record-entrance.asm for every
/// `GameReloader__triggerEntrance` call. `caller` is the call site's return
/// address, `stage` points at the destination stage name (NUL-terminated),
/// `entrance` is the spawn id, and `arg6`/`arg7` are the two extra integer
/// arguments, recorded so their meaning can be checked from logs.
#[no_mangle]
pub extern "C" fn record_entrance(
    caller: u64,
    stage: *const u8,
    entrance: u32,
    arg6: u32,
    arg7: u32,
) {
    unsafe {
        let root = addr_of_mut!(ipc::AP_IPC_ROOT);
        let last = addr_of_mut!((*root).last_entrance);
        let seq = read_unaligned(addr_of!((*last).seq));
        let mut name = [0u8; 8];
        if !stage.is_null() {
            for i in 0..8 {
                let c = *stage.add(i);
                name[i] = c;
                if c == 0 {
                    break;
                }
            }
        }
        write_unaligned(addr_of_mut!((*last).caller), caller);
        write_unaligned(addr_of_mut!((*last).dest_stage), name);
        write_unaligned(addr_of_mut!((*last).dest_entrance), entrance);
        write_unaligned(addr_of_mut!((*last).arg6), arg6);
        write_unaligned(addr_of_mut!((*last).arg7), arg7);
        write_unaligned(addr_of_mut!((*last).seq), seq.wrapping_add(1));
    }
}
