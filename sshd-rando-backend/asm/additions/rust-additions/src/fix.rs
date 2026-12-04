#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(unused)]

use crate::actor;
use crate::debug;
use crate::flag;
use crate::lyt;
use crate::minigame;
use crate::player;

use core::arch::asm;
use core::ffi::{c_char, c_void};
use static_assertions::assert_eq_size;

// repr(C) prevents rust from reordering struct fields.
// packed(1) prevents rust from aligning structs to the size of the largest
// field.

// Using u64 or 64bit pointers forces structs to be 8-byte aligned.
// The vanilla code seems to be 4-byte aligned. To make extra sure, used
// packed(1) to force the alignment to match what you define.

// Always add an assert_eq_size!() macro after defining a struct to ensure it's
// the size you expect it to be.

//////////////////////
// ADD STRUCTS HERE //
//////////////////////

// IMPORTANT: when using vanilla code, the start point must be declared in
// symbols.yaml and then added to this extern block.
extern "C" {
    static PLAYER_PTR: *mut player::dPlayer;
    static LOFTWING_PTR: *mut player::dBird;

    static STORYFLAG_MGR: *mut flag::FlagMgr;
    static SCENEFLAG_MGR: *mut flag::SceneflagMgr;

    static mut CURRENT_STAGE_NAME: [u8; 8];

    static LYT_MSG_WINDOW: *mut lyt::dLytMsgWindow;

    // Functions
    fn debugPrint_128(string: *const c_char, fstr: *const c_char, ...);
    fn strlen(string: *mut u8) -> u64;
    fn strncmp(dest: *mut u8, src: *mut u8, size: u64) -> u64;
    fn dAcOlightLine__inUpdate(light_pillar_actor: *mut actor::dAcOlightLine, unk: u64);
    fn dAcOrdinaryNpc__update(npc: *mut c_void) -> u64;
    fn dAcNpcSkn2__addInteractionTarget(horwell: *mut c_void, some_val: u32);
    fn allocateActorWork1Heap(
        param1: *mut actor::dAcOBase,
        param2: i32,
        param3: *mut c_char,
    ) -> u64;
}

/// Frames left in the silent item-get window. fix_item_get refreshes it while
/// a silver rupee or Archipelago item's get demo runs; main_loop_inject counts
/// it down each frame.
pub static mut SILENT_GET_FRAMES: u32 = 0;

/// Start node of the silent TBox get flow (003_204) in 003-ItemGet.msbf.
pub const TBOX_SILENT_NODE: u32 = 776;

/// Skips taken in the current silent window (reset when the window opens).
pub static mut SILENT_SKIPS: u32 = 0;

/// Terminal silent skip (next == 0xFFFF): ends the flow the way the Wii
/// dFlow_c::clear() does (done byte at mgr+0x16 = 1, index at mgr+0x10 = -1).
/// Set to false to fall back to letting the vanilla message run.
const TERMINAL_SILENT_END: bool = true;

/// Bisect switch: clear w25 (the get-demo wait flag) for silent gets. Needed
/// for the sword-swing / falling softlock; turned off to isolate a crash.
const SILENT_CLEAR_W25: bool = false;

/// Bisect switch: treat every big-animation (index 1) get as silent, not just
/// the listed IDs.
const SILENT_BIG_GETS: bool = true;

/// Called from the executor's type-1 dispatch hook (additions-landingpad.asm,
/// index 125). If the silent window is open and the element is a message
/// (command 43), advances the flow index to the element's next, so the message
/// never starts. Returns 1 when it skipped.
#[no_mangle]
pub extern "C" fn type1_should_skip(mgr: *mut u8, elem: *const u8) -> u32 {
    unsafe {
        if SILENT_GET_FRAMES == 0 {
            return 0;
        }
        let command = core::ptr::read_unaligned(elem.add(10) as *const u16);
        let next = core::ptr::read_unaligned(elem.add(8) as *const u16);
        if command != 43 && command != 3 {
            return 0;
        }
        if SILENT_SKIPS >= 8 {
            return 0;
        }
        if next == 0xFFFF {
            if !TERMINAL_SILENT_END {
                return 0;
            }
            SILENT_SKIPS += 1;
            core::ptr::write_volatile(mgr.add(0x16), 1u8);
            core::ptr::write_unaligned(mgr.add(0x10) as *mut u32, 0xFFFF_FFFF);
            return 1;
        }
        SILENT_SKIPS += 1;
        core::ptr::write_unaligned(mgr.add(0x10) as *mut u32, next as u32);
        1
    }
}

// IMPORTANT: when adding functions here that need to get called from the game,
// add `#[no_mangle]` and add a .global *symbolname* to
// additions/rust-additions.asm
#[no_mangle]
pub extern "C" fn fix_item_get(item_id: u64) {
    // Read the animation index from w9 before any compiled code can touch it.
    let anim_index: u32;
    unsafe {
        asm!("mov {0:w}, w9", out(reg) anim_index);
    }
    // Crash bisect: one print per trap pickup, before the body runs.
    // NOTE (known issue): trap pickups from pots can crash in Ryujinx if this
    // trace is removed. Keep it in until the root cause is fixed. The crash was
    // not reproduced with the trace in. The trap-enter print and the FIG_TAG /
    // FIG_ID writes in fix_item_get_body are part of this trace. Root cause not
    // yet found: traps take the normal get demo and the AP textbox path
    // (command 81), while AP items take the silent path.
    if item_id == 34 {
        unsafe {
            debug::debug_print_nums(
                b"[FIG] trap enter anim=%d\0".as_ptr() as *const c_char,
                anim_index as usize,
                0,
                0,
                0,
                0,
                0,
            );
        }
    }
    let ret = unsafe { fix_item_get_body(item_id, anim_index) };
    // The hook reads its result from w8. Write it last so no compiler temporary
    // can overwrite it.
    unsafe {
        asm!("mov w8, {0:w}", in(reg) ret, options(nostack));
    }
}

// Crash bisect: last checkpoint reached by fix_item_get_body. Plain static
// writes, no logging, so the pickup timing is left alone. Read and printed by
// main_loop_inject.
pub static mut FIG_TAG: u8 = 0;
pub static mut FIG_ID: u64 = 0;

unsafe fn fix_item_get_body(item_id: u64, anim_index: u32) -> u32 {
    // The vanilla result is the animation index. Changes below set `ret` instead
    // of writing w8 with asm, which the compiler could overwrite.
    let mut ret: u32 = anim_index;
    unsafe {
        FIG_TAG = 0;
        FIG_ID = item_id;
        let item_animation_index: u8 = anim_index as u8;

        // Silent window for silver rupees, gold rupees, and Archipelago items: keep it
        // open while their get demo waits (this runs every frame of the demo), and use
        // the small get animation (index 0) so the big gorgeous pose and overlay don't
        // play. The argument is the item ID (x0 from getItemId at the hook
        // site), not an actor.
        let silent_id = (item_id & 0xFFFF) as u16;
        // Big (gorgeous) gets are included, since the bow and bird statue unlocks use
        // that animation and their textbox is skipped the same way. Stamina fruit is
        // not listed: a replaced fruit is given as its replacement item, whose own ID
        // and the textbox mode decide the textbox.
        crate::item::scan_216_items_tick();
        FIG_TAG = 1;
        // The get demo waits on w25 for every get, not only silent ones. Clear it here
        // so a sword swing or fall doesn't leave a non-silent (textbox) get
        // waiting forever.
        if SILENT_CLEAR_W25 {
            asm!("mov w25, #0");
        }
        if (matches!(
            silent_id,
            2 | 3
                | 4
                | 6
                | 8
                | 28
                | 32
                | 33
                | 40
                | 41
                | 57
                | 60
                | 63
                | 64
                | 70
                | 100
                | 101
                | 102
                | 103
                | 104
                | 114
                | 116
                | 125
                | 128
                | 131
                | 134
                | 216
        ) || (SILENT_BIG_GETS && item_animation_index == 1))
            && crate::item::silent_textbox_removed(silent_id)
        {
            if SILENT_GET_FRAMES == 0 {
                SILENT_SKIPS = 0;
            }
            SILENT_GET_FRAMES = 120;
            // The get demo waits for w25 = 0 before it finishes. Vanilla only clears it in
            // water or while sliding, so a sword swing or a fall left the demo waiting
            // forever. Clear it here for every silent get.
            if SILENT_CLEAR_W25 {
                asm!("mov w25, #0");
            }
            if item_animation_index <= 1 {
                ret = 0;
            }
        }

        FIG_TAG = 2;
        // Handle bounds check that was replaced
        if item_animation_index > 3 {
            // Don't null the event name (x20). Instead clamp to small animation
            // to avoid strlen(NULL) crashes with Goddess Chests.
            ret = 0; // clamp to small animation
            return ret;
        }

        // Safety: PLAYER_PTR can go null mid-animation if the player object
        // is torn down while an item-get is still being processed (e.g. a
        // manual/forced stage reload while items are being delivered from
        // the buffer). Without this check the reads below crash with a
        // null-pointer data abort.
        if PLAYER_PTR.is_null() {
            unsafe {
                ret = 0; // clamp to small animation, same as the
                         // bounds-check bail-out above
            }
            return ret;
        }

        FIG_TAG = 3;
        let current_action = (*PLAYER_PTR).current_action;
        // If in water or sliding, allow immediate item gets
        if ((*PLAYER_PTR).action_flags >> 18) & 0x1 == 1
            || current_action == player::PLAYER_ACTIONS::SLIDING
        {
            // debug::debug_print_num("action_flags: ", (*PLAYER_PTR).action_flags);
            asm!("mov w25, #0"); // allow collecting items in non-vanilla ways

            // If should be a big item get animation, make it a small one
            // Big item gets don't work properly under water :(
            if item_animation_index == 1 && current_action != player::PLAYER_ACTIONS::SLIDING {
                ret = 0;
            }
        }

        FIG_TAG = 4;
        // Spin attack: the get demo waits on w25 (default 4 = no immediate gets). The
        // water/sliding branch above is the only place that clears it, so a pickup
        // during a spin attack waited forever. Clear it here for spin attacks only;
        // rolls are left alone (see the roll crash investigation).
        if current_action == player::PLAYER_ACTIONS::SPIN_ATTACK {
            asm!("mov w25, #0");
        }
    }
    FIG_TAG = 5;
    ret
}

#[no_mangle]
pub extern "C" fn fix_items_in_sand_piles() {
    unsafe {
        let param1: u32;
        asm!(
            "ldr {0:w}, [x19, #0xc]",
            out(reg) param1,
        );

        let sceneflag = param1 >> 10 & 0xFF;

        // Only trap items in sand piles on Skyloft and if they have the
        // sceneflag for the Item in Bird's Nest check
        if &CURRENT_STAGE_NAME[..5] == b"F000\0" && sceneflag == 13 {
            asm!("mov w8, #1");
        } else {
            asm!("mov w8, #0");
        }

        asm!("cmp w8, #1");
    }
}

#[no_mangle]
pub extern "C" fn fix_sandship_boat() -> u32 {
    unsafe {
        let current_stage_name = unsafe { &CURRENT_STAGE_NAME[..4] };

        if strlen(CURRENT_STAGE_NAME.as_mut_ptr()) == 4 && current_stage_name == b"F301" {
            // 152 == Skipper's Boat Timeshift Stone Hit
            return ((*(*STORYFLAG_MGR).funcs).get_flag_or_counter)(STORYFLAG_MGR, 152);
        }

        return 1u32;
    }
}

#[no_mangle]
pub extern "C" fn remove_timeshift_stone_cutscenes() {
    unsafe {
        let mut subtypeBitfield: u8;
        asm!(
            "ldrb {0:w}, [x23, #0xce]",
            out(reg) subtypeBitfield,
        );

        // If not Sandship stone
        if (subtypeBitfield & 2) == 0 {
            asm!(
                "mov w8, #0",
                "strb w8, [x23, #0xba]", // playFirstTimeCS
                "strb w8, [x23, #0xc1]", // isFirstStone
            );
        }

        // Replaced instructions
        asm!(
            "mov w9, #0xc2960000",
            "mov w8, {0:w}",
            in(reg) subtypeBitfield,
        );
    }
}

#[no_mangle]
pub extern "C" fn fix_light_pillars(light_pillar_actor: *mut actor::dAcOlightLine) {
    unsafe {
        let param1 = (*light_pillar_actor).base.basebase.members.param1;
        let storyflag = ((param1 >> 8) & 0xFF) as u16;

        if (flag::check_storyflag(storyflag) == 1) {
            (*light_pillar_actor).light_shaft_activated = true;
        }

        dAcOlightLine__inUpdate(light_pillar_actor, 1);
    }
}

#[no_mangle]
pub extern "C" fn update_crystal_count(itemid: u32) {
    unsafe {
        let mut count: u32 = flag::check_itemflag(flag::ITEMFLAGS::CRYSTAL_PACK_COUNTER);

        // Increase counter depending on the itemid.
        // The counter hasn't increased with the value of the itemid yet
        // so we have to add it manually here
        match itemid {
            0x23 => count += 5, // Crystal Pack
            0x30 => count += 1, // Single Crystal
            _ => count += 0,
        }

        // Update numeric arg 1 with the proper count
        if (itemid == 0x23 || itemid == 0x30) {
            (*(*LYT_MSG_WINDOW).text_mgr).numeric_args[1] = count;
        }

        asm!("mov w0, {0:w}", in(reg) itemid); // Restore w0 back to itemid

        // Replaced instructions
        asm!("and w8, w0, #0xffff", "cmp w8, #0x1c");
    }
}

#[no_mangle]
pub extern "C" fn horwell_always_interactable(horwell: *mut c_void) {
    unsafe {
        dAcNpcSkn2__addInteractionTarget(horwell, 2);

        // Replaced instructions
        dAcOrdinaryNpc__update(horwell);
        asm!("ldr x8,[x19, #0xb60]");
    }
}

#[no_mangle]
pub extern "C" fn check_should_spawn_horwell(
    horwell_actor: *mut actor::dAcOBase,
    param2: i32,
    param3: *mut c_char,
) -> bool {
    unsafe {
        asm!("mov x19, {0:x}", in(reg) horwell_actor);

        if allocateActorWork1Heap(horwell_actor, param2, param3) & 1 == 0 {
            return false;
        }

        // If received random item from Horwell after delivering the remlit.
        if flag::check_local_sceneflag(28) == 1 {
            // If outside Horwell
            if &CURRENT_STAGE_NAME[..5] == b"F000\0" {
                return false;
            }
        } else {
            // If inside Horwell
            if &CURRENT_STAGE_NAME[..6] == b"F001r\0" {
                return false;
            }
        }

        return true;
    }
}

#[no_mangle]
pub extern "C" fn check_should_spawn_remlit(
    remlit_actor: *mut actor::dAcOBase,
    param2: i32,
    param3: *mut c_char,
) -> bool {
    unsafe {
        asm!("mov x19, {0:x}", in(reg) remlit_actor);

        if allocateActorWork1Heap(remlit_actor, param2, param3) & 1 == 0 {
            return false;
        }

        let param1: u32 = (*remlit_actor).basebase.members.param1;

        // If received random item from Horwell after delivering the remlit.
        if flag::check_local_sceneflag(28) == 1 {
            // If current remlit is Mia
            if (param1 & 0xF) == 1 {
                return false;
            }
        } else {
            // If haven't rescued remlit and inside the academy,
            // don't spawn Mia in Horwell's room.
            if &CURRENT_STAGE_NAME[..6] == b"F001r\0" {
                return false;
            }
        }

        return true;
    }
}

#[no_mangle]
pub extern "C" fn is_kikwi_found(dont_care: *mut c_void, found_storyflag: u16) -> bool {
    unsafe {
        if &CURRENT_STAGE_NAME[..5] == b"F100\0" {
            return flag::check_storyflag(found_storyflag) == 1;
        } else {
            return true;
        }
    }
}

#[no_mangle]
pub extern "C" fn fix_ammo_counts(collected_item: u16) {
    // Raw item id (u16), not `flag::ITEMFLAGS`: custom ids such as the Bird
    // Statue unlocks (300..=325) are not enum variants, and passing one as the
    // enum is undefined behavior.
    const FIVE_BOMBS: u16 = flag::ITEMFLAGS::FIVE_BOMBS as u16;
    const TEN_BOMBS: u16 = flag::ITEMFLAGS::TEN_BOMBS as u16;
    const SINGLE_ARROW: u16 = flag::ITEMFLAGS::SINGLE_ARROW as u16;
    const BUNDLE_OF_ARROWS: u16 = flag::ITEMFLAGS::BUNDLE_OF_ARROWS as u16;
    const FIVE_DEKU_SEEDS: u16 = flag::ITEMFLAGS::FIVE_DEKU_SEEDS as u16;
    const TEN_DEKU_SEEDS: u16 = flag::ITEMFLAGS::TEN_DEKU_SEEDS as u16;

    // Reset ammo counts to zero if we collect ammo, but don't
    // have the item which corresponds to using the ammo
    match collected_item {
        // Bombs
        FIVE_BOMBS | TEN_BOMBS => {
            if flag::check_itemflag(flag::ITEMFLAGS::BOMB_BAG) == 0 {
                flag::set_itemflag_or_counter_to_value(flag::ITEMFLAGS::BOMB_COUNTER, 0);
            }
        },
        // Arrows
        SINGLE_ARROW | BUNDLE_OF_ARROWS => {
            if flag::check_itemflag(flag::ITEMFLAGS::BOW) == 0 {
                flag::set_itemflag_or_counter_to_value(flag::ITEMFLAGS::ARROW_COUNTER, 0);
            }
        },
        // Deku Seeds
        FIVE_DEKU_SEEDS | TEN_DEKU_SEEDS => {
            if flag::check_itemflag(flag::ITEMFLAGS::SLINGSHOT) == 0 {
                flag::set_itemflag_or_counter_to_value(flag::ITEMFLAGS::DEKU_SEED_COUNTER, 0);
            }
        },
        _ => {},
    }
}

#[no_mangle]
pub extern "C" fn apply_loftwing_speed_override() {
    unsafe {
        if (&CURRENT_STAGE_NAME[..5] == b"F023\0"
            && flag::check_storyflag(368) == 1 // Pumpkin Soup delivered to rainbow island
            && flag::check_storyflag(200) == 0) // Levias defeated
            || minigame::MinigameState::SpiralChargeTutorial.is_current()
        {
            if !LOFTWING_PTR.is_null() && (*LOFTWING_PTR).obj_base_members.forward_speed > 80.0 {
                (*LOFTWING_PTR).obj_base_members.forward_speed = 80.0;
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn check_for_botg_itemflag_for_light_tower(param1: u64, param2: u64, param3: u64) {
    unsafe {
        let actor: *mut c_void;
        asm!("mov {0:x}, x19", out(reg) actor);

        if flag::check_itemflag(flag::ITEMFLAGS::BALLAD_OF_THE_GODDESS) == 1 {
            asm!("mov w8, 1");
        } else {
            asm!("mov w8, wzr");
        }

        // Replaced instructions
        asm!("mov x0, {0:x}", in(reg) param1);
        asm!("mov x2, {0:x}", in(reg) param3);
        asm!("mov x1, {0:x}", "mov w3, wzr", "mov x4, xzr", in(reg) actor);
    }
}

#[no_mangle]
pub extern "C" fn set_skyloft_thunderhead_sceneflag() {
    if unsafe { (*SCENEFLAG_MGR).sceneindex } == 0 {
        flag::set_local_sceneflag(29);
    }

    flag::set_global_sceneflag(0, 29);
}

// prevent_pyrup_fire_when_underground1
#[no_mangle]
pub extern "C" fn not_should_pyrup_breathe_fire(player: *mut player::dPlayer) -> bool {
    unsafe {
        if !((*(*player).vtable).is_recovering_related)(player) && !is_player_in_tunnel() {
            return false;
        }
        return true;
    }
}

#[no_mangle]
pub extern "C" fn prevent_pyrup_fire_when_underground2(some_value: i16) -> bool {
    unsafe {
        let mut should_prevent_fire = true;

        if !is_player_in_tunnel() {
            should_prevent_fire = false;

            // Replaced instructions
            asm!("strh {0:w}, [x19, #0x1d6]", "strh {0:w}, [x19, #0x13e]", in(reg) some_value);
        }

        return should_prevent_fire;
    }
}

#[no_mangle]
pub extern "C" fn is_player_in_tunnel() -> bool {
    let current_action = unsafe { (*PLAYER_PTR).current_action };

    if current_action == player::PLAYER_ACTIONS::ATTACK_CRAWL
        || current_action == player::PLAYER_ACTIONS::DAMAGE_CRAWL
        || current_action == player::PLAYER_ACTIONS::CRAWLSPACE
    {
        return true;
    }

    return false;
}
