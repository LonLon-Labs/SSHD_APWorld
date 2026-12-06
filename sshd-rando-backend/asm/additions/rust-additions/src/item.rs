#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(unused)]

use crate::actor;
use crate::debug;
use crate::event;
use crate::fix;
use crate::flag;
use crate::math;
use crate::mem;
use crate::player;
use crate::savefile;
use crate::settings;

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

#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct dAcItem {
    pub base:                    actor::dAcOBase,
    pub itemid:                  u16,
    pub _0:                      [u8; 6],
    pub item_model_ptr:          *mut itemModel,
    pub _1:                      [u8; 1840],
    pub state_mgr:               actor::StateMgr,
    pub _2:                      [u8; 832],
    pub actor_list_element:      u32,
    pub _3:                      [u8; 816],
    pub freestanding_y_offset:   f32,
    pub _4:                      [u8; 32],
    pub rot_increment:           math::Vec3s,
    pub model_rot:               math::Vec3s,
    pub final_determined_itemid: u16,
    pub _5:                      [u8; 9],
    pub prevent_timed_despawn:   u8,
    pub prevent_drop:            u8,
    pub _6:                      [u8; 3],
    pub no_longer_waiting:       u8,
    pub _7:                      [u8; 19],
}
assert_eq_size!([u8; 0x1288], dAcItem);

#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct itemModel {
    pub vtable: *mut itemModelVtable,
}
assert_eq_size!([u8; 0x8], itemModel);

#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct itemModelVtable {
    pub _0:               [u8; 0x28],
    pub set_local_matrix:
        extern "C" fn(item_model_ptr: *mut itemModel, world_matrix: *mut math::Matrix),
}
assert_eq_size!([u8; 0x30], itemModelVtable);

#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct dAcTbox {
    pub base:                         actor::dAcOBase,
    pub mdlAnmChr_c:                  [u8; 0xB8],
    pub _0:                           [u8; 0x12E8],
    pub state_mgr:                    [u8; 0x70],
    pub _1:                           [u8; 0xA8],
    pub dowsing_target:               [u8; 0x28],
    pub goddess_chest_dowsing_target: [u8; 0x28],
    pub register_dowsing_target:      [u8; 0x10],
    pub unregister_dowsing_target:    [u8; 0x10],
    pub _2:                           [u8; 0x40],
    pub anim_completion_amount:       f32,
    pub _3:                           [u8; 0x14],
    pub itemid_0x1ff:                 flag::ITEMFLAGS,
    pub item_model_index:             u16,
    pub chest_opened:                 u8,
    pub spawn_sceneflag:              u8,
    pub set_sceneflag:                u8,
    pub chestflag:                    u8,
    pub unk:                          u8,
    pub chest_subtype:                u8,
    pub _4:                           [u8; 2],
    pub is_chest_opened_related:      u8,
    pub _5:                           [u8; 4],
    pub do_obstructed_check:          bool,
    pub _6:                           [u8; 6],
}
assert_eq_size!([u8; 0x19A8], dAcTbox);

// IMPORTANT: when using vanilla code, the start point must be declared in
// symbols.yaml and then added to this extern block.
extern "C" {
    static PLAYER_PTR: *mut player::dPlayer;

    static s_rng: u32;

    static FILE_MGR: *mut savefile::FileMgr;
    static ROOM_MGR: *mut actor::RoomMgr;
    static HARP_RELATED: *mut event::HarpRelated;

    static DUNGEONFLAG_MGR: *mut flag::DungeonflagMgr;
    static SCENEFLAG_MGR: *mut flag::SceneflagMgr;

    static mut STATIC_DUNGEONFLAGS: [u16; 8];
    static mut STATIC_TBOXFLAGS: [u8; 4];
    static mut CURRENT_STAGE_NAME: [u8; 8];
    static mut CURRENT_LAYER: u8;
    static mut CURRENT_ROOM: u8;

    static EQUIPPED_SWORD: u8;
    static mut ITEM_GET_BOTTLE_POUCH_SLOT: u32;
    static mut NUMBER_OF_ITEMS: u32;
    static mut ACTORBASE_PARAM2: u32;

    static mut NEXT_CUSTOM_FLAG: u16;
    static mut NEXT_CUSTOM_FLAG_PENDING: u8;

    static mut CREST_CUSTOM_FLAGS: [u16; 3];

    // Silent realm "Collect all Tears Reward" custom flags, indexed S000, S100,
    // S200, S300 (filled in by the patcher via init_global_variables; 0x3FF =
    // none)
    static mut TRIAL_REWARD_CUSTOM_FLAGS: [u16; 4];

    // Decoupled Goddess Cubes (filled in by the patcher via init_global_variables)
    static GODDESS_CUBE_MAGIC: u32;
    static mut GODDESS_CUBE_CUSTOM_FLAGS: [u16; 32];
    static mut GODDESS_CUBE_ITEM_IDS: [u16; 32];

    // Bird Statues Give Items (filled in by the patcher via init_global_variables)
    static BIRD_STATUE_MAGIC: u32;
    static mut BIRD_STATUE_CUSTOM_FLAGS: [u16; 32];
    static mut BIRD_STATUE_ITEM_IDS: [u16; 32];

    // Pumpkin Shuffle (filled in by the patcher via init_global_variables)
    static PUMPKIN_TABLE_MAGIC: u32;
    static PUMPKIN_TABLE_COUNT: u32;
    static PUMPKIN_TABLE_ENTRIES: [PumpkinEntry; PUMPKIN_TABLE_MAX];

    // Big Pot Shuffle (filled in by the patcher via init_global_variables)
    static BIG_POT_TABLE_MAGIC: u32;
    static BIG_POT_TABLE_COUNT: u32;
    static BIG_POT_TABLE_ENTRIES: [PumpkinEntry; BIG_POT_TABLE_MAX];
    static POT_TABLE_MAGIC: u32;
    static POT_TABLE_COUNT: u32;
    static POT_TABLE_ENTRIES: [PotEntry; POT_TABLE_MAX];
    static BLADE_IMPORTANT_MAGIC: u32;
    static BLADE_IMPORTANT_BITS: [u8; 2048];

    // Barrel Shuffle (filled in by the patcher via init_global_variables)
    static BARREL_TABLE_MAGIC: u32;
    static BARREL_TABLE_COUNT: u32;
    static BARREL_TABLE_ENTRIES: [PumpkinEntry; BARREL_TABLE_MAX];

    // Small tree (Bamboo) Shuffle (filled in by the patcher via
    // init_global_variables)
    static BAMBOO_TABLE_MAGIC: u32;
    static BAMBOO_TABLE_COUNT: u32;
    static BAMBOO_TABLE_ENTRIES: [PumpkinEntry; BAMBOO_TABLE_MAX];

    // Sign (KanbanS) Shuffle (filled in by the patcher via init_global_variables)
    static SIGN_TABLE_MAGIC: u32;
    static SIGN_TABLE_COUNT: u32;
    static SIGN_TABLE_ENTRIES: [PumpkinEntry; SIGN_TABLE_MAX];
    static FREESTANDING_TABLE_MAGIC: u32;
    static FREESTANDING_TABLE_COUNT: u32;
    static FREESTANDING_TABLE_ENTRIES: [FreestandingEntry; FREESTANDING_TABLE_MAX];

    static mut SQUIRRELS_CAUGHT_THIS_PLAY_SESSION: bool;
    static TADTONE_SCENEFLAGS: [u8; 17];

    static RANDOMIZER_SETTINGS: settings::RandomizerSettings;
    static mut dAcOWarp__StateGateOpen: c_void;
    static mut dAcItem__StateGet: actor::ActorState;

    static mut ACTOR_PARAM_POS: *mut math::Vec3f;

    static mut GAME_RELOADER_PTR: *mut actor::GameReloader;

    // Functions

    fn sinf(x: f32) -> f32;
    fn cosf(x: f32) -> f32;
    fn GameReloader__triggerExit(
        game_reloader: *mut actor::GameReloader,
        current_room: u32,
        exit_index: u32,
        force_night: u32,
        force_trial: u32,
    );
    fn getRotFromDegrees(deg: f32) -> u16;
    fn dAcItem__determineFinalItemid(itemid: u64) -> u64;
    fn dAcOmusasabi__stateWaitEnter();
    fn checkParam2OnDestroy(
        param2_s0x18: u8,
        roomid: u32,
        pos: *mut math::Vec3f,
        param_4: u32,
        param_5: *mut c_void,
    ) -> u32;
    fn dRawArcTable_c__getDataFromOarc(
        arc_table: *mut c_void,
        model_name: *const c_char,
        model_path: *const c_char,
    ) -> *mut c_void;
}

fn is_trial_tear_actor(item_actor: *mut dAcItem) -> bool {
    unsafe {
        let actor_itemid = (*item_actor).itemid as u32;
        let final_itemid = (*item_actor).final_determined_itemid as u32;
        let param1_itemid = ((*item_actor).base.basebase.members.param1 & 0x1FF) as u32;

        (43..=46).contains(&actor_itemid)
            || (43..=46).contains(&final_itemid)
            || (43..=46).contains(&param1_itemid)
    }
}

static mut VESSEL_STAGE_CACHE: [u8; 4] = [0; 4];
static mut TRIAL_COMPLETE_TIMER: u32 = 0;
// Set to true only when all 15 tears are collected for the first time during
// the current visit to the realm. Reset to false on realm re-entry so that a
// previously-completed realm does not auto-warp the player.
static mut TRIAL_WARP_PENDING: bool = false;
// Deferred AP reward: stored when the trial completes inside the realm, then
// spawned as an item pickup once the player reloads into the overworld.
static mut PENDING_TRIAL_CUSTOM_FLAG: u16 = 0xFFFF;
static mut PENDING_TRIAL_ITEMID: u16 = 0;

#[no_mangle]
pub extern "C" fn archipelago_silent_realm_tear_fix() {
    unsafe {
        let current_stage = &CURRENT_STAGE_NAME[..4];

        let is_silent_realm = current_stage == b"S000"
            || current_stage == b"S100"
            || current_stage == b"S200"
            || current_stage == b"S300";

        if !is_silent_realm {
            TRIAL_COMPLETE_TIMER = 0;
            // Clear the warp-pending flag whenever we're outside a silent realm.
            // This ensures re-entering the same realm (S100→F100→S100) doesn't
            // re-arm the warp — VESSEL_STAGE_CACHE never changes in that case.
            TRIAL_WARP_PENDING = false;
            // Spawn the deferred AP reward once the player has reloaded into
            // the overworld after trial completion.
            if PENDING_TRIAL_CUSTOM_FLAG != 0xFFFF {
                let item_ptr = give_item_with_archipelago_flag(
                    PENDING_TRIAL_ITEMID as u16,
                    PENDING_TRIAL_CUSTOM_FLAG,
                );
                if !item_ptr.is_null() {
                    PENDING_TRIAL_CUSTOM_FLAG = 0xFFFF;
                }
            }
            return;
        }

        // When entering a new silent realm, reset the Spirit Vessel counter so a
        // completed trial from a previous realm doesn't pollute the new one.
        if VESSEL_STAGE_CACHE != current_stage {
            VESSEL_STAGE_CACHE = current_stage.try_into().unwrap();
            TRIAL_COMPLETE_TIMER = 0;
        }

        // Use the dungeon flags as the authoritative tear count — they are set by
        // the vanilla dungeonflag path (0x71004e3454).
        // All 4 silent realms store their 15 tear bits in STATIC_DUNGEONFLAGS[3].
        // Spirit Vessel target = 1 (the vessel itself) + tears collected.
        let tears_collected = STATIC_DUNGEONFLAGS[3].count_ones() as u16;
        let target = 1u16 + tears_collected;

        // When all 15 tears are collected, bypass dSilentRealmFldMgr (which does
        // not fire with AP items) and trigger trial completion directly.
        if tears_collected >= 15 {
            // Per-realm: (game storyflag, trial reward index into
            // TRIAL_REWARD_CUSTOM_FLAGS, S{x}00 current_room, exit_index).
            // The AP custom flag is NOT hardcoded: the patcher writes each realm's
            // real reward flag into TRIAL_REWARD_CUSTOM_FLAGS (0x3FF = none).
            // Exit data from entrance_shuffle_data.yaml: all realms use exit_index 1.
            //   S000 r00 exit 1 → F000 r00 entrance 83
            //   S100 r00 exit 1 → F100 r00 entrance 48
            //   S200 r02 exit 1 → F200 r02 entrance 5 (Eldin return, room 2!)
            //   S300 r00 exit 1 → F300 r00 entrance 4
            let (completion_storyflag, reward_index, current_room, exit_index): (
                u16,
                usize,
                u32,
                u32,
            ) = if current_stage == b"S000" {
                (919, 0, 0, 1) // Goddess -> F000 r00 entrance 83
            } else if current_stage == b"S100" {
                (921, 1, 0, 1) // Farore  -> F100 r00 entrance 48
            } else if current_stage == b"S200" {
                (920, 2, 2, 1) // Din     -> F200 r02 entrance 5
            } else if current_stage == b"S300" {
                (922, 3, 0, 1) // Nayru   -> F300 r00 entrance 4
            } else {
                return;
            };
            let ap_custom_flag: u16 = core::ptr::read_volatile(core::ptr::addr_of!(
                TRIAL_REWARD_CUSTOM_FLAGS[reward_index]
            ));

            // On the first completion frame, store the AP reward info and storyflag
            // for deferred spawn after the overworld reloads.
            if flag::check_storyflag(completion_storyflag) == 0 {
                // First completion this visit: capture the reward info and arm
                // the warp. The storyflag gates this so re-entry never re-arms.
                let warp_actor =
                    actor::find_actor_by_type(actor::ACTORID::OBJ_WARP, core::ptr::null_mut())
                        as *mut actor::dAcOWarp;
                PENDING_TRIAL_ITEMID = if !warp_actor.is_null() {
                    // Trial gate item id: params1 bits 23-31 (9 bits).
                    (((*warp_actor).base.basebase.members.param1 >> 23) & 0x1FF) as u16
                } else {
                    0 // fallback (should not happen — warp actor is always
                      // present)
                };
                PENDING_TRIAL_CUSTOM_FLAG = ap_custom_flag;
                flag::set_storyflag(completion_storyflag);
                TRIAL_COMPLETE_TIMER = 0;
                TRIAL_WARP_PENDING = true;
            }

            // Count 45 frames then warp to the overworld. Only fires when
            // TRIAL_WARP_PENDING is true (i.e. the realm was completed during
            // this visit), so re-entering a completed realm does not auto-warp.
            // force_trial=0 exits trial mode so the destination stage loads normally.
            if TRIAL_WARP_PENDING {
                TRIAL_COMPLETE_TIMER += 1;
                if TRIAL_COMPLETE_TIMER == 45 {
                    if !GAME_RELOADER_PTR.is_null() {
                        GameReloader__triggerExit(
                            GAME_RELOADER_PTR,
                            current_room,
                            exit_index,
                            2,
                            0,
                        );
                    }
                }
            }
        }
    }
}

// Item ids are 9 bits wide in the game (item actor param1 & 0x1FF), but most
// placement carriers (actor params) only had an 8-bit field for them. Each
// carrier now stores the low 8 bits where it always did and the 9th bit in a
// spare bit, which this combines. Keep the bit positions in sync with the
// patch_* functions in patches/stagepatchhandler.py.
#[inline(always)]
fn item_id_9bit(low8: u32, bit8: u32) -> u16 {
    ((low8 & 0xFF) | ((bit8 & 1) << 8)) as u16
}

// IMPORTANT: when adding functions here that need to get called from the game,
// add `#[no_mangle]` and add a .global *symbolname* to
// additions/rust-additions.asm
#[no_mangle]
pub extern "C" fn give_item(itemid: u16) {
    give_item_with_sceneflag(itemid, 0xFF);
}

#[no_mangle]
pub extern "C" fn give_item_with_sceneflag(itemid: u16, sceneflag: u8) -> *mut dAcItem {
    unsafe {
        // Safety: ROOM_MGR can be null during scene transitions.
        if ROOM_MGR.is_null() {
            return core::ptr::null_mut();
        }

        NUMBER_OF_ITEMS = 0;
        ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;

        let new_itemid = dAcItem__determineFinalItemid(itemid as u64);
        let param1: u32 = (new_itemid as u32) | (sceneflag as u32) << 10 | 0x580000;

        let item_actor: *mut dAcItem = actor::spawn_actor(
            actor::ACTORID::ITEM,
            (*ROOM_MGR).roomid.into(),
            param1,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            0xFFFFFFFF,
        ) as *mut dAcItem;

        if item_actor.is_null() {
            return item_actor;
        }

        ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;
        NUMBER_OF_ITEMS = 0;

        return item_actor;
    }
}

#[no_mangle]
pub extern "C" fn give_item_with_archipelago_flag(itemid: u16, custom_flag: u16) -> *mut dAcItem {
    give_item_with_archipelago_flag_and_trap(itemid, custom_flag, NO_TRAP_ID)
}

/// `trap_id` value meaning "this item is not a trap" (the same 0xF sentinel
/// the item actor's param2 bits 4-7 use for non-trap items).
const NO_TRAP_ID: u8 = 0xF;

/// Like `give_item_with_archipelago_flag`, but when `trap_id` is not
/// `NO_TRAP_ID` the spawned item actor is a real trap: `setup_traps` sees
/// param2 bits 0-3 = 0xF (trappable) and bits 4-7 = the trap id, turns the
/// item into a Rupoor for the frowny face/sound, and `update_traps` fires the
/// effect. Pass a Rupoor (34) as `itemid` for traps so the model matches.
/// `trap_id` is the 0-4 trap index (the same value the AP item buffer derives
/// with `254 - item_id`).
#[no_mangle]
pub extern "C" fn give_item_with_archipelago_flag_and_trap(
    itemid: u16,
    custom_flag: u16,
    trap_id: u8,
) -> *mut dAcItem {
    unsafe {
        // Safety: ROOM_MGR can be null during scene transitions.
        if ROOM_MGR.is_null() {
            return core::ptr::null_mut();
        }

        NUMBER_OF_ITEMS = 0;
        ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;

        // Loftwing and the Bird Statue unlock items must keep their own item id:
        // determineFinalItemid can remap them to rupee logic (wrong model, and the
        // unlock flag would never be set). Same rule as the AP item buffer.
        let new_itemid = if itemid == 219 || bird_statue_unlock_flag_index(itemid as u16).is_some()
        {
            itemid as u64
        } else {
            dAcItem__determineFinalItemid(itemid as u64)
        };

        // Decode custom_flag from eventpatchhandler.py encoding:
        // Bits 0-6: flag (0-127)
        // Bits 7-8: scene selector (0-3)
        // Bit 9: flag_space (0=sceneflag, 1=dungeonflag)
        let flag = (custom_flag & 0x7F) as u32;
        let scene_selector = ((custom_flag >> 7) & 0x3) as u32;
        let flag_space = ((custom_flag >> 9) & 0x1) as u32;

        // Re-encode into param2 format expected by unpack_custom_item_params:
        // Bits 8-14: flag (7 bits)
        // Bits 15-16: scene selector (2 bits)
        // Bit 17: flag_space_trigger (1 bit)
        // Bits 18-23: original_itemid (6 bits, encoded stamina fruit/rupee type)
        // Bits 0-7: unused for custom flags

        // Map itemid to original_itemid encoding (reverse of
        // unpack_custom_item_params)
        let original_itemid: u32 = match new_itemid {
            42 => 1, // Stamina Fruit
            2 => 2,  // Green Rupee
            3 => 3,  // Blue Rupee
            4 => 4,  // Red Rupee
            34 => 5, // Rupoor
            _ => 0,  // Other items don't use original_itemid encoding
        };

        // Pots (group 1) can't also carry an original item id: the group marker
        // occupies the same param2 bits, and dropped items never revert to one.
        let original_field: u32 = if custom_flag & CUSTOM_FLAG_GROUP1 != 0 {
            GROUP1_PARAM2_MARK
        } else {
            original_itemid << 18
        };

        let mut param2: u32 =
            (flag << 8) | (scene_selector << 15) | (flag_space << 17) | original_field;

        // Trap: bits 0-3 = 0xF marks the actor trappable, bits 4-7 = trap id.
        // Non-traps leave both nibbles 0 so setup_traps ignores them.
        if trap_id != NO_TRAP_ID {
            param2 |= 0xF | ((trap_id as u32 & 0xF) << 4);
        }

        // Spawn item with param1 for display, param2 for custom flag.
        // sceneflag=0xFF in bits 10-17 is REQUIRED: check_and_modify_item_actor's
        // replaced code checks `(param1 >> 10) & 0xFF == 0xFF` to set the z-flag
        // that vanilla dAcItem::init needs.  Without 0xFF here the item silently
        // fails to initialise.  Bit 19 (0x080000) enables the rando textbox path
        // and bit 20 (0x100000) is another spawn flag — together with bit 22
        // (0x400000) they form 0x580000, matching give_item_with_sceneflag.
        let param1: u32 = (new_itemid as u32) | (0xFFu32 << 10) | 0x580000;

        // Pass param2 directly to spawn_actor so it gets set atomically
        // via ACTORBASE_PARAM2 within spawn_actor itself.
        // Previously we set ACTORBASE_PARAM2 before calling spawn_actor,
        // but spawn_actor overwrites ACTORBASE_PARAM2 with its parameter.
        let item_actor: *mut dAcItem = actor::spawn_actor(
            actor::ACTORID::ITEM,
            (*ROOM_MGR).roomid.into(),
            param1,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            param2,
        ) as *mut dAcItem;

        if item_actor.is_null() {
            ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;
            NUMBER_OF_ITEMS = 0;
            return item_actor;
        }

        ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;
        NUMBER_OF_ITEMS = 0;

        return item_actor;
    }
}

#[no_mangle]
pub extern "C" fn init_appearing_chest_subtype(tbox: *mut dAcTbox) -> *mut dAcTbox {
    unsafe {
        let param1 = (*tbox).base.basebase.members.param1;
        let spawn_sceneflag = (param1 >> 0x14) & 0xFF;

        if spawn_sceneflag != 0xFF && flag::check_local_sceneflag(spawn_sceneflag) == 0 {
            (*tbox).chest_subtype = 0;
        } else {
            (*tbox).chest_subtype = ((param1 >> 4) & 0x3) as u8;
        }

        // Replaced instructions
        asm!("mov w8, #0x1995", "mov w1, #0xFFFFFFFF");
        return tbox;
    }
}

#[no_mangle]
pub extern "C" fn spawn_appeared_chest(tbox: *mut dAcTbox) -> *mut dAcTbox {
    unsafe {
        let w9_bkp: u32;
        asm!("mov {0:w}, w9", out(reg) w9_bkp);
        asm!("mov x19, {0:x}", in(reg) tbox);

        if 0.910 > (*tbox).anim_completion_amount && (*tbox).anim_completion_amount > 0.905 {
            // Safety: ROOM_MGR can be null during scene transitions.
            if ROOM_MGR.is_null() {
                asm!("ldr w8, [{0:x}, #0x1988]", in(reg) tbox);
                asm!("mov w9, {0:w}", in(reg) w9_bkp);
                return tbox;
            }

            let mut new_param1 = (*tbox).base.basebase.members.param1;

            let current_pos = (*tbox).base.members.base.pos;
            let new_pos: *mut math::Vec3f = &mut math::Vec3f {
                x: current_pos.x,
                y: current_pos.y,
                z: current_pos.z,
            } as *mut math::Vec3f;

            let current_rot = (*tbox).base.members.base.rot;
            let new_rot: *mut math::Vec3s = &mut math::Vec3s {
                x: 0xFF00 | (*tbox).set_sceneflag as u16,
                y: current_rot.y,
                z: (((*tbox).chestflag as u16) << 9) | ((*tbox).itemid_0x1ff as u16),
            } as *mut math::Vec3s;

            let new_scale: *mut math::Vec3f = &mut math::Vec3f {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            } as *mut math::Vec3f;

            actor::spawn_actor(
                actor::ACTORID::TBOX,
                (*ROOM_MGR).roomid.into(),
                new_param1,
                new_pos,
                new_rot,
                new_scale,
                (*tbox).base.members.base.param2,
            );
        }

        asm!("ldr w8, [{0:x}, #0x1988]", in(reg) tbox);
        asm!("mov w9, {0:w}", in(reg) w9_bkp);
        return tbox;
    }
}

#[no_mangle]
pub extern "C" fn hide_appearing_chest(tbox: *mut dAcTbox) {
    unsafe {
        (*tbox).base.members.base.pos.y -= 10000.0;
    }
}

// ---------------------------------------------------------------------------
// Archipelago custom flag IDs
//
// A custom flag ID is a u16:
//   bits 0-6  : bit within a 128-bit flag page
//   bits 7-8  : page selector (0-3)
//   bit  9    : flag space (0 = sceneflags, 1 = dungeonflags)
//   bit  10   : group (0 = original pages, 1 = extended pages)
// Actors only have room for the low 10 bits in param2 bits 8-17. The group
// is implicit for actors that can only ever be one group (pots are group 1),
// and is carried on the spawned item actor as GROUP1_PARAM2_MARK.
//
// Group 0 uses scene indexes 6/13/16/19, the only indexes no stage maps to.
// Group 1 uses indexes 26-29, which no stage maps to either: they exist only
// as reserved padding in the save file's flag arrays (see savefile.rs).
// Keep this in sync with the tables in ap-ipc, the Python client and
// _build_custom_flag_mapping in the APWorld.
// ---------------------------------------------------------------------------

/// Sentinel for "no custom flag" in the low 10 bits (also: selector 3, bit
/// 127).
pub const CUSTOM_FLAG_NONE: u16 = 0x3FF;
/// Group bit in a full (u16) custom flag ID.
pub const CUSTOM_FLAG_GROUP1: u16 = 0x400;
/// Group bit for custom flag group 2 (scene/dungeon indexes 30-33, which sit
/// in reserved padding in the save file; see savefile.rs). Full u16 IDs only.
pub const CUSTOM_FLAG_GROUP2: u16 = 0x800;
/// Marker stored in an item actor's param2 bits 18-23 meaning "this custom
/// flag belongs to group 1". Bits 18-23 normally hold the original item id
/// (values 0-5) or 0x3F for actors spawned with param2 = 0xFFFFFFFF, so 0x20
/// (only bit 23 set) never occurs for group 0.
pub const GROUP1_PARAM2_MARK: u32 = 0x20 << 18;
/// Marker stored in an item actor's param2 bits 18-23 meaning "this custom
/// flag belongs to group 2" (grass shuffle). 0x22 is unused by the other
/// markers.
pub const GROUP2_PARAM2_MARK: u32 = 0x22 << 18;
const PARAM2_ORIGINAL_ITEM_FIELD: u32 = 0x3F << 18;

const GROUP0_SCENE_INDEXES: [u16; 4] = [6, 13, 16, 19];
pub const GROUP1_FIRST_SCENE_INDEX: u16 = 26;
/// First scene/dungeon index of custom flag group 2 (indexes 30-33).
pub const GROUP2_FIRST_SCENE_INDEX: u16 = 30;

/// Splits a custom flag ID into (flag_space, scene_index, bit).
#[inline]
pub fn decode_custom_flag(custom_flag: u16) -> (u16, u16, u16) {
    let bit = custom_flag & 0x7F;
    let selector = (custom_flag >> 7) & 0x3;
    let flag_space = (custom_flag >> 9) & 0x1;
    let sceneindex = if custom_flag & CUSTOM_FLAG_GROUP2 != 0 {
        GROUP2_FIRST_SCENE_INDEX + selector
    } else if custom_flag & CUSTOM_FLAG_GROUP1 != 0 {
        GROUP1_FIRST_SCENE_INDEX + selector
    } else {
        GROUP0_SCENE_INDEXES[selector as usize]
    };
    (flag_space, sceneindex, bit)
}

/// True if an item actor's param2 carries the group 1 marker.
#[inline]
pub fn param2_is_group1(param2: u32) -> bool {
    (param2 & PARAM2_ORIGINAL_ITEM_FIELD) == GROUP1_PARAM2_MARK
}

/// True if an item actor's param2 carries the group 2 marker.
#[inline]
pub fn param2_is_group2(param2: u32) -> bool {
    (param2 & PARAM2_ORIGINAL_ITEM_FIELD) == GROUP2_PARAM2_MARK
}

/// The full custom flag ID (including the group bit) stored in an item
/// actor's param2. Returns the low 10 bits unchanged for the sentinel.
#[inline]
pub fn custom_flag_id_from_item_param2(param2: u32) -> u16 {
    let local = ((param2 >> 8) & 0x3FF) as u16;
    if local != CUSTOM_FLAG_NONE && param2_is_group1(param2) {
        local | CUSTOM_FLAG_GROUP1
    } else if local != CUSTOM_FLAG_NONE && param2_is_group2(param2) {
        local | CUSTOM_FLAG_GROUP2
    } else {
        local
    }
}

/// Decode a custom flag ID and set the corresponding global
/// sceneflag or dungeonflag.  Also pre-sets LAST_AP_ITEM_FLAG_ID so the
/// item-216 textbox can look up the correct item/player name.
/// Does nothing when the low 10 bits are the 0x3FF sentinel (no custom flag).
unsafe fn set_ap_custom_flag(custom_flag: u16) {
    if custom_flag & 0x3FF == CUSTOM_FLAG_NONE {
        return;
    }

    let (flag_space, sceneindex, flag_val) = decode_custom_flag(custom_flag);

    match flag_space {
        0 => flag::set_global_sceneflag(sceneindex, flag_val),
        1 => flag::set_global_dungeonflag(sceneindex, flag_val),
        _ => {},
    }

    // Pre-set LAST_AP_ITEM_FLAG_ID so that when the item-get event fires
    // for item 216, the textbox handler (cmd 81) can look up the correct
    // item name and player name.  setup_traps() normally reads this from
    // param2, but since we spawn via give_item() (param2=0xFFFFFFFF),
    // setup_traps won't find a valid flag there.
    core::ptr::write_volatile(core::ptr::addr_of_mut!(LAST_AP_ITEM_FLAG_ID), custom_flag);
}

#[no_mangle]
pub extern "C" fn handle_crest_hit_give_item(crest_actor: *mut actor::dAcOSwSwordBeam) {
    unsafe {
        // Reset position so that we don't void out before getting the items
        let position = math::Vec3f {
            x: 0.0,
            y: 0.0,
            z: 304.0,
        };
        (*PLAYER_PTR).obj_base_members.base.pos = position;

        // Goddess Sword Reward
        if flag::check_local_sceneflag(50) == 0 {
            // Item id: params1 bits 24-31 + params2 bit 22 (9th bit).
            let goddess_sword_reward: u16 = item_id_9bit(
                (*crest_actor).base.basebase.members.param1 >> 0x18,
                (*crest_actor).base.members.base.param2 >> 22,
            );
            // Directly set the AP custom flag in game memory so the AP client
            // detects this location as checked.  This is more reliable than
            // the NEXT_CUSTOM_FLAG→param2 chain for crest items because all
            // three rewards may spawn in rapid succession.
            let cf = core::ptr::read_volatile(core::ptr::addr_of!(CREST_CUSTOM_FLAGS[0]));
            set_ap_custom_flag(cf);
            give_item(goddess_sword_reward);
            flag::set_local_sceneflag(50);
            return;
        }
        if (EQUIPPED_SWORD < 2) {
            return;
        }

        // Longsword Reward
        if flag::check_local_sceneflag(51) == 0 {
            // Item id: params1 bits 16-23 + params2 bit 21 (9th bit).
            let longsword_reward: u16 = item_id_9bit(
                (*crest_actor).base.basebase.members.param1 >> 0x10,
                (*crest_actor).base.members.base.param2 >> 21,
            );
            let cf = core::ptr::read_volatile(core::ptr::addr_of!(CREST_CUSTOM_FLAGS[1]));
            set_ap_custom_flag(cf);
            give_item(longsword_reward);
            flag::set_local_sceneflag(51);
            return;
        }
        if (EQUIPPED_SWORD < 3) {
            return;
        }

        // White Sword Reward
        if flag::check_local_sceneflag(52) == 0 {
            // Item id: params2 bits 24-31 + bit 23 (9th bit).
            let whitesword_reward: u16 = item_id_9bit(
                (*crest_actor).base.members.base.param2 >> 0x18,
                (*crest_actor).base.members.base.param2 >> 23,
            );
            let cf = core::ptr::read_volatile(core::ptr::addr_of!(CREST_CUSTOM_FLAGS[2]));
            set_ap_custom_flag(cf);
            give_item(whitesword_reward);
            flag::set_local_sceneflag(52);
        }
    }
}

/// Story flags set by striking each of the 27 Goddess Cubes, in ascending
/// order. Must match GODDESS_CUBE_STORYFLAGS in stagepatchhandler.py, which
/// indexes the GODDESS_CUBE_CUSTOM_FLAGS / GODDESS_CUBE_ITEM_IDS tables
/// written by the patcher.
const GODDESS_CUBE_STORYFLAGS: [u16; 27] = [
    227, 228, 229, 230, 231, 234, 235, 236, 237, 238, 239, 240, 241, 242, 243, 244, 245, 246, 247,
    248, 249, 250, 251, 252, 254, 255, 256,
];

static mut GODDESS_CUBE_TICK: u32 = 0;

/// "CUBE" as a little-endian u32; the patcher writes it next to the cube
/// tables only when decoupled cubes have items. Anything else means the tables
/// weren't patched in (or the bytes aren't ours), so the handler must not act
/// on them.
const GODDESS_CUBE_MAGIC_VALUE: u32 = 0x4542_5543;

/// Decode a custom flag ID and check the corresponding global
/// sceneflag or dungeonflag (the counterpart of `set_ap_custom_flag`).
unsafe fn check_ap_custom_flag(custom_flag: u16) -> bool {
    let (flag_space, sceneindex, flag_val) = decode_custom_flag(custom_flag);

    match flag_space {
        0 => flag::check_global_sceneflag(sceneindex, flag_val) != 0,
        1 => flag::check_global_dungeonflag(sceneindex, flag_val) != 0,
        _ => false,
    }
}

/// Decoupled Goddess Cubes: when a cube's story flag gets set (by striking
/// it), give that cube's randomized item with the normal item-get animation
/// and mark the location as checked through its AP custom flag.
///
/// Does nothing for cubes whose custom flag is 0x3FF, which is every cube
/// unless the "Decouple Goddess Cubes and Chests" setting is on. Called every
/// frame from the main loop but only does real work every few frames.
pub fn handle_goddess_cube_items() {
    unsafe {
        // Cheapest check first: no patched tables, nothing to do. Also keeps
        // zeroed/garbage memory from being read as custom flags and item ids.
        if core::ptr::read_volatile(core::ptr::addr_of!(GODDESS_CUBE_MAGIC))
            != GODDESS_CUBE_MAGIC_VALUE
        {
            return;
        }

        GODDESS_CUBE_TICK = GODDESS_CUBE_TICK.wrapping_add(1);
        if GODDESS_CUBE_TICK % 10 != 0 {
            return;
        }

        // Same safety conditions as item delivery from the AP buffer
        if ap_stage_cooldown_active() {
            return;
        }
        if &CURRENT_STAGE_NAME[..4] == b"F000" && (CURRENT_LAYER == 26 || CURRENT_LAYER == 29) {
            return;
        }
        if PLAYER_PTR.is_null() || ROOM_MGR.is_null() {
            return;
        }

        for index in 0..GODDESS_CUBE_STORYFLAGS.len() {
            let custom_flag =
                core::ptr::read_volatile(core::ptr::addr_of!(GODDESS_CUBE_CUSTOM_FLAGS[index]));
            if custom_flag == 0x3FF {
                continue;
            }
            if flag::check_storyflag(GODDESS_CUBE_STORYFLAGS[index]) == 0 {
                continue;
            }
            // Already given (the custom flag is set once the location is checked)
            if check_ap_custom_flag(custom_flag) {
                continue;
            }
            // Wait until Link can actually receive the item, then try again
            if player_is_busy() {
                return;
            }

            let item_id =
                core::ptr::read_volatile(core::ptr::addr_of!(GODDESS_CUBE_ITEM_IDS[index]));
            // Trap pseudo-items (249..=254, trap id = 254 - item id) are given as a
            // real trap actor: a Rupoor carrying the trap id, so the effect fires
            // instead of showing the generic Archipelago item.
            let item_actor = if (249..=254).contains(&item_id) {
                give_item_with_archipelago_flag_and_trap(34, custom_flag, (254 - item_id) as u8)
            } else {
                give_item_with_archipelago_flag(item_id, custom_flag)
            };
            if item_actor.is_null() {
                return;
            }
            (*item_actor).prevent_timed_despawn = 1;

            // Mark the location as checked right away, which also pre-sets
            // LAST_AP_ITEM_FLAG_ID so the item textbox shows the right item/player.
            // This is also what keeps us from spawning the item again next frame.
            set_ap_custom_flag(custom_flag);

            // One cube per call so two items never spawn in the same frame
            return;
        }
    }
}

// ============================================================================
// Forced dungeon small-key counts (Key Rings / Skeleton Key)
//
// Ported from the old Python client (ItemSystemIntegration.py
// `_ensure_dungeon_keys_set` / `reapply_forced_dungeon_keys`). A Key Ring
// forces its dungeon's small key count (current + obtained nibbles) to 4, the
// Skeleton Key forces every dungeon to 5, and the value is re-asserted every
// frame so spending keys on doors never lowers it. A Key Ring arriving after
// the Skeleton Key never downgrades a dungeon (high-water mark).
//
// State: FORCED_DUNGEON_KEYS is a high-water cache. It is (re)seeded from the
// save file (obtained nibble >= 4 can only come from a forced count, real
// dungeons contain at most 3 small keys), so no extra save flag is needed and
// a reboot / reload keeps working. It is cleared on the title screen so a
// different save file in the same session starts clean.
// ============================================================================

/// Scene indices (FA.dungeonflags) of the dungeons that have Key Rings. Index
/// = Key Ring item id - 220 = Small Key item id - 200.
const DUNGEON_KEY_SCENES: [usize; 7] = [
    11, // Skyview Temple
    17, // Lanayru Mining Facility
    12, // Ancient Cistern
    15, // Fire Sanctuary
    18, // Sandship
    20, // Sky Keep
    9,  // Lanayru Caves
];

const KEY_RING_FORCED_COUNT: u16 = 4;
const SKELETON_FORCED_COUNT: u16 = 5;

static mut FORCED_DUNGEON_KEYS: [u16; 7] = [0; 7];

fn dungeon_key_slot_for_scene(scene_index: usize) -> Option<usize> {
    DUNGEON_KEY_SCENES.iter().position(|&s| s == scene_index)
}

/// Raise (never lower) the forced count of a dungeon.
unsafe fn raise_forced_dungeon_key_count(slot: usize, count: u16) {
    if count > FORCED_DUNGEON_KEYS[slot] {
        FORCED_DUNGEON_KEYS[slot] = count;
    }
}

/// Current forced key count of a dungeon (0 = not forced). Also picks up a
/// forced count that is stored in the save file but not yet in the cache.
unsafe fn forced_dungeon_key_count(slot: usize) -> u16 {
    if !FILE_MGR.is_null() {
        let key_word = (*FILE_MGR).FA.dungeonflags[DUNGEON_KEY_SCENES[slot]][1];
        let obtained = (key_word >> 4) & 0xF;
        if obtained >= SKELETON_FORCED_COUNT {
            raise_forced_dungeon_key_count(slot, SKELETON_FORCED_COUNT);
        } else if obtained >= KEY_RING_FORCED_COUNT {
            raise_forced_dungeon_key_count(slot, KEY_RING_FORCED_COUNT);
        }
    }
    FORCED_DUNGEON_KEYS[slot]
}

/// Write `count` into both nibbles (current + obtained) of a dungeon's key
/// counter. The save file (FA) is per-scene so it is always safe to write;
/// STATIC_DUNGEONFLAGS only holds the currently loaded dungeon, so it is only
/// written when that dungeon is the current one.
unsafe fn write_dungeon_key_count(scene_index: usize, count: u16) {
    let key_bits = (count << 4) | count;

    if !FILE_MGR.is_null() {
        let old = (*FILE_MGR).FA.dungeonflags[scene_index][1];
        let new = (old & 0xFF00) | key_bits;
        if old != new {
            (*FILE_MGR).FA.dungeonflags[scene_index][1] = new;
        }
    }

    if !DUNGEONFLAG_MGR.is_null() && (*DUNGEONFLAG_MGR).sceneindex as usize == scene_index {
        let old = STATIC_DUNGEONFLAGS[1];
        let new = (old & 0xFF00) | key_bits;
        if old != new {
            STATIC_DUNGEONFLAGS[1] = new;
        }
    }
}

/// Re-assert every forced dungeon key count. Called once per frame from the
/// main loop.
pub fn reapply_forced_dungeon_keys() {
    unsafe {
        // Title screen / save selection: drop the cache so another save file
        // doesn't inherit this one's forced counts.
        if &CURRENT_STAGE_NAME[..4] == b"F000"
            && (CURRENT_LAYER == 26 || CURRENT_LAYER == 28 || CURRENT_LAYER == 29)
        {
            FORCED_DUNGEON_KEYS = [0; 7];
            return;
        }

        if FILE_MGR.is_null() {
            return;
        }

        for slot in 0..DUNGEON_KEY_SCENES.len() {
            let count = forced_dungeon_key_count(slot);
            if count > 0 {
                write_dungeon_key_count(DUNGEON_KEY_SCENES[slot], count);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn handle_custom_item_get(item_actor: *mut dAcItem) -> u16 {
    const BK_TO_FLAGINDEX: [usize; 7] = [
        12,  // AC BK - item id 25
        15,  // FS BK - item id 26
        18,  // SSH BK - item id 27
        255, // unused, shouldn't happen
        11,  // SVT BK - item id 29
        14,  // ET - item id 30
        17,  // LMF - item id 31
    ];

    const SK_TO_FLAGINDEX: [usize; 7] = [
        11, // SVT SK - item id 200
        17, // LMF SK - item id 201
        12, // AC SK - item id 202
        15, // FS SK - item id 203
        18, // SSH SK - item id 204
        20, // SK SK - item id 205
        9,  // Caves SK - item id 206
    ];

    const MAP_TO_FLAGINDEX: [usize; 7] = [
        11, // SVT MAP - item id 207
        14, // ET MAP - item id 208
        17, // LMF MAP - item id 209
        12, // AC MAP - item id 210
        15, // FS MAP - item id 211
        18, // SSH MAP - item id 212
        20, // SK MAP - item id 213
    ];

    // Key rings (item ids 220-226) and the Skeleton Key (227) use
    // DUNGEON_KEY_SCENES (same order / scene indices as SK_TO_FLAGINDEX).

    unsafe {
        let itemid = (*item_actor).itemid;

        let mut dungeon_item_mask = 0;

        if (itemid >= 25 && itemid <= 27) || (itemid >= 29 && itemid <= 31) {
            dungeon_item_mask = 0x80; // boss keys
        }

        if dungeon_item_mask == 0 {
            if itemid >= 200 && itemid <= 206 {
                dungeon_item_mask = 0x0F; // small keys
            }
        }

        if dungeon_item_mask == 0 {
            if itemid >= 207 && itemid <= 213 {
                dungeon_item_mask = 0x02; // maps
            }
        }

        if dungeon_item_mask != 0 {
            let current_scene_index = (*DUNGEONFLAG_MGR).sceneindex as usize;
            let mut dungeon_item_scene_index = 0xFF;

            if dungeon_item_mask == 0x80 {
                dungeon_item_scene_index = BK_TO_FLAGINDEX[(itemid - 25) as usize];
            }

            if dungeon_item_mask == 0x0F {
                dungeon_item_scene_index = SK_TO_FLAGINDEX[(itemid - 200) as usize];
            }

            if dungeon_item_mask == 0x02 {
                dungeon_item_scene_index = MAP_TO_FLAGINDEX[(itemid - 207) as usize];
            }

            // A real Small Key for a dungeon that is under a forced Key Ring /
            // Skeleton Key count must not bump the count (it would desync the
            // forced 4/5 value), so it is swallowed.
            let suppress_real_key = dungeon_item_mask == 0x0F
                && match dungeon_key_slot_for_scene(dungeon_item_scene_index) {
                    Some(slot) => forced_dungeon_key_count(slot) > 0,
                    None => false,
                };

            // Set the local flag if the item is in its vanilla scene.
            if current_scene_index == dungeon_item_scene_index {
                if dungeon_item_mask != 0x0F {
                    STATIC_DUNGEONFLAGS[0] |= dungeon_item_mask;
                } else if !suppress_real_key {
                    let mut current_key_count = STATIC_DUNGEONFLAGS[1] & 0xF;
                    let mut obtained_key_count = (STATIC_DUNGEONFLAGS[1] >> 4) & 0xF;
                    current_key_count += 1;
                    obtained_key_count += 1;
                    STATIC_DUNGEONFLAGS[1] = (obtained_key_count << 4) | current_key_count;
                }
            }
            // Otherwise, set the global flag.
            if dungeon_item_mask != 0x0F {
                (*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][0] |= dungeon_item_mask;
            } else if !suppress_real_key {
                let mut current_key_count =
                    (*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][1] & 0xF;
                let mut obtained_key_count =
                    ((*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][1] >> 4) & 0xF;
                current_key_count += 1;
                obtained_key_count += 1;
                (*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][1] =
                    (obtained_key_count << 4) | current_key_count;
            }
        }

        // Key Ring: force the specific dungeon's small keys to 4. From now on
        // reapply_forced_dungeon_keys() re-asserts this every frame.
        if itemid >= 220 && itemid <= 226 {
            let slot = (itemid - 220) as usize;
            raise_forced_dungeon_key_count(slot, KEY_RING_FORCED_COUNT);
            write_dungeon_key_count(DUNGEON_KEY_SCENES[slot], forced_dungeon_key_count(slot));
        }

        // Skeleton Key: force ALL dungeons' small keys to 5.
        if itemid == 227 {
            for slot in 0..DUNGEON_KEY_SCENES.len() {
                raise_forced_dungeon_key_count(slot, SKELETON_FORCED_COUNT);
                write_dungeon_key_count(DUNGEON_KEY_SCENES[slot], forced_dungeon_key_count(slot));
            }
        }

        // Get necessary params for setting a custom flag if this item has one
        let unpacked_params = unpack_custom_item_params(item_actor);
        let flag = unpacked_params.flag;
        let sceneindex = unpacked_params.sceneindex;
        let flag_space_trigger = unpacked_params.flag_space_trigger;
        let original_itemid = unpacked_params.original_itemid;
        let raw_custom_flag: u32 = ((*item_actor).base.members.base.param2 >> 8) & 0x3FF;

        let is_trial_tear = is_trial_tear_actor(item_actor);

        // Guard invalid raw custom flags: dynamically-spawned items can have
        // param2==0, which yields raw_custom_flag==0 and must NOT write any
        // global flag. But legitimate AP custom flags may have flag==0 in the
        // lower 7 bits (e.g. raw 640), so do not reject based on flag==0.
        //
        // Spirit Vessel is managed entirely by archipelago_silent_realm_tear_fix()
        // (main loop, every frame) using the Dungeonflags.
        // Grass blade item (blade mode): set the blade's own 16-bit flag (see
        // grass_blade_cut).
        if ((*item_actor).base.members.base.param2 & PARAM2_ORIGINAL_ITEM_FIELD)
            == BLADE_PARAM2_MARK
        {
            if let Some(blade_flag) = blade_side_take(item_actor as *mut c_void) {
                // The blade's names were queued for its textbox in setup_traps.
                set_blade_flag(blade_flag);
            }
        }

        // No per-tear FlagMgr writes are needed here.
        if !is_trial_tear && raw_custom_flag != 0 && raw_custom_flag != 0x3FF {
            // Use different flag spaces depending on the value of the
            // flag_space_trigger
            match flag_space_trigger {
                0 => flag::set_global_sceneflag(sceneindex as u16, flag as u16),
                1 => flag::set_global_dungeonflag(sceneindex as u16, flag as u16),
                _ => {},
            }
        }

        // NOTE: LAST_AP_ITEM_FLAG_ID is NOT set here.
        // handle_custom_item_get runs in stateGet which fires AFTER the
        // event flow.  Writing the flag_id here would RE-SET it after
        // cmd 81 already consumed and cleared it, leaving a stale value
        // that the NEXT item-216 pickup could read.  setup_traps()
        // (stateWait*GetDemoUpdate) and cmd 80 (NPC event flows) both
        // set LAST_AP_ITEM_FLAG_ID BEFORE the event fires, which is the
        // correct timing.

        // Progressive Bow spawned by AP: give the tier the client asked for. The
        // game re-tiers the actor from the item flags, which made the first Bow
        // pick up as an Iron Bow. The tag is only trusted inside the window that
        // BOW_RECENT_FRAMES covers, so a reused actor address can't match later.
        if BOW_RECENT_FRAMES > 0 && item_actor == AP_BOW_ACTOR && AP_BOW_TIER != 0 {
            (*item_actor).final_determined_itemid = AP_BOW_TIER;
            (*item_actor).itemid = AP_BOW_TIER as _;
            AP_BOW_ACTOR = core::ptr::null_mut();
            return AP_BOW_TIER;
        }

        return (*item_actor).final_determined_itemid;
    }
}

#[repr(C)]
pub struct UnpackedParams {
    pub flag:               u32,
    pub sceneindex:         u32,
    pub flag_space_trigger: u32,
    pub original_itemid:    u32,
}

// Unpacks our custom item params into separate variables
#[no_mangle]
pub extern "C" fn unpack_custom_item_params(item_actor: *mut dAcItem) -> UnpackedParams {
    unsafe {
        let param2: u32 = (*item_actor).base.members.base.param2;
        let flag: u32 = (param2 & (0x00007F00)) >> 8;
        let selector: u32 = (param2 & (0x00018000)) >> 15;
        let flag_space_trigger: u32 = (param2 & (0x00020000)) >> 17;
        let is_group1 = param2_is_group1(param2);
        let is_group2 = param2_is_group2(param2);
        // Group 1 items carry GROUP1_PARAM2_MARK in bits 18-23 instead of an
        // original item id.
        let mut original_itemid: u32 = if is_group1 || is_group2 {
            0
        } else {
            (param2 & PARAM2_ORIGINAL_ITEM_FIELD) >> 18
        };

        // Transform the selector into one of the unused scene indexes
        let sceneindex: u32 = if is_group2 {
            (GROUP2_FIRST_SCENE_INDEX as u32) + selector
        } else if is_group1 {
            (GROUP1_FIRST_SCENE_INDEX as u32) + selector
        } else {
            GROUP0_SCENE_INDEXES[selector as usize] as u32
        };

        // Transform the original_itemid into its proper itemid
        match original_itemid {
            1 => original_itemid = 42, // Stamina Fruit
            2 => original_itemid = 2,  // Green Rupee
            3 => original_itemid = 3,  // Blue Rupee
            4 => original_itemid = 4,  // Red Rupee
            5 => original_itemid = 34, // Rupoor
            _ => {},
        }

        return UnpackedParams {
            flag,
            sceneindex,
            flag_space_trigger,
            original_itemid,
        };
    }
}

// Textbox setting (RandomizerSettings.item_textbox_mode, see settings.rs).
// The classes mirror ITEM_TABLE in SSHD_APWorld/Items.py (IC.filler /
// IC.useful / IC.progression). Any item id not listed here counts as
// progression, so it keeps its textbox unless the mode is All.
const TEXTBOX_CLASS_FILLER: u8 = 0;
const TEXTBOX_CLASS_USEFUL: u8 = 1;
const TEXTBOX_CLASS_PROGRESSION: u8 = 2;

fn textbox_item_class(itemid: u16) -> u8 {
    match itemid {
        // Filler: rupees, hearts, arrows, bombs, deku seeds, stamina fruit, bugs,
        // medals, common and rare treasures, shields, and the misc filler items.
        // 216 (Archipelago Item, the placeholder for remote items) is deliberately
        // NOT here: its real classification is not known on the game side.
        2
        | 3
        | 4
        | 6
        | 8
        | 32..=34
        | 40..=42
        | 57
        | 60
        | 63
        | 64
        | 70
        | 72
        | 100..=104
        | 114
        | 116
        | 125
        | 128
        | 131
        | 134
        | 141..=152
        | 161..=176 => TEXTBOX_CLASS_FILLER,
        // Useful: small key, maps, heart container, heart piece.
        1 | 50 | 93 | 94 | 207..=213 => TEXTBOX_CLASS_USEFUL,
        _ => TEXTBOX_CLASS_PROGRESSION,
    }
}

// Whether this item's textbox is removed for the given item_textbox_mode:
// 0 = Off (everything has a textbox), 1 = Rupees, 2 = All Filler Items,
// 3 = All Non-Important (only progression keeps its textbox), 4 = All.
fn textbox_removed_for_mode(itemid: u16, mode: u8) -> bool {
    // Archipelago items never keep their textbox: keeping it makes the get wait
    // forever during a sword swing, roll, or spin attack (softlock). This
    // matches All mode, which doesn't softlock.
    if itemid == 216 {
        return true;
    }
    textbox_removed_for_class(itemid, textbox_item_class(itemid), mode)
}

/// Whether the current Item Textbox Mode removes this item's textbox. The
/// silent path only runs when it does, so items whose textbox the mode keeps
/// still show their message.
pub unsafe fn silent_textbox_removed(itemid: u16) -> bool {
    // Placeholders (216) use the textbox decision of the actor being picked up,
    // recorded by note_ap_pickup_textbox from setup_traps. The mode-based answer
    // is always true for 216, which skipped every AP textbox in every mode.
    if itemid == 216 {
        return AP_PICKUP_TEXTBOX_REMOVED;
    }
    textbox_removed_for_mode(itemid, RANDOMIZER_SETTINGS.item_textbox_mode)
}

/// Textbox decision (true = no textbox) of the AP placeholder being picked up.
/// Defaults to true, the old behavior, until setup_traps records one.
pub static mut AP_PICKUP_TEXTBOX_REMOVED: bool = true;

/// Records the textbox decision of an AP placeholder pickup. The decision is
/// the bit 9 that spawn_item_on_destroy_marked and check_and_modify_item_actor
/// set on the actor from the Item Textbox Mode and the item's class.
pub unsafe fn note_ap_pickup_textbox(item_actor: *mut dAcItem) {
    AP_PICKUP_TEXTBOX_REMOVED = ((*item_actor).base.basebase.members.param1 & 0x200) != 0;
}

/// Holds placed Archipelago items (id 216) on the ground while Link is rolling
/// or spin attacking, and releases them when the move ends. no_longer_waiting
/// = 0 is what the get-start check treats as "still waiting", so an item can't
/// be collected mid-roll or mid-spin, where the item-get wait never finishes.
/// Runs every frame from apply_pending_ap_string_args (event.rs).
pub fn hold_ap_items_for_roll_and_spin() {
    unsafe {
        if PLAYER_PTR.is_null() {
            return;
        }
        let action = core::ptr::read_unaligned(
            core::ptr::addr_of!((*PLAYER_PTR).current_action) as *const u32
        );
        let busy = if action == crate::player::PLAYER_ACTIONS::ROLL as u32 {
            ap_placeholder_near_player(ROLL_HOLD_RADIUS_SQ)
        } else if action == crate::player::PLAYER_ACTIONS::SPIN_ATTACK as u32 {
            ap_placeholder_near_player(SPIN_HOLD_RADIUS_SQ)
        } else {
            false
        };
        let flags = (PLAYER_PTR as *mut u8).add(0x460) as *mut u32;
        let current = core::ptr::read_unaligned(flags);
        if busy {
            if current & ROLL_SPIN_PICKUP_BIT == 0 {
                core::ptr::write_unaligned(flags, current | ROLL_SPIN_PICKUP_BIT);
                ROLL_SPIN_BIT_SET_BY_US = true;
            }
        } else if ROLL_SPIN_BIT_SET_BY_US {
            let now = core::ptr::read_unaligned(flags);
            core::ptr::write_unaligned(flags, now & !ROLL_SPIN_PICKUP_BIT);
            ROLL_SPIN_BIT_SET_BY_US = false;
        }
    }
}

/// Keeps placed Archipelago drops (grass, pots, signs, pumpkins:
/// prevent_timed_despawn set) from timing out. The timed-despawn countdown is
/// the u16 at actor+0x1266. The game (FUN_71004d94cc) decrements it every
/// frame, and when it reaches 0 the actor is signalled for removal, about 10 s
/// after spawning. Reset it each frame so it never reaches 0 while the drop is
/// placed.
pub fn keep_placed_drops_alive() {
    unsafe {
        actor::for_each_actor_by_type(actor::ACTORID::ITEM, |a| {
            let it = a as *mut dAcItem;
            if (*it).prevent_timed_despawn == 0 {
                return;
            }
            core::ptr::write_unaligned((it as *mut u8).add(0x1266) as *mut u16, 0xFFFF);
        });
    }
}

/// Test bit for the roll/spin pickup hold (player action_flags, +0x460; the
/// get-start check FUN_71004dae8c masks this word with 0x1070040). Bit meaning
/// is unverified.
const ROLL_SPIN_PICKUP_BIT: u32 = 0x40;
/// Pickup-hold radii (world units, squared below). Rolls and spin attacks use
/// separate radii. Tunable; estimates, not measured.
const ROLL_HOLD_RADIUS_SQ: f32 = 150.0 * 150.0;
const SPIN_HOLD_RADIUS_SQ: f32 = 350.0 * 350.0;

/// True if any live AP placeholder (itemid 216) is within radius_sq of the
/// player.
unsafe fn ap_placeholder_near_player(radius_sq: f32) -> bool {
    let p = (*PLAYER_PTR).obj_base_members.base.pos;
    let mut near = false;
    actor::for_each_actor_by_type(actor::ACTORID::ITEM, |a| {
        if near {
            return;
        }
        let it = a as *mut dAcItem;
        if (*it).itemid != 216 {
            return;
        }
        let ip = (*it).base.members.base.pos;
        let dx = ip.x - p.x;
        let dy = ip.y - p.y;
        let dz = ip.z - p.z;
        if dx * dx + dy * dy + dz * dz <= radius_sq {
            near = true;
        }
    });
    near
}
static mut ROLL_SPIN_BIT_SET_BY_US: bool = false;

// Same as textbox_removed_for_mode, but with the item's class given by the
// caller. Used for outgoing placeholders (item 216), whose class comes from
// the drop table, not the id.
fn textbox_removed_for_class(itemid: u16, class: u8, mode: u8) -> bool {
    // Tears always take the no-textbox path (see check_and_modify_item_actor).
    if (43..=46).contains(&itemid) {
        return true;
    }
    match mode {
        1 => matches!(itemid, 2..=4 | 32..=34),
        2 => class == TEXTBOX_CLASS_FILLER,
        3 => class != TEXTBOX_CLASS_PROGRESSION,
        4 => true,
        _ => false,
    }
}

/// Read-only logger (landingpad #133, fix-start-log.asm) at the entry of the
/// get-start check FUN_71004dae8c. x0 = the item actor, x1 = the player object
/// (DAT_7102bf9940), x2 = DAT_710182ded8, x3 = DAT_710166cc10, x4 =
/// DAT_710192fb58. Changes nothing. Up to 300 lines per stage.
#[no_mangle]
pub extern "C" fn get_start_log(item: usize, player: usize, ded8: usize, m5: usize, fb58: usize) {
    // Crash bisect: no-op. The hook is in place but does nothing.
    let _ = (item, player, ded8, m5, fb58);
    return;
    unsafe {
        static mut GS_LOGS: u32 = 0;
        static mut GS_STAGE: [u8; 8] = [0; 8];
        if GS_STAGE != CURRENT_STAGE_NAME {
            GS_STAGE = CURRENT_STAGE_NAME;
            GS_LOGS = 0;
        }
        if GS_LOGS >= 300 {
            return;
        }
        GS_LOGS += 1;

        let it = item as *const u8;
        let act = core::ptr::read_unaligned(it.add(0x82) as *const u16);
        let cnt = core::ptr::read_unaligned(it.add(0x124C) as *const u32);
        let itemid = core::ptr::read_unaligned(it.add(0x410) as *const u16);

        let pp = core::ptr::read_volatile(core::ptr::addr_of!(PLAYER_PTR));
        let (pact, pflags, pcont) = if pp.is_null() {
            (0xFFFF_FFFFu32, 0u32, 0u32)
        } else {
            (
                core::ptr::read_unaligned(core::ptr::addr_of!((*pp).current_action) as *const u32),
                core::ptr::read_unaligned(core::ptr::addr_of!((*pp).action_flags) as *const u32),
                core::ptr::read_unaligned(
                    core::ptr::addr_of!((*pp).action_flags_cont) as *const u32
                ),
            )
        };

        debug::debug_print_nums(
            b"[GS] it=%x act=%x cnt=%d id=%d\0".as_ptr() as *const c_char,
            (item as usize) & 0xFFFF_FFFF,
            act as usize,
            cnt as usize,
            itemid as usize,
            0,
            0,
        );
        debug::debug_print_nums(
            b"[GS] pact=%x pflags=%x pcont=%x\0".as_ptr() as *const c_char,
            pact as usize,
            pflags as usize,
            pcont as usize,
            0,
            0,
            0,
        );
    }
}

/// Watch for the most recently spawned Archipelago item (id 216). The main
/// loop logs its plain fields (no pointers followed) for a short time, to see
/// what the item is waiting on during a softlock.
pub static mut WATCH_ITEM: *mut dAcItem = core::ptr::null_mut();
pub static mut WATCH_LEFT: u32 = 0;

pub fn watch_item_tick() {
    unsafe {
        if WATCH_LEFT == 0 {
            return;
        }
        WATCH_LEFT -= 1;
        if WATCH_LEFT == 899 {
            debug::debug_print_nums(
                b"[WI] tick started\0".as_ptr() as *const c_char,
                0,
                0,
                0,
                0,
                0,
                0,
            );
        }
        if WATCH_LEFT % 30 != 0 || WATCH_ITEM.is_null() {
            return;
        }
        let it = WATCH_ITEM;
        let nlw = (*it).no_longer_waiting;
        let pd = (*it).prevent_drop;
        let pt = (*it).prevent_timed_despawn;
        let id = (*it).itemid;
        let pact: u32 = 0xFFFF_FFFF;
        debug::debug_print_nums(
            b"[WI] left=%d id=%d nlw=%d pd=%d\0".as_ptr() as *const c_char,
            WATCH_LEFT as usize,
            id as usize,
            nlw as usize,
            pd as usize,
            0,
            0,
        );
        debug::debug_print_nums(
            b"[WI] pt=%d pact=%x\0".as_ptr() as *const c_char,
            pt as usize,
            pact as usize,
            0,
            0,
            0,
            0,
        );
    }
}

/// Scans every live Archipelago item actor (id 216) and logs its plain fields.
/// Runs every 60 calls. Doesn't depend on a spawn event, so it sees items that
/// were spawned before the watcher armed.
/// Set to false to turn the item scan off (it reads item objects every
/// second).
pub const SCAN_ENABLED: bool = true;
pub static mut SCAN_TICKS: u32 = 0;
// Softlock fallback: the item currently seen reaching GetDemo, and how many
// one-second scans in a row.
pub static mut STUCK_PTR: usize = 0;
pub static mut STUCK_COUNT: u32 = 0;
/// Scan reads of debug-only data. Off by default: these reads faulted on the
/// red rupee / stamina fruit pickup. Set to true only to re-enable the logs.
const SCAN_READ_CONTROLLER: bool = false;
const SCAN_READ_NAMES: bool = false;
/// Print the per-item [SC216] lines from the scan. Off: the scan still runs,
/// but its loop is skipped, so nothing is read or printed.
const SC216_LOG: bool = false;

pub fn scan_216_items_tick() {
    unsafe {
        SCAN_TICKS = SCAN_TICKS.wrapping_add(1);
        // Release any live placed Archipelago item that is still waiting
        // (no_longer_waiting == 0). This runs every frame, so it covers items
        // from every spawn path (stage-placed, grass, pots, ...), not only the
        // ones whose spawn code sets the release.
        if !SCAN_ENABLED || SCAN_TICKS % 60 != 0 || CURRENT_STAGE_NAME[0] == 0 {
            return;
        }
        let pact: u32 = 0xFFFF_FFFF;
        let mut n: u32 = 0;
        if SC216_LOG {
            actor::for_each_actor_by_type(actor::ACTORID::ITEM, |a| {
                let it = a as *mut dAcItem;
                if (*it).itemid != 216 {
                    return;
                }
                n += 1;
                // State number: state_mgr (+0xB50) -> current_state (+0x28) -> ActorState
                // number (+0x10). Read-only, null-checked.
                let cs = core::ptr::read_unaligned(
                    (it as *const u8).add(0xB50 + 0x28) as *const *const u8
                );
                let st: u32 = if cs.is_null() {
                    0xFFFF_FFFF
                } else {
                    core::ptr::read_unaligned(cs.add(0x10) as *const u32)
                };
                let nm_ptr: *const u8 = if cs.is_null() {
                    core::ptr::null()
                } else {
                    core::ptr::read_unaligned(cs.add(0x8) as *const *const u8)
                };
                let (w0, w1, w2, w3): (u32, u32, u32, u32) = if !SCAN_READ_NAMES || nm_ptr.is_null()
                {
                    (0, 0, 0, 0)
                } else {
                    (
                        core::ptr::read_unaligned(nm_ptr as *const u32),
                        core::ptr::read_unaligned(nm_ptr.add(4) as *const u32),
                        core::ptr::read_unaligned(nm_ptr.add(8) as *const u32),
                        core::ptr::read_unaligned(nm_ptr.add(12) as *const u32),
                    )
                };
                debug::debug_print_nums(
                    b"[SC216] nm n=%d %x %x\0".as_ptr() as *const c_char,
                    n as usize,
                    w0 as usize,
                    w1 as usize,
                    0,
                    0,
                    0,
                );
                debug::debug_print_nums(
                    b"[SC216] nm2 n=%d %x %x\0".as_ptr() as *const c_char,
                    n as usize,
                    w2 as usize,
                    w3 as usize,
                    0,
                    0,
                    0,
                );
                let (w4, w5, w6, w7): (u32, u32, u32, u32) = if !SCAN_READ_NAMES || nm_ptr.is_null()
                {
                    (0, 0, 0, 0)
                } else {
                    (
                        core::ptr::read_unaligned(nm_ptr.add(16) as *const u32),
                        core::ptr::read_unaligned(nm_ptr.add(20) as *const u32),
                        core::ptr::read_unaligned(nm_ptr.add(24) as *const u32),
                        core::ptr::read_unaligned(nm_ptr.add(28) as *const u32),
                    )
                };
                debug::debug_print_nums(
                    b"[SC216] nm3 n=%d %x %x\0".as_ptr() as *const c_char,
                    n as usize,
                    w4 as usize,
                    w5 as usize,
                    0,
                    0,
                    0,
                );
                debug::debug_print_nums(
                    b"[SC216] nm4 n=%d %x %x\0".as_ptr() as *const c_char,
                    n as usize,
                    w6 as usize,
                    w7 as usize,
                    0,
                    0,
                    0,
                );
                debug::debug_print_nums(
                    b"[SC216] st n=%d state=%d\0".as_ptr() as *const c_char,
                    n as usize,
                    st as usize,
                    0,
                    0,
                    0,
                    0,
                );
                let nlw = (*it).no_longer_waiting;
                let pd = (*it).prevent_drop;
                let pt = (*it).prevent_timed_despawn;
                // Controller slot names (read-only): the controller's event slots are 0xF8
                // apart from controller+0x288; slots 0, 3 and 4 are read as two
                // words each (8 bytes).
                let ctrl_n = core::ptr::read_unaligned(
                    (it as *const u8).add(0xF18 + 0x10) as *const *const u8
                );
                if SCAN_READ_CONTROLLER && !ctrl_n.is_null() {
                    for &(slot, off) in
                        &[(0u32, 0x288usize), (3u32, 0x570usize), (4u32, 0x668usize)]
                    {
                        let w0 = core::ptr::read_unaligned(ctrl_n.add(off) as *const u32);
                        let w1 = core::ptr::read_unaligned(ctrl_n.add(off + 4) as *const u32);
                        debug::debug_print_nums(
                            b"[NM] n=%d slot=%d %x %x\0".as_ptr() as *const c_char,
                            n as usize,
                            slot as usize,
                            w0 as usize,
                            w1 as usize,
                            0,
                            0,
                        );
                    }
                }
                debug::debug_print_nums(
                    b"[SC216] n=%d nlw=%d pd=%d pt=%d\0".as_ptr() as *const c_char,
                    n as usize,
                    nlw as usize,
                    pd as usize,
                    pt as usize,
                    0,
                    0,
                );
            });
            debug::debug_print_nums(
                b"[SC216] live=%d pact=%x\0".as_ptr() as *const c_char,
                n as usize,
                pact as usize,
                0,
                0,
                0,
                0,
            );
        }
    }
}

#[no_mangle]
pub extern "C" fn check_and_modify_item_actor(item_actor: *mut dAcItem) {
    unsafe {
        // Get necessary params for checking if this item has a custom flag
        let unpacked_params = unpack_custom_item_params(item_actor);
        let flag = unpacked_params.flag;
        let sceneindex = unpacked_params.sceneindex;
        let flag_space_trigger = unpacked_params.flag_space_trigger;
        let original_itemid = unpacked_params.original_itemid;

        // Don't do anything for conveyor spawned stamina fruit in LMF
        let current_item = (*item_actor).base.basebase.members.param1 & 0x1FF;
        if current_item == 42 && &CURRENT_STAGE_NAME[..4] == b"D300" {
            (*item_actor).base.basebase.members.param1 |= 0x200;
            return;
        }

        // Make sure stamina fruits in the Sealed Spiral don't change during boss rush
        // Also make sure that collecting the fruit doesn't set the custom flag either
        if (&CURRENT_STAGE_NAME[..5] == b"F401\0"
            && flag::check_storyflag(530) != 0
            && original_itemid == 42)
        {
            (*item_actor).base.basebase.members.param1 &= !0x1FF;
            (*item_actor).base.basebase.members.param1 |= 0x22A; // 0x200 + 42
            (*item_actor).base.members.base.param2 = 0xFFFFFFFF;
            return;
        }

        // Every item actor keeps its textbox here. Chests, closets and NPC gives all
        // come through this hook, so they must not lose it. The Item Textbox Mode is
        // applied after the spawn by spawn_item_on_destroy_marked (drops). Tears
        // always take the no-textbox path (vessel fill), so they are the only
        // exception.
        let pending_remove = if PENDING_TEXTBOX_ACTOR == item_actor {
            PENDING_TEXTBOX_ACTOR = core::ptr::null_mut();
            PENDING_TEXTBOX_REMOVE
        } else {
            false
        };
        if (43..=46).contains(&(current_item as u16)) || pending_remove {
            (*item_actor).base.basebase.members.param1 |= 0x200;
        } else {
            (*item_actor).base.basebase.members.param1 &= !0x200u32;
        }

        // Freestanding Item shuffle: the stage patcher recorded each patched
        // freestanding item by stage and position. These follow the textbox
        // mode like drops do. Trap items (trap nibble != 0xF) keep the forced
        // textbox.
        let item_pos = (*item_actor).base.members.base.pos;
        if let Some(entry) = find_freestanding_entry(item_pos.x, item_pos.z) {
            let fs_itemid = (entry.item_word & 0x1FF) as u16;
            let fs_trap = (entry.item_word >> 9) & 0xF;
            if fs_trap == 0xF {
                let fs_class = if fs_itemid == 216 {
                    if (entry.item_word >> 13) & 1 == 0 {
                        TEXTBOX_CLASS_FILLER
                    } else {
                        TEXTBOX_CLASS_PROGRESSION
                    }
                } else {
                    textbox_item_class(fs_itemid)
                };
                if textbox_removed_for_class(
                    fs_itemid,
                    fs_class,
                    RANDOMIZER_SETTINGS.item_textbox_mode,
                ) {
                    (*item_actor).base.basebase.members.param1 |= 0x200;
                }
            }
        }

        // Despawn the item if it's one of the stamina fruit on LMF that
        // shouldn't exist until the dungeon has been raised. Actors are
        // identified by Z position
        let zPos: f32 = (*item_actor).base.members.base.pos.z;
        if (&CURRENT_STAGE_NAME[..5] == b"F300\0"
            && flag::check_storyflag(8) == 0 // LMF is not raised
            && (zPos == 46.531517028808594 || zPos == 105.0 || zPos == 3495.85009765625))
        {
            // Set itemid to 0 which despawns it later in the init function
            (*item_actor).base.basebase.members.param1 &= !0x1FF;
        }

        // Don't spawn randomized items in silent realms while also in boss rush
        // Items 42 -> 47 are the 4 tears, stamina fruits, and light fruits
        if &CURRENT_STAGE_NAME[..1] == b"S"
            && flag::check_storyflag(531) != 0
            && !(42..=47).contains(&current_item)
        {
            // Set itemid to 0 which despawns it later in the init function
            (*item_actor).base.basebase.members.param1 &= !0x1FF;
        }

        let is_trial_tear = is_trial_tear_actor(item_actor);

        // Check if the flag is on
        let mut flag_is_on = 0;
        if !is_trial_tear {
            match flag_space_trigger {
                0 => flag_is_on = flag::check_global_sceneflag(sceneindex as u16, flag as u16),
                1 => flag_is_on = flag::check_global_dungeonflag(sceneindex as u16, flag as u16),
                _ => {},
            }
        }

        // If we have a custom flag and it's been set, revert this item back to what
        // it originally was
        if !is_trial_tear && flag != 0x7F && flag_is_on != 0 {
            (*item_actor).base.basebase.members.param1 &= !0x1FF;
            (*item_actor).base.basebase.members.param1 |= original_itemid;
            // Set bit 9 for no textbox
            (*item_actor).base.basebase.members.param1 |= 0x200;
        // Otherwise, if we have a custom flag, potentially fix
        // the horizontal offset if necessary
        } else if !is_trial_tear && (flag != 0x7F) {
            fix_freestanding_item_horizontal_offset(item_actor);
        }

        // Fix the y offset if necessary
        fix_freestanding_item_y_offset(item_actor);

        // Replaced Code
        if (((*item_actor).base.basebase.members.param1 >> 10) & 0xFF) == 0xFF {
            asm!("mov x19, #1");
            asm!("cmp x19, #1");
        }
        asm!("mov x19, {0}", in(reg) item_actor);
    }
}

#[no_mangle]
pub extern "C" fn activation_checks_for_goddess_walls() -> bool {
    unsafe {
        // Replaced code
        if (*HARP_RELATED).some_check_for_continuous_strumming == 0
            || (*HARP_RELATED).some_other_harp_thing != 0
        {
            // Additional check for BotG
            if flag::check_itemflag(flag::ITEMFLAGS::BALLAD_OF_THE_GODDESS) == 1 {
                return true;
            }
        }

        return false;
    }
}

#[no_mangle]
pub extern "C" fn give_squirrel_item(musasabi_tag: *mut actor::dTgMusasabi) {
    unsafe {
        if SQUIRRELS_CAUGHT_THIS_PLAY_SESSION && (*musasabi_tag).unused == 0 {
            // Item id: params2 bits 0-7 + bit 18 (9th bit).
            let squirrel_param2 = (*musasabi_tag).base.members.param2;
            let itemid: u16 = item_id_9bit(squirrel_param2 & 0xFF, squirrel_param2 >> 18);
            // Bits 8-17 hold either a 10-bit AP custom flag (3-part tgreact
            // encoding: flag[0-6] | scene_sel[7-8] | flag_space[9]) or the
            // sentinel 0x3FF meaning no flag.
            let raw_flag: u32 = ((*musasabi_tag).base.members.param2 >> 8) & 0x3FF;

            if raw_flag != 0x3FF {
                // AP mode: decode and check the global custom flag before giving.
                let flag_num = (raw_flag & 0x7F) as u16;
                let scene_idx_raw = (raw_flag >> 7) & 0x3;
                let flag_space = (raw_flag >> 9) & 0x1;
                let sceneindex: u16 = match scene_idx_raw {
                    0 => 6,
                    1 => 13,
                    2 => 16,
                    _ => 19,
                };
                let already_given = match flag_space {
                    0 => flag::check_global_sceneflag(sceneindex, flag_num) != 0,
                    _ => flag::check_global_dungeonflag(sceneindex, flag_num) != 0,
                };
                if !already_given {
                    give_item_with_archipelago_flag(itemid as u16, raw_flag as u16);
                }
            } else {
                give_item(flag::ITEMFLAGS::RED_RUPEE as u16);
            }

            // Keep track of if the item has already been given this session
            (*musasabi_tag).unused = 1;
        }

        SQUIRRELS_CAUGHT_THIS_PLAY_SESSION = false;

        // Replaced instructions
        let current_action: player::PLAYER_ACTIONS = (*PLAYER_PTR).current_action;

        if current_action != player::PLAYER_ACTIONS::FREE_FALL
            && current_action != player::PLAYER_ACTIONS::USING_SAILCLOTH
        {
            (*musasabi_tag).has_spawned_squirrels = false;
        }
    }
}

/// Shared "drop a randomized item where an actor was destroyed" helper, used
/// by TgReacts and pots.
///
/// `param2` is the destroyed actor's param2 in the TgReact layout:
///   bits 8-17  : AP custom flag (copied into the item so collecting it sets
/// it)   bit 18     : velocity flag (item pops out instead of just appearing)
///   bits 19-22 : trap id (0xF = not a trap)
///   bits 24-31 : vanilla drop id (only used to give seeds a bit more push)
/// `itemid` must already be resolved with `dAcItem__determineFinalItemid`.
/// Returns null if the item actor could not be spawned.
/// Set by a table drop (pumpkin, big pot, barrel, tree, sign) right before it
/// spawns, from item_word bit 13 of its entry: true = the outgoing placeholder
/// (item 216) is filler class, so the textbox mode may remove its textbox.
/// spawn_item_on_destroy_marked reads and clears it. Pots and freestanding
/// items never set it, so their placeholders keep the textbox.
/// Pending textbox decision for the next item spawn (0 = none, 1 = no
/// textbox). Set just before spawn_actor by the drop and incoming-item paths
/// and read by check_and_modify during init. Writing bit 9 after the spawn is
/// too late: the textbox is fixed at init.
static mut SPAWN_TEXTBOX_OVERRIDE: u8 = 0;

/// The spawned item actor whose textbox decision is still pending, and that
/// decision (true = no textbox). dAcItem::init runs
/// check_and_modify_item_actor after spawn_actor has returned
/// (freestanding-items.asm hooks it into init), so the decision has to be kept
/// until then.
static mut PENDING_TEXTBOX_ACTOR: *mut dAcItem = core::ptr::null_mut();
static mut PENDING_TEXTBOX_REMOVE: bool = false;

/// Moves SPAWN_TEXTBOX_OVERRIDE onto the actor that was just spawned.
unsafe fn arm_pending_textbox(item_actor: *mut dAcItem) {
    if !item_actor.is_null() {
        PENDING_TEXTBOX_ACTOR = item_actor;
        PENDING_TEXTBOX_REMOVE = SPAWN_TEXTBOX_OVERRIDE == 1;
    }
    SPAWN_TEXTBOX_OVERRIDE = 0;
}
static mut DROP_PLACEHOLDER_FILLER: bool = false;

/// Returns null if the item actor could not be spawned.
unsafe fn spawn_item_on_destroy(
    roomid: u32,
    pos: math::Vec3f,
    rot_y: u16,
    itemid: u16,
    param2: u32,
    group1: bool,
) -> *mut dAcItem {
    spawn_item_on_destroy_marked(
        roomid,
        pos,
        rot_y,
        itemid,
        param2,
        if group1 { GROUP1_PARAM2_MARK } else { 0 },
    )
}

/// Same as `spawn_item_on_destroy`, but `mark` is the param2 marker (group 1,
/// group 2 or 0) instead of a bool.
unsafe fn spawn_item_on_destroy_marked(
    roomid: u32,
    pos: math::Vec3f,
    rot_y: u16,
    itemid: u16,
    param2: u32,
    mark: u32,
) -> *mut dAcItem {
    let item_actor_param1: u32 = (itemid as u32) | 0xFF1FFE00;

    let mut actor_pos = pos;
    let actor_pos_ptr: *mut math::Vec3f = &mut actor_pos as *mut math::Vec3f;

    let mut facing_angle = rot_y;
    if facing_angle == 0 {
        facing_angle = (*PLAYER_PTR)
            .obj_base_members
            .base
            .rot
            .y
            .wrapping_sub(0x8000);
    }

    let mut item_rot = math::Vec3s {
        x: 0,
        y: facing_angle,
        z: 0,
    };
    let item_rot_ptr: *mut math::Vec3s = &mut item_rot as *mut math::Vec3s;

    let trapid = (param2 >> 19) & 0xF;

    // Decide the textbox before the actor is initialised
    // (check_and_modify_item_actor reads SPAWN_TEXTBOX_OVERRIDE). Trap drops
    // always keep their textbox.
    let placeholder_filler = DROP_PLACEHOLDER_FILLER;
    DROP_PLACEHOLDER_FILLER = false;
    let drop_class = if itemid == 216 && placeholder_filler {
        TEXTBOX_CLASS_FILLER
    } else {
        textbox_item_class(itemid)
    };
    SPAWN_TEXTBOX_OVERRIDE = if trapid == 0xF
        && !matches!(itemid, 32 | 33 | 216)
        && textbox_removed_for_class(itemid, drop_class, RANDOMIZER_SETTINGS.item_textbox_mode)
    {
        1
    } else {
        0
    };
    let item_actor: *mut dAcItem = actor::spawn_actor(
        actor::ACTORID::ITEM,
        roomid,
        item_actor_param1,
        actor_pos_ptr,
        item_rot_ptr,
        core::ptr::null_mut(),
        0xFF00000F | (param2 & 0x3FF00) | (trapid << 4) | mark,
    ) as *mut dAcItem;
    arm_pending_textbox(item_actor);

    if item_actor.is_null() {
        return item_actor;
    }
    // Release the wait for placed Archipelago drops (grass, pots, pumpkins,
    // barrels, ...), the same way the buffer delivery path does. Without it
    // the get-start check holds the item during a sword swing, spin attack, or
    // fall, and it never resumes.

    // Item Textbox Mode for drops (pots, pumpkins, barrels, small trees, signs,
    // grass blades). check_and_modify_item_actor forces a textbox on every
    // item actor, so the mode is applied here, after the actor is initialised.
    // Trap drops (a trap nibble other than 0xF) always keep their textbox,
    // because the trap fires from that path.
    let class = if itemid == 216 && placeholder_filler {
        TEXTBOX_CLASS_FILLER
    } else {
        textbox_item_class(itemid)
    };
    if trapid == 0xF
        && textbox_removed_for_class(itemid, class, RANDOMIZER_SETTINGS.item_textbox_mode)
    {
        (*item_actor).base.basebase.members.param1 |= 0x200;
    } else {
        (*item_actor).base.basebase.members.param1 &= !0x200u32;
    }

    // Release the get-start wait for this placed drop (see the comment above).
    // Without this, no_longer_waiting stays 0 and the item is held during a sword
    // swing, spin attack, or roll, which froze Link when an AP grass item was spin
    // attacked.
    (*item_actor).no_longer_waiting = 1;

    let mut forward_speed = 0.0;
    let mut velocity_y = 0.0;

    if (param2 >> 18) & 1 == 1 {
        forward_speed = 12.0;
        velocity_y = 19.5;
    }

    // Give items that are normally Deku Seeds a bit of an extra push xD
    if ((param2 >> 24) & 0xFF) == 0x0D {
        forward_speed += 2.0;
        velocity_y += 3.0;
    }

    (*item_actor).base.members.forward_speed = forward_speed;
    (*item_actor).base.members.velocity.x = 0.0;
    (*item_actor).base.members.velocity.y = velocity_y;
    (*item_actor).base.members.velocity.z = 0.0;
    (*item_actor).prevent_timed_despawn = 1;

    item_actor
}

#[no_mangle]
pub extern "C" fn tgreact_spawn_custom_item(
    mut param2_s0x18: u8,
    roomid: u32,
    pos: *mut math::Vec3f,
    param_4: u32,
    param_5: *mut c_void,
) -> u32 {
    unsafe {
        let tgreact: *mut actor::dAcOBase;
        asm!("mov {0:x}, x19", out(reg) tgreact);

        let tgreact_param1: u32 = (*tgreact).basebase.members.param1;
        let param2 = (*tgreact).members.base.param2;

        if (param2 >> 8) & 0x3FF != 0x3FF {
            let flag: u32 = (param2 & (0x00007F00)) >> 8;

            let mut sceneindex: u32 = (param2 & (0x00018000)) >> 15;
            match sceneindex {
                0 => sceneindex = 6,
                1 => sceneindex = 13,
                2 => sceneindex = 16,
                3 => sceneindex = 19,
                _ => {},
            }

            let flag_space_trigger: u32 = (param2 & (0x00020000)) >> 17;

            // Check if the flag is on
            let mut flag_is_on = 0;
            match flag_space_trigger {
                0 => flag_is_on = flag::check_global_sceneflag(sceneindex as u16, flag as u16),
                1 => flag_is_on = flag::check_global_dungeonflag(sceneindex as u16, flag as u16),
                _ => {},
            }

            // Item id: params1 bits 8-15 + params2 bit 23 (9th bit).
            let new_itemid = dAcItem__determineFinalItemid(item_id_9bit(
                (tgreact_param1 >> 8) & 0xFF,
                param2 >> 23,
            ) as u64);

            // If the tgreact would give hearts in vanilla and the randomized item is a
            // heart, behave like the flag has already been set. This allows 3
            // hearts to spawn instead
            if flag_is_on == 0 && (((param2 >> 24) & 0xFF) != 6 || new_itemid != 6) {
                let item_actor = spawn_item_on_destroy(
                    roomid,
                    (*tgreact).members.base.pos,
                    (*tgreact).members.base.rot.y,
                    new_itemid as u16,
                    param2,
                    false,
                );

                if item_actor.is_null() {
                    return param2_s0x18.into();
                }
                param2_s0x18 = 0xFF;
                (*tgreact).members.base.param2 |= 0x3FF00;
            }
        }

        if param2_s0x18 == 0xFF {
            return 1; // force hidden item jingle to play
        }

        if flag::check_local_sceneflag(tgreact_param1 & 0xFF) == 0 {
            flag::set_local_sceneflag(tgreact_param1 & 0xFF);

            return checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5);
        }

        return 0;
    }
}

/// Actor id of `PUMPKIN` (dAcPumpkin_c), the Skyloft / Lumpy Pumpkin pumpkin
/// patches. Pumpkin shuffle shares the pot drop hook below, but a pumpkin's
/// params are wiped after the actor is created (params1 and the low 16 bits of
/// params2), so its item can't be read from the actor like a pot's. It is
/// looked up by position in a patcher-written table instead.
const PUMPKIN_ACTORID: u16 = 0x1B5;

/// Capacity of the pumpkin table (PUMPKIN_TABLE_* in symbols.yaml).
const PUMPKIN_TABLE_MAX: usize = 96;

/// "PUMP" as a little-endian u32; the patcher writes it in front of the table
/// only when at least one pumpkin has an item.
const PUMPKIN_TABLE_MAGIC_VALUE: u32 = 0x504D_5550;

/// One patched pumpkin. Keep in sync with patch_pumpkin /
/// init_global_variables in the patcher.
///   px_bits / pz_bits: the pumpkin's X / Z position as raw f32 bits
///   item_word:         bits 0-8 item id, bits 9-12 trap nibble (0xF = no
/// trap)   flag:              low 10 bits of the group 1 custom flag (0x3FF =
/// none)
#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct PumpkinEntry {
    pub px_bits:   u32,
    pub pz_bits:   u32,
    pub item_word: u16,
    pub flag:      u16,
}
assert_eq_size!([u8; 12], PumpkinEntry);

/// Marker written into a breaking pumpkin actor's own params2 (low 16 bits)
/// once its item has dropped, so repeated calls for the same break can't drop
/// a second item. It lives on the actor instance, not in global state, so a
/// freshly created pumpkin (after a reload, or after losing the item) always
/// drops again until its check is actually collected.
const PUMPKIN_DROPPED_MARK: u32 = 0xA55A;

/// `param_4` value the delete-branch hook passes (pumpkin.asm). The drop
/// branch passes 1, so this value is only seen for pumpkins broken without
/// Link's attack flags set.
const PUMPKIN_NO_VANILLA_DROP: u32 = 2;

/// Finds a pumpkin's table index from its X/Z position bits.
fn find_pumpkin_entry(px_bits: u32, pz_bits: u32) -> Option<usize> {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(PUMPKIN_TABLE_MAGIC))
            != PUMPKIN_TABLE_MAGIC_VALUE
        {
            return None;
        }

        let count = core::ptr::read_volatile(core::ptr::addr_of!(PUMPKIN_TABLE_COUNT)) as usize;
        let count = if count < PUMPKIN_TABLE_MAX {
            count
        } else {
            PUMPKIN_TABLE_MAX
        };

        for index in 0..count {
            let entry =
                core::ptr::read_unaligned(core::ptr::addr_of!(PUMPKIN_TABLE_ENTRIES[index]));
            if entry.px_bits == px_bits && entry.pz_bits == pz_bits {
                return Some(index);
            }
        }
        None
    }
}

/// Pumpkin shuffle: drops the randomized item for a breaking pumpkin.
///
/// Returns true if an item was dropped (or already dropped for this break),
/// false if the pumpkin should keep its vanilla drop (not in the table, no
/// custom flag, or its check was already collected).
fn pumpkin_drop_custom_item(
    pumpkin: *mut actor::dAcOBase,
    vanilla_drop: u8,
    roomid: u32,
    pos: *mut math::Vec3f,
) -> bool {
    unsafe {
        let px_bits = (*pumpkin).members.base.pos.x.to_bits();
        let pz_bits = (*pumpkin).members.base.pos.z.to_bits();
        let start_px_bits = (*pumpkin).members.starting_pos.x.to_bits();
        let start_pz_bits = (*pumpkin).members.starting_pos.z.to_bits();

        // Pumpkins can be picked up and thrown, so the starting position (where the
        // table entry was placed) is tried first, then the current position.
        let index = match find_pumpkin_entry(start_px_bits, start_pz_bits)
            .or_else(|| find_pumpkin_entry(px_bits, pz_bits))
        {
            Some(index) => index,
            None => {
                return false;
            },
        };

        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(PUMPKIN_TABLE_ENTRIES[index]));
        let local_flag = entry.flag & 0x3FF;
        if local_flag == CUSTOM_FLAG_NONE {
            return false;
        }

        // Pumpkins use custom flag group 1 (extended pages), like pots.
        if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
            return false;
        }

        // Already dropped for this very break (repeated per-frame call)
        if (*pumpkin).members.base.param2 & 0xFFFF == PUMPKIN_DROPPED_MARK {
            return true;
        }

        let item_id = entry.item_word & 0x1FF;
        let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;

        // Loftwing and the Bird Statue unlock items must keep their own item id:
        // determineFinalItemid can remap them to rupee logic (same rule as
        // give_item_with_archipelago_flag_and_trap).
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };

        // Same param2 layout spawn_item_on_destroy expects from a patched pot:
        // bits 8-17 flag, bit 18 velocity (item pops out), bits 19-22 trap id,
        // bits 24-31 vanilla drop id.
        let synthetic_param2: u32 = ((vanilla_drop as u32) << 24)
            | (1 << 18)
            | (trap_nibble << 19)
            | ((local_flag as u32) << 8);

        let drop_pos = if pos.is_null() {
            (*pumpkin).members.base.pos
        } else {
            *pos
        };

        DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;
        let item_actor = spawn_item_on_destroy(
            roomid,
            drop_pos,
            (*pumpkin).members.base.rot.y,
            new_itemid,
            synthetic_param2,
            true,
        );

        if item_actor.is_null() {
            return false;
        }

        (*pumpkin).members.base.param2 =
            ((*pumpkin).members.base.param2 & 0xFFFF0000) | PUMPKIN_DROPPED_MARK;
        true
    }
}

/// Capacity of the big pot table (BIG_POT_TABLE_* in symbols.yaml). The game
/// has 15 big pots (F001r 5, F020 3, F023 7).
const BIG_POT_TABLE_MAX: usize = 16;

/// "BGPT" as a little-endian u32; the patcher writes it in front of the table
/// only when at least one big pot has an item.
const BIG_POT_TABLE_MAGIC_VALUE: u32 = 0x5450_4742;

/// Marker written into a breaking big pot actor's own params2 (low 16 bits)
/// once its item has dropped. Vanilla big pot params2 is 0xFFFFFFFF, so the
/// low 16 bits are free. Lives on the actor instance, so a freshly created big
/// pot drops again until its check is actually collected.
const BIG_POT_DROPPED_MARK: u32 = 0xB16B;

/// One pot shuffle entry (24 bytes, written by stagepatchhandler.py as struct
/// "<8sBBHIIHH"): the stage name, room and layer (two pots can share a
/// position in one stage on different layers), padding, the X/Z position as
/// raw f32 bits, the item word, and the custom flag.
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
struct PotEntry {
    stage:     [u8; 8],
    room:      u8,
    layer:     u8,
    _pad:      u16,
    px_bits:   u32,
    pz_bits:   u32,
    item_word: u16,
    flag:      u16,
}
assert_eq_size!(PotEntry, [u8; 24]);

/// Capacity of the pot table (POT_TABLE_* in symbols.yaml).
const POT_TABLE_MAX: usize = 512;

/// "POTS" little endian. Written by init_global_variables when any pot has an
/// AP check.
const POT_TABLE_MAGIC_VALUE: u32 = 0x5354_4F50;

/// Set in a pot's params2 low 16 bits once its table item has dropped, so a
/// repeated per-frame call doesn't drop it again.
const POT_DROPPED_MARK: u32 = 0xB07E;

/// "BLDI" little endian. Written by init_global_variables when any blade
/// placeholder is important. Without it every blade keeps its textbox except
/// in All mode.
const BLADE_IMPORTANT_MAGIC_VALUE: u32 = 0x4944_4C42;

/// True if the blade with this global number has an important outgoing
/// placeholder (bit set in the BLADE_IMPORTANT_BITS bitmap by the patcher).
unsafe fn blade_is_important(n: u32) -> bool {
    if core::ptr::read_volatile(core::ptr::addr_of!(BLADE_IMPORTANT_MAGIC))
        != BLADE_IMPORTANT_MAGIC_VALUE
    {
        return false;
    }
    let n = n as usize;
    // The bitmap is 2048 bytes (16384 blade numbers). Past that, not important.
    if n / 8 >= 2048 {
        return false;
    }
    let byte = core::ptr::read_volatile(core::ptr::addr_of!(BLADE_IMPORTANT_BITS[n / 8]));
    (byte >> (n % 8)) & 1 != 0
}

/// Finds a pot's table index from its X/Z position bits. Entries use the same
/// layout as PumpkinEntry.
fn find_pot_entry(room: u8, px_bits: u32, pz_bits: u32) -> Option<usize> {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(POT_TABLE_MAGIC)) != POT_TABLE_MAGIC_VALUE {
            return None;
        }
        let count = (core::ptr::read_volatile(core::ptr::addr_of!(POT_TABLE_COUNT)) as usize)
            .min(POT_TABLE_MAX);
        let stage = core::ptr::read_unaligned(core::ptr::addr_of!(CURRENT_STAGE_NAME));
        let layer = core::ptr::read_volatile(core::ptr::addr_of!(CURRENT_LAYER));
        let mut loose: Option<usize> = None;
        for index in 0..count {
            let entry = core::ptr::read_unaligned(core::ptr::addr_of!(POT_TABLE_ENTRIES[index]));
            if entry.stage == stage
                && entry.room == room
                && entry.px_bits == px_bits
                && entry.pz_bits == pz_bits
            {
                if entry.layer == layer {
                    return Some(index);
                }
                // Same pot position on another layer. Kept as a fallback in case the current
                // layer doesn't match what the patcher recorded.
                loose.get_or_insert(index);
            }
        }
        loose
    }
}

/// Finds a big pot's table index from its X/Z position bits. Entries use the
/// same layout as PumpkinEntry.
fn find_big_pot_entry(px_bits: u32, pz_bits: u32) -> Option<usize> {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(BIG_POT_TABLE_MAGIC))
            != BIG_POT_TABLE_MAGIC_VALUE
        {
            return None;
        }

        let count = core::ptr::read_volatile(core::ptr::addr_of!(BIG_POT_TABLE_COUNT)) as usize;
        let count = if count < BIG_POT_TABLE_MAX {
            count
        } else {
            BIG_POT_TABLE_MAX
        };

        for index in 0..count {
            let entry =
                core::ptr::read_unaligned(core::ptr::addr_of!(BIG_POT_TABLE_ENTRIES[index]));
            if entry.px_bits == px_bits && entry.pz_bits == pz_bits {
                return Some(index);
            }
        }
        None
    }
}

/// Pot shuffle: drops the randomized item for a breaking regular pot (Tubo,
/// dAcOTubo_c).
///
/// Pots no longer store their check in params2 (every bit there is needed by
/// the vanilla drop logic), so the item is looked up by position in the
/// patcher-written POT table, the same way big pots are. The current position
/// is tried first, then the starting position in case the pot was moved before
/// it broke.
///
/// Returns true if an item was dropped (or already dropped for this break),
/// false if the pot should keep its vanilla drop.
fn pot_drop_custom_item(pot: *mut actor::dAcOBase, roomid: u32, pos: *mut math::Vec3f) -> bool {
    unsafe {
        let px_bits = (*pot).members.base.pos.x.to_bits();
        let pz_bits = (*pot).members.base.pos.z.to_bits();
        let start_px_bits = (*pot).members.starting_pos.x.to_bits();
        let start_pz_bits = (*pot).members.starting_pos.z.to_bits();

        let index = match find_pot_entry(roomid as u8, px_bits, pz_bits)
            .or_else(|| find_pot_entry(roomid as u8, start_px_bits, start_pz_bits))
        {
            Some(index) => index,
            None => return false,
        };

        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(POT_TABLE_ENTRIES[index]));
        let local_flag = entry.flag & 0x3FF;
        if local_flag == CUSTOM_FLAG_NONE {
            return false;
        }

        // Pots use custom flag group 1 (extended pages).
        if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
            return false;
        }

        // Already dropped for this very break (repeated per-frame call)
        if (*pot).members.base.param2 & 0xFFFF == POT_DROPPED_MARK {
            return true;
        }

        let item_id = entry.item_word & 0x1FF;
        let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;

        // Loftwing and the Bird Statue unlock items keep their own item id (same rule
        // as the other shuffled drops).
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };

        // Same param2 layout spawn_item_on_destroy expects: bits 8-17 flag, bit 18
        // velocity (item pops out), bits 19-22 trap id, bits 24-31 vanilla
        // drop id (0xFF = none).
        let synthetic_param2: u32 =
            (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | ((local_flag as u32) << 8);

        let drop_pos = if pos.is_null() {
            (*pot).members.base.pos
        } else {
            *pos
        };

        // Outgoing placeholders: importance from the table entry (see big pots).
        DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;
        let item_actor = spawn_item_on_destroy(
            roomid,
            drop_pos,
            (*pot).members.base.rot.y,
            new_itemid,
            synthetic_param2,
            true,
        );

        if item_actor.is_null() {
            return false;
        }

        (*pot).members.base.param2 = ((*pot).members.base.param2 & 0xFFFF0000) | POT_DROPPED_MARK;
        true
    }
}

/// Big pot shuffle: drops the randomized item for a breaking big pot
/// (TuboBig, dAcOTuboBig_c).
///
/// Big pots have no per-pot params (params2 is 0xFFFFFFFF in all 15), so the
/// item is looked up by position in a patcher-written table. The current
/// position is tried first, then the actor's starting position in case the pot
/// was moved before it broke.
///
/// Returns true if an item was dropped (or already dropped for this break),
/// false if the pot should keep its vanilla behavior (nothing).
fn big_pot_drop_custom_item(pot: *mut actor::dAcOBase, roomid: u32, pos: *mut math::Vec3f) -> bool {
    unsafe {
        let px_bits = (*pot).members.base.pos.x.to_bits();
        let pz_bits = (*pot).members.base.pos.z.to_bits();
        let start_px_bits = (*pot).members.starting_pos.x.to_bits();
        let start_pz_bits = (*pot).members.starting_pos.z.to_bits();

        let index = match find_big_pot_entry(px_bits, pz_bits)
            .or_else(|| find_big_pot_entry(start_px_bits, start_pz_bits))
        {
            Some(index) => index,
            None => {
                return false;
            },
        };

        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(BIG_POT_TABLE_ENTRIES[index]));
        let local_flag = entry.flag & 0x3FF;
        if local_flag == CUSTOM_FLAG_NONE {
            return false;
        }

        // Big pots use custom flag group 1 (extended pages), like pots.
        if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
            return false;
        }

        // Already dropped for this very break (repeated per-frame call)
        if (*pot).members.base.param2 & 0xFFFF == BIG_POT_DROPPED_MARK {
            return true;
        }

        let item_id = entry.item_word & 0x1FF;
        let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;

        // Loftwing and the Bird Statue unlock items must keep their own item id
        // (same rule as pumpkins / give_item_with_archipelago_flag_and_trap).
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };

        // Same param2 layout spawn_item_on_destroy expects from a patched pot:
        // bits 8-17 flag, bit 18 velocity (item pops out), bits 19-22 trap id,
        // bits 24-31 vanilla drop id (0xFF = none).
        let synthetic_param2: u32 =
            (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | ((local_flag as u32) << 8);

        let drop_pos = if pos.is_null() {
            (*pot).members.base.pos
        } else {
            *pos
        };

        DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;
        let item_actor = spawn_item_on_destroy(
            roomid,
            drop_pos,
            (*pot).members.base.rot.y,
            new_itemid,
            synthetic_param2,
            true,
        );

        if item_actor.is_null() {
            return false;
        }

        (*pot).members.base.param2 =
            ((*pot).members.base.param2 & 0xFFFF0000) | BIG_POT_DROPPED_MARK;
        true
    }
}

/// Actor id of `OBJ_BARREL` (dAcOBarrel_c, profile 0x209).
const BARREL_ACTORID: u16 = 0x209;

/// Capacity of the barrel table (BARREL_TABLE_* in symbols.yaml). The game has
/// 170 non-bomb barrels in the BZS files (165 distinct positions).
const BARREL_TABLE_MAX: usize = 192;

/// "RBRL" as a little-endian u32; the patcher writes it in front of the table
/// only when at least one barrel has an item.
const BARREL_TABLE_MAGIC_VALUE: u32 = 0x4C52_4252;

/// Marker written into a breaking barrel actor's own params2 (low 16 bits)
/// once its item has dropped. Vanilla barrel params2 low 24 bits are 0xFFFFFF,
/// so the low 16 bits are free (the top byte is overwritten with 0xFF by the
/// game itself after the first drop call). Lives on the actor instance.
const BARREL_DROPPED_MARK: u32 = 0xBA77;

/// Offsets into dAcOBarrel_c (see barrel.asm): byte that is non-zero when the
/// barrel has a vanilla drop, and the byte that selects the rebirth path.
const BARREL_HAS_DROP_OFFSET: usize = 0x135F;
const BARREL_REBIRTH_OFFSET: usize = 0x1363;

/// Finds a barrel's table index from its X/Z position bits. Entries use the
/// same layout as PumpkinEntry.
fn find_barrel_entry(px_bits: u32, pz_bits: u32) -> Option<usize> {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(BARREL_TABLE_MAGIC))
            != BARREL_TABLE_MAGIC_VALUE
        {
            return None;
        }

        let count = core::ptr::read_volatile(core::ptr::addr_of!(BARREL_TABLE_COUNT)) as usize;
        let count = if count < BARREL_TABLE_MAX {
            count
        } else {
            BARREL_TABLE_MAX
        };

        for index in 0..count {
            let entry = core::ptr::read_unaligned(core::ptr::addr_of!(BARREL_TABLE_ENTRIES[index]));
            if entry.px_bits == px_bits && entry.pz_bits == pz_bits {
                return Some(index);
            }
        }
        None
    }
}

/// Barrel shuffle: drops the randomized item for a breaking barrel.
///
/// Barrels have no usable per-barrel params (params2 low 24 bits are 0xFFFFFF
/// everywhere), so the item is looked up by position in a patcher-written
/// table. Barrels can be picked up and thrown, so the actor's starting
/// position is tried first, then the current position.
///
/// Returns true if an item was dropped (or already dropped for this break),
/// false if the barrel should keep its vanilla behavior.
fn barrel_drop_custom_item(
    barrel: *mut actor::dAcOBase,
    roomid: u32,
    pos: *mut math::Vec3f,
) -> bool {
    unsafe {
        let px_bits = (*barrel).members.base.pos.x.to_bits();
        let pz_bits = (*barrel).members.base.pos.z.to_bits();
        let start_px_bits = (*barrel).members.starting_pos.x.to_bits();
        let start_pz_bits = (*barrel).members.starting_pos.z.to_bits();

        let index = match find_barrel_entry(start_px_bits, start_pz_bits)
            .or_else(|| find_barrel_entry(px_bits, pz_bits))
        {
            Some(index) => index,
            None => {
                return false;
            },
        };

        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(BARREL_TABLE_ENTRIES[index]));
        let local_flag = entry.flag & 0x3FF;
        if local_flag == CUSTOM_FLAG_NONE {
            return false;
        }

        // Barrels use custom flag group 1 (extended pages), like pots.
        if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
            return false;
        }

        // Already dropped for this very break (repeated per-frame call)
        if (*barrel).members.base.param2 & 0xFFFF == BARREL_DROPPED_MARK {
            return true;
        }

        let item_id = entry.item_word & 0x1FF;
        let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;

        // Loftwing and the Bird Statue unlock items must keep their own item id
        // (same rule as pumpkins / big pots).
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };

        // Same param2 layout spawn_item_on_destroy expects from a patched pot.
        let synthetic_param2: u32 =
            (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | ((local_flag as u32) << 8);

        let drop_pos = if pos.is_null() {
            (*barrel).members.base.pos
        } else {
            *pos
        };

        DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;
        let item_actor = spawn_item_on_destroy(
            roomid,
            drop_pos,
            (*barrel).members.base.rot.y,
            new_itemid,
            synthetic_param2,
            true,
        );

        if item_actor.is_null() {
            return false;
        }

        (*barrel).members.base.param2 =
            ((*barrel).members.base.param2 & 0xFFFF0000) | BARREL_DROPPED_MARK;
        true
    }
}

// ---------------------------------------------------------------------------
// Grass shuffle (dTgMassObj_c "grass patches"). Four hooks, called from
// grass.asm through landingpads #115-#118:
//   115 grass_cut_drop_hook    replaces the checkParam2OnDestroy call in
//                              checkForHit's cut branch (x5 = blade base)
//   116 grass_blade_init_hook  runs after each blade is created (x0 = blade
// base)   117 grass_patch_begin_hook runs at the start of actorPostCreate (x0
// = patch)   118 grass_spawn_skip_hook  runs at the start of spawnSingleGrass;
// returns 1                              to skip a collected patch, so it
// stays cut
//
// A patch's packed value is copied into each of its blades' field_0x24
// (blade base + 0x38), and uses the same layout as the patch's params2 low
// bits:   bits 0-11   group 2 custom flag (0x800 | 10-bit local ID)
//   bits 12-20  item id (9 bits)
//   bits 21-24  trap nibble
// Vanilla grass has params2 low bits 0xFFF, which fail the group 2 check and
// keep the vanilla drop.
//
// Only one item drops per patch until it is picked up or the stage reloads:
// GRASS_PENDING marks flags whose item is on the ground. patch_begin clears
// the bit when the patch is created, so a reload makes the grass spawn again.
// ---------------------------------------------------------------------------
const GRASS_BLADE_VALUE_OFFSET: usize = 0x38;

/// Grass shuffle on/off (RandomizerSettings.grass_shuffle, byte 51, written by
/// the patcher). When off, every grass hook takes the vanilla path, and
/// grass.asm hooks E and F run their vanilla code.
#[inline]
fn grass_shuffle_on() -> bool {
    unsafe { RANDOMIZER_SETTINGS.grass_shuffle != 0 }
}

/// Item id of the Green Rupee (see the rupee mapping in item.rs). Dropped by
/// the grass fallback when a cut doesn't carry a shuffled grass item.
const GRASS_FALLBACK_RUPEE_ITEMID: u16 = 2;
const GRASS_PATCH_PARAMS2_OFFSET: usize = 0x12C;
static mut GRASS_CURRENT_BLADE_VALUE: u32 = 0;
// Grass blades (blade mode). Each cut blade spawns an AP item (placeholder
// 216) with BLADE_PARAM2_MARK. The item's param2 can't hold a 16-bit flag, so
// the flag is kept in a small side table keyed by the item actor's address,
// and taken on pickup.
const GRASS_BLADE_MODE_BIT: u32 = 0x8000_0000;
const BLADE_PARAM2_MARK: u32 = 0x23 << 18;
const BLADE_ITEM_ID: u16 = 216;
// (1 << 18) matches the group 2 items (forward toss); trap nibble 0xF = not a
// trap; bits 8-17 = 0x3FF = no custom flag, so the normal custom flag path
// does nothing.
const BLADE_SYNTHETIC_PARAM2: u32 = (1 << 18) | (0xF << 19) | (0x3FF << 8);
const BLADE_SCENE_BLOCK_FLAGS: u32 = 222 * 128;
const BLADE_CAPACITY: u32 = (222 + 219) * 128;
const BLADE_SIDE_LEN: usize = 1024;
static mut BLADE_SIDE_PTR: [usize; BLADE_SIDE_LEN] = [0; BLADE_SIDE_LEN];
static mut BLADE_SIDE_FLAG: [u16; BLADE_SIDE_LEN] = [0; BLADE_SIDE_LEN];
static mut BLADE_SIDE_NEXT: usize = 0;
/// Textbox key loaded for each side-table entry; 0 = not loaded yet.
static mut BLADE_SIDE_KEY: [u16; BLADE_SIDE_LEN] = [0; BLADE_SIDE_LEN];

/// ---------- Small tree (Bamboo) shuffle ----------
///
/// Bamboo trees are the small trees (BZS object "Bamboo", actor OBJ_BAMBOO). A
/// tree's params are not usable, so it is looked up by position in
/// BAMBOO_TABLE_* (written by asmpatchhandler). The tree's fall moves X and Z,
/// so the key is the position recorded when the cut starts
/// (bamboo_fall_start_hook), not the position at landing.

/// Actor id of `OBJ_BAMBOO` (dAcObamboo_c, profile 0x1AF).
const BAMBOO_ACTORID: u16 = 0x1AF;

/// Capacity of the tree table (BAMBOO_TABLE_* in symbols.yaml).
const BAMBOO_TABLE_MAX: usize = 96;

/// "BAMB" as a little-endian u32; the patcher writes it in front of the table
/// only when at least one tree has an item.
const BAMBOO_TABLE_MAGIC_VALUE: u32 = 0x424D_4142;

/// dAcObamboo_c position: X at +0x144, Y at +0x148, Z at +0x14C (Ghidra
/// offsets; the same in the runtime object).
const BAMBOO_POS_X_OFFSET: usize = 0x144;
const BAMBOO_POS_Y_OFFSET: usize = 0x148;
const BAMBOO_POS_Z_OFFSET: usize = 0x14C;

/// Vanilla drop pointer (dAcObamboo_c +0x110). The landing code only calls the
/// drop fetch when this is non-null, so clearing it stops the vanilla drop for
/// a tree.
const BAMBOO_DROP_PTR_OFFSET: usize = 0x110;

/// Actor params1 (dAcObamboo_c +0x0C). Bits 9-16 hold the vanilla drop id, and
/// the cut branch of the tree's update calls the drop-by-id functions for any
/// id other than 0xFF, every frame while the tree is falling.
const BAMBOO_PARAM1_OFFSET: usize = 0x0C;

/// Runtime address of the drop request word the vanilla landing code reads
/// (Ghidra 0x7102C23190 + 0x4000). 0xFFFF means "nothing to drop".
const BAMBOO_DROP_REQUEST_ADDR: usize = 0x7102_C27190;

/// Number of cut trees whose start position is remembered at the same time.
const BAMBOO_FALL_SLOTS: usize = 16;

/// One remembered cut: the tree actor and its position when the fall started.
#[derive(Copy, Clone)]
struct BambooFallStart {
    actor:   usize,
    px_bits: u32,
    pz_bits: u32,
}

/// Round-robin ring of cut trees and their start positions.
static mut BAMBOO_FALL_START: [BambooFallStart; BAMBOO_FALL_SLOTS] = [BambooFallStart {
    actor:   0,
    px_bits: 0,
    pz_bits: 0,
}; BAMBOO_FALL_SLOTS];
static mut BAMBOO_FALL_START_NEXT: usize = 0;

/// Trees that have already had their randomized item granted for the current
/// cut. The fall-start hook runs again each time a falling tree is hit, so
/// without this a tree could grant several items before it lands.
const BAMBOO_GRANT_SLOTS: usize = 16;
static mut BAMBOO_GRANTED: [usize; BAMBOO_GRANT_SLOTS] = [0; BAMBOO_GRANT_SLOTS];
static mut BAMBOO_GRANTED_NEXT: usize = 0;
/// One flag per BAMBOO table entry: 1 once that entry's item has been granted
/// for the current cut. Cleared when the cut starts (bamboo_fall_start_hook).
static mut BAMBOO_GRANTED_IDX: [u8; BAMBOO_TABLE_MAX] = [0; BAMBOO_TABLE_MAX];

/// True if this tree's item has already been granted for its current cut.
unsafe fn bamboo_already_granted(tree: *mut u8) -> bool {
    let base = core::ptr::addr_of!(BAMBOO_GRANTED) as *const usize;
    for i in 0..BAMBOO_GRANT_SLOTS {
        if core::ptr::read_volatile(base.add(i)) == tree as usize {
            return true;
        }
    }
    false
}

/// Records that this tree's item has been granted.
unsafe fn bamboo_mark_granted(tree: *mut u8) {
    let slot = core::ptr::read_volatile(core::ptr::addr_of!(BAMBOO_GRANTED_NEXT));
    let base = core::ptr::addr_of_mut!(BAMBOO_GRANTED) as *mut usize;
    base.add(slot).write_volatile(tree as usize);
    core::ptr::write_volatile(
        core::ptr::addr_of_mut!(BAMBOO_GRANTED_NEXT),
        (slot + 1) % BAMBOO_GRANT_SLOTS,
    );
}

/// Fall-state init (Ghidra 0x7100706BE4; landingpad #122). x0 = tree actor.
/// Runs when the cut starts, before any physics moves the tree, so the
/// position it records is the one the table was built from.
#[no_mangle]
pub extern "C" fn bamboo_fall_start_hook(tree: *mut u8) {
    unsafe {
        if tree.is_null() {
            return;
        }
        let px_bits = (tree.add(BAMBOO_POS_X_OFFSET) as *const u32).read_unaligned();
        let pz_bits = (tree.add(BAMBOO_POS_Z_OFFSET) as *const u32).read_unaligned();
        let slot = core::ptr::read_volatile(core::ptr::addr_of!(BAMBOO_FALL_START_NEXT));
        let base = core::ptr::addr_of_mut!(BAMBOO_FALL_START) as *mut BambooFallStart;
        base.add(slot).write_volatile(BambooFallStart {
            actor: tree as usize,
            px_bits,
            pz_bits,
        });
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(BAMBOO_FALL_START_NEXT),
            (slot + 1) % BAMBOO_FALL_SLOTS,
        );
        bamboo_grant_at_cut_start(tree, px_bits, pz_bits);
    }
}

/// Stage the bamboo grant flags belong to. The flags are cleared when the
/// stage changes, so a tree whose item was never collected drops again after a
/// reload.
static mut BAMBOO_GRANT_STAGE: [u8; 8] = [0; 8];

/// Cut start (fall-start hook). Spawns this tree's randomized item once per
/// table entry, and turns off the tree's vanilla drop so the vanilla cut code
/// cannot drop anything else from it.
unsafe fn bamboo_grant_at_cut_start(tree: *mut u8, px_bits: u32, pz_bits: u32) {
    let granted_base = core::ptr::addr_of_mut!(BAMBOO_GRANTED_IDX) as *mut u8;

    // New stage: forget grants made in the previous one.
    let stage = core::ptr::read_unaligned(core::ptr::addr_of!(CURRENT_STAGE_NAME));
    if core::ptr::read_unaligned(core::ptr::addr_of!(BAMBOO_GRANT_STAGE)) != stage {
        core::ptr::write_unaligned(core::ptr::addr_of_mut!(BAMBOO_GRANT_STAGE), stage);
        for i in 0..BAMBOO_TABLE_MAX {
            core::ptr::write_volatile(granted_base.add(i), 0);
        }
    }

    let index = match find_bamboo_entry(px_bits, pz_bits) {
        Some(index) => index,
        None => {
            return;
        },
    };

    let entry = core::ptr::read_unaligned(core::ptr::addr_of!(BAMBOO_TABLE_ENTRIES[index]));
    let local_flag = entry.flag & 0x3FF;
    if local_flag == CUSTOM_FLAG_NONE {
        // No check on this tree: leave its vanilla drop alone.
        return;
    }

    // The randomized item replaces the vanilla drop, so turn the vanilla drop off.
    let param1 = tree.add(BAMBOO_PARAM1_OFFSET) as *mut u32;
    core::ptr::write_volatile(
        param1,
        (core::ptr::read_volatile(param1) & !(0xFFu32 << 9)) | (0xFFu32 << 9),
    );
    core::ptr::write_volatile(tree.add(BAMBOO_DROP_PTR_OFFSET) as *mut usize, 0);

    if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
        return;
    }

    let granted_ptr = granted_base.add(index);
    if core::ptr::read_volatile(granted_ptr) != 0 {
        return;
    }

    let item_id = entry.item_word & 0x1FF;
    let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;
    let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
        item_id
    } else {
        dAcItem__determineFinalItemid(item_id as u64) as u16
    };
    let synthetic_param2: u32 =
        (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | ((local_flag as u32) << 8);

    // The item appears where the tree was cut.
    let drop_pos = math::Vec3f {
        x: f32::from_bits(px_bits),
        y: f32::from_bits((tree.add(BAMBOO_POS_Y_OFFSET) as *const u32).read_unaligned()),
        z: f32::from_bits(pz_bits),
    };
    let roomid: u32 = if ROOM_MGR.is_null() {
        0
    } else {
        (*ROOM_MGR).roomid.into()
    };

    DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;
    let item_actor = spawn_item_on_destroy(roomid, drop_pos, 0, new_itemid, synthetic_param2, true);
    if item_actor.is_null() {
        return;
    }
    core::ptr::write_volatile(granted_ptr, 1);
}

/// Start position recorded for this tree's current cut, if any.
unsafe fn bamboo_start_pos(tree: *mut u8) -> Option<(u32, u32)> {
    let base = core::ptr::addr_of!(BAMBOO_FALL_START) as *const BambooFallStart;
    // Newest first: actor addresses get reused, so an older entry for the same
    // address may describe a different tree.
    let newest = core::ptr::read_volatile(core::ptr::addr_of!(BAMBOO_FALL_START_NEXT));
    for i in 0..BAMBOO_FALL_SLOTS {
        let slot = (newest + BAMBOO_FALL_SLOTS - 1 - i) % BAMBOO_FALL_SLOTS;
        let entry = core::ptr::read_volatile(base.add(slot));
        if entry.actor == tree as usize {
            return Some((entry.px_bits, entry.pz_bits));
        }
    }
    None
}

/// Finds a tree's table index from its start X/Z position bits.
unsafe fn find_bamboo_entry(px_bits: u32, pz_bits: u32) -> Option<usize> {
    if core::ptr::read_volatile(core::ptr::addr_of!(BAMBOO_TABLE_MAGIC)) != BAMBOO_TABLE_MAGIC_VALUE
    {
        return None;
    }

    let count = core::ptr::read_volatile(core::ptr::addr_of!(BAMBOO_TABLE_COUNT)) as usize;
    let count = if count < BAMBOO_TABLE_MAX {
        count
    } else {
        BAMBOO_TABLE_MAX
    };

    for index in 0..count {
        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(BAMBOO_TABLE_ENTRIES[index]));
        if entry.px_bits == px_bits && entry.pz_bits == pz_bits {
            return Some(index);
        }
    }
    None
}

/// Landing drop (landingpad #121). x0 = tree actor. Runs in the vanilla
/// landing block, right before the vanilla drop fetch, so the vanilla fetch
/// sees the drop request set below and finds nothing to drop. For a tree with
/// a table entry whose check is not collected yet, this spawns the randomized
/// item. Every other tree keeps its vanilla drop.
#[no_mangle]
pub extern "C" fn bamboo_cut_drop_hook(tree: *mut u8) {
    unsafe {
        if tree.is_null() {
            return;
        }
        let (px_bits, pz_bits) = match bamboo_start_pos(tree) {
            Some(pos) => pos,
            None => {
                return;
            },
        };
        let index = match find_bamboo_entry(px_bits, pz_bits) {
            Some(index) => index,
            None => {
                return;
            },
        };

        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(BAMBOO_TABLE_ENTRIES[index]));
        // One item per cut, tracked by table entry (not by actor address, which the
        // game reuses): skip if this cut has already granted its item.
        let granted_ptr = (core::ptr::addr_of_mut!(BAMBOO_GRANTED_IDX) as *mut u8).add(index);
        if core::ptr::read_volatile(granted_ptr) != 0 {
            core::ptr::write_volatile(tree.add(BAMBOO_DROP_PTR_OFFSET) as *mut usize, 0);
            return;
        }
        // This tree is shuffled, so its vanilla drop must never spawn: clear the drop
        // id (params1 bits 9-16) to 0xFF, which the cut branch treats as no
        // drop.
        let param1 = tree.add(BAMBOO_PARAM1_OFFSET) as *mut u32;
        core::ptr::write_volatile(
            param1,
            (core::ptr::read_volatile(param1) & !(0xFFu32 << 9)) | (0xFFu32 << 9),
        );
        let local_flag = entry.flag & 0x3FF;
        if local_flag == CUSTOM_FLAG_NONE {
            return;
        }

        // Already collected: the randomized item is gone, so clear the vanilla drop
        // too. Leaving it in place lets the landing code run the vanilla fetch, which
        // is what crashed on an already collected tree.
        if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
            core::ptr::write_volatile(tree.add(BAMBOO_DROP_PTR_OFFSET) as *mut usize, 0);
            return;
        }
        DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;

        let item_id = entry.item_word & 0x1FF;
        let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;

        // Loftwing and the Bird Statue unlock items keep their own item id (same rule
        // as pumpkins, big pots and barrels).
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };

        // Same param2 layout spawn_item_on_destroy expects from a patched pot.
        let synthetic_param2: u32 =
            (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | ((local_flag as u32) << 8);

        // The item appears where the tree landed.
        let drop_pos = math::Vec3f {
            x: f32::from_bits((tree.add(BAMBOO_POS_X_OFFSET) as *const u32).read_unaligned()),
            y: f32::from_bits((tree.add(BAMBOO_POS_Y_OFFSET) as *const u32).read_unaligned()),
            z: f32::from_bits((tree.add(BAMBOO_POS_Z_OFFSET) as *const u32).read_unaligned()),
        };
        let roomid: u32 = if ROOM_MGR.is_null() {
            0
        } else {
            (*ROOM_MGR).roomid.into()
        };

        let item_actor =
            spawn_item_on_destroy(roomid, drop_pos, 0, new_itemid, synthetic_param2, true);
        if item_actor.is_null() {
            return;
        }

        // Clear the vanilla drop pointer so the landing code skips its fetch. This
        // replaces the old drop-request write, which faulted on the request word.
        core::ptr::write_volatile(tree.add(BAMBOO_DROP_PTR_OFFSET) as *mut usize, 0);
        core::ptr::write_volatile(granted_ptr, 1);
    }
}

/// ---------- Sign (KanbanS) shuffle ----------
///
/// Signs are the BZS object "KanbanS" (actor dAcKanban_c). Cutting a sign
/// enters its PullOut state, and that state's init (landingpad #123, Ghidra
/// 0x71004EFDA8) runs once at the moment of the cut, before anything moves the
/// sign. The sign is looked up by its BZS X/Z position in SIGN_TABLE_*
/// (written by asmpatchhandler). Signs have no vanilla drop, so a shuffled
/// sign only spawns its randomized item; once that item is collected, the sign
/// spawns nothing.

/// One freestanding Item shuffle entry (24 bytes, written by
/// stagepatchhandler.py as struct "<8sBBHIIHH": stage, room, layer, pad,
/// the item's X/Z position as raw f32 bits, the item word (bits 0-8 item id,
/// bits 9-12 trap nibble, bit 13 = important outgoing placeholder), and the
/// custom flag.
#[repr(C, packed(1))]
#[derive(Clone, Copy)]
struct FreestandingEntry {
    stage:     [u8; 8],
    room:      u8,
    layer:     u8,
    _pad:      u16,
    px_bits:   u32,
    pz_bits:   u32,
    item_word: u16,
    flag:      u16,
}
assert_eq_size!(FreestandingEntry, [u8; 24]);

/// Capacity of the freestanding table (FREESTANDING_TABLE_* in symbols.yaml).
const FREESTANDING_TABLE_MAX: usize = 512;

/// "FSTD" little endian. Written by init_global_variables when any
/// freestanding item has an AP check. Without it the table is ignored.
const FREESTANDING_TABLE_MAGIC_VALUE: u32 = 0x4454_5346;

/// Finds the freestanding table entry for the item actor at this stage and
/// position. The stage must match exactly. The position must be within 0.5
/// units, because the actor's position can be nudged after init, and the
/// nearest entry wins.
unsafe fn find_freestanding_entry(px: f32, pz: f32) -> Option<FreestandingEntry> {
    if core::ptr::read_volatile(core::ptr::addr_of!(FREESTANDING_TABLE_MAGIC))
        != FREESTANDING_TABLE_MAGIC_VALUE
    {
        return None;
    }
    let count = (core::ptr::read_volatile(core::ptr::addr_of!(FREESTANDING_TABLE_COUNT)) as usize)
        .min(FREESTANDING_TABLE_MAX);
    let stage = core::ptr::read_unaligned(core::ptr::addr_of!(CURRENT_STAGE_NAME));
    let room = core::ptr::read_volatile(core::ptr::addr_of!(CURRENT_ROOM));
    let layer = core::ptr::read_volatile(core::ptr::addr_of!(CURRENT_LAYER));

    let mut best: Option<FreestandingEntry> = None;
    let mut best_d2 = 0.25f32;
    for index in 0..count {
        let entry =
            core::ptr::read_unaligned(core::ptr::addr_of!(FREESTANDING_TABLE_ENTRIES[index]));
        if entry.stage != stage || entry.room != room || entry.layer != layer {
            continue;
        }
        let dx = f32::from_bits(entry.px_bits) - px;
        let dz = f32::from_bits(entry.pz_bits) - pz;
        let d2 = dx * dx + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best = Some(entry);
        }
    }
    best
}

/// Capacity of the sign table (SIGN_TABLE_* in symbols.yaml).
const SIGN_TABLE_MAX: usize = 96;

/// "SIGN" as a little-endian u32; the patcher writes it in front of the table
/// only when at least one sign has an item.
const SIGN_TABLE_MAGIC_VALUE: u32 = 0x4E47_4953;

/// Finds a sign's table index from its X/Z position bits.
unsafe fn find_sign_entry(px_bits: u32, pz_bits: u32) -> Option<usize> {
    if core::ptr::read_volatile(core::ptr::addr_of!(SIGN_TABLE_MAGIC)) != SIGN_TABLE_MAGIC_VALUE {
        return None;
    }

    let count = core::ptr::read_volatile(core::ptr::addr_of!(SIGN_TABLE_COUNT)) as usize;
    let count = if count < SIGN_TABLE_MAX {
        count
    } else {
        SIGN_TABLE_MAX
    };

    for index in 0..count {
        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(SIGN_TABLE_ENTRIES[index]));
        if entry.px_bits == px_bits && entry.pz_bits == pz_bits {
            return Some(index);
        }
    }
    None
}

/// Sign cut (PullOut init, landingpad #123). x0 = sign actor. Spawns the
/// randomized item for a shuffled sign whose check has not been collected yet.
#[no_mangle]
pub extern "C" fn sign_cut_hook(sign: *mut u8) {
    unsafe {
        if sign.is_null() {
            return;
        }
        let px_bits = (sign.add(BAMBOO_POS_X_OFFSET) as *const u32).read_unaligned();
        let pz_bits = (sign.add(BAMBOO_POS_Z_OFFSET) as *const u32).read_unaligned();
        let index = match find_sign_entry(px_bits, pz_bits)
            .or_else(|| find_sign_entry_near(f32::from_bits(px_bits), f32::from_bits(pz_bits)))
        {
            Some(index) => index,
            None => return,
        };

        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(SIGN_TABLE_ENTRIES[index]));
        let local_flag = entry.flag & 0x3FF;
        if local_flag == CUSTOM_FLAG_NONE {
            return;
        }

        // Already collected: spawn nothing. Signs have no vanilla drop to clear.
        if check_ap_custom_flag(local_flag | CUSTOM_FLAG_GROUP1) {
            return;
        }
        DROP_PLACEHOLDER_FILLER = (entry.item_word >> 13) & 1 == 0;

        let item_id = entry.item_word & 0x1FF;
        let trap_nibble = ((entry.item_word >> 9) & 0xF) as u32;

        // Loftwing and the Bird Statue unlock items keep their own item id (same rule
        // as trees, pumpkins, big pots and barrels).
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };

        // Same param2 layout spawn_item_on_destroy expects from a patched pot.
        let synthetic_param2: u32 =
            (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | ((local_flag as u32) << 8);

        // The item appears where the sign was.
        let drop_pos = math::Vec3f {
            x: f32::from_bits((sign.add(BAMBOO_POS_X_OFFSET) as *const u32).read_unaligned()),
            y: f32::from_bits((sign.add(BAMBOO_POS_Y_OFFSET) as *const u32).read_unaligned()),
            z: f32::from_bits((sign.add(BAMBOO_POS_Z_OFFSET) as *const u32).read_unaligned()),
        };
        let roomid: u32 = if ROOM_MGR.is_null() {
            0
        } else {
            (*ROOM_MGR).roomid.into()
        };

        if sign_already_granted(sign) {
            return;
        }
        let _ = spawn_item_on_destroy(roomid, drop_pos, 0, new_itemid, synthetic_param2, true);
        sign_mark_granted(sign);
    }
}

/// Nearest sign table entry within 10 units of (px, pz). Used when the exact
/// X/Z bits don't match (the runtime position can differ slightly from the BZS
/// value).
unsafe fn find_sign_entry_near(px: f32, pz: f32) -> Option<usize> {
    if core::ptr::read_volatile(core::ptr::addr_of!(SIGN_TABLE_MAGIC)) != SIGN_TABLE_MAGIC_VALUE {
        return None;
    }
    let count = core::ptr::read_volatile(core::ptr::addr_of!(SIGN_TABLE_COUNT)) as usize;
    let count = if count < SIGN_TABLE_MAX {
        count
    } else {
        SIGN_TABLE_MAX
    };

    let mut best: Option<usize> = None;
    let mut best_d2 = 100.0f32;
    for index in 0..count {
        let entry = core::ptr::read_unaligned(core::ptr::addr_of!(SIGN_TABLE_ENTRIES[index]));
        let dx = f32::from_bits(entry.px_bits) - px;
        let dz = f32::from_bits(entry.pz_bits) - pz;
        let d2 = dx * dx + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best = Some(index);
        }
    }
    best
}

/// Sign granted list: signs whose randomized item has already been spawned for
/// the current hit. Both the Wait-update hit and the PullOut init can run for
/// one cut.
const SIGN_GRANT_SLOTS: usize = 16;
static mut SIGN_GRANTED: [usize; SIGN_GRANT_SLOTS] = [0; SIGN_GRANT_SLOTS];
static mut SIGN_GRANTED_NEXT: usize = 0;

unsafe fn sign_already_granted(sign: *mut u8) -> bool {
    let base = core::ptr::addr_of!(SIGN_GRANTED) as *const usize;
    for i in 0..SIGN_GRANT_SLOTS {
        if core::ptr::read_volatile(base.add(i)) == sign as usize {
            return true;
        }
    }
    false
}

unsafe fn sign_mark_granted(sign: *mut u8) {
    let slot = core::ptr::read_volatile(core::ptr::addr_of!(SIGN_GRANTED_NEXT));
    let base = core::ptr::addr_of_mut!(SIGN_GRANTED) as *mut usize;
    base.add(slot).write_volatile(sign as usize);
    core::ptr::write_volatile(
        core::ptr::addr_of_mut!(SIGN_GRANTED_NEXT),
        (slot + 1) % SIGN_GRANT_SLOTS,
    );
}

/// Per-sign tracking for the Wait-update hook: the sign's actor and its flag
/// word from the previous frame, so the rising edge of bit 0 (the sword hit)
/// is seen once per cut.
const SIGN_WAIT_SLOTS: usize = 16;
static mut SIGN_WAIT_ACTOR: [usize; SIGN_WAIT_SLOTS] = [0; SIGN_WAIT_SLOTS];
static mut SIGN_WAIT_LAST: [u32; SIGN_WAIT_SLOTS] = [0; SIGN_WAIT_SLOTS];
static mut SIGN_WAIT_NEXT: usize = 0;

/// Sign Wait update (Ghidra 0x71004EF804, landingpad #124). x0 = sign actor.
/// Runs every frame; on the rising edge of the hit flag (+0xA00 bit 0) it
/// drops the sign's item.
#[no_mangle]
pub extern "C" fn sign_wait_hook(sign: *mut u8) {
    unsafe {
        if sign.is_null() {
            return;
        }
        let a00 = (sign.add(0xA00) as *const u32).read_unaligned();
        let actors = core::ptr::addr_of_mut!(SIGN_WAIT_ACTOR) as *mut usize;
        let lasts = core::ptr::addr_of_mut!(SIGN_WAIT_LAST) as *mut u32;

        let mut slot = usize::MAX;
        for i in 0..SIGN_WAIT_SLOTS {
            if actors.add(i).read_volatile() == sign as usize {
                slot = i;
                break;
            }
        }
        if slot == usize::MAX {
            // First frame seen: record the flag word without treating it as a hit, so a
            // sign that is already flagged when it loads does not drop
            // anything.
            slot = core::ptr::read_volatile(core::ptr::addr_of!(SIGN_WAIT_NEXT));
            actors.add(slot).write_volatile(sign as usize);
            lasts.add(slot).write_volatile(a00);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(SIGN_WAIT_NEXT),
                (slot + 1) % SIGN_WAIT_SLOTS,
            );
            return;
        }

        let last = lasts.add(slot).read_volatile();
        lasts.add(slot).write_volatile(a00);
        if (a00 & 1) == 1 && (last & 1) == 0 {
            sign_cut_hook(sign);
        }
    }
}

/// Blade number n (global, from the APWorld / patcher) to its 16-bit flag.
/// Scene space comes first (save indexes 34-255), then dungeon space (34-252).
/// Same numbering as _build_custom_flag_mapping in the APWorld.
#[inline]
pub fn blade_number_to_flag(n: u32) -> u16 {
    let (space, local) = if n < BLADE_SCENE_BLOCK_FLAGS {
        (0u32, n)
    } else {
        (1u32, n - BLADE_SCENE_BLOCK_FLAGS)
    };
    let index = 34 + local / 128;
    let bit = local % 128;
    ((space << 15) | (index << 7) | bit) as u16
}

unsafe fn blade_side_insert(actor: *mut c_void, flag: u16) {
    let slot = BLADE_SIDE_NEXT % BLADE_SIDE_LEN;
    BLADE_SIDE_PTR[slot] = actor as usize;
    BLADE_SIDE_FLAG[slot] = flag;
    BLADE_SIDE_KEY[slot] = 0;
    BLADE_SIDE_NEXT = BLADE_SIDE_NEXT.wrapping_add(1);
}

/// Returns the blade flag stored for this item actor and forgets it. None if
/// the actor has no entry (not a blade item, or it was already taken).
unsafe fn blade_side_take(actor: *mut c_void) -> Option<u16> {
    let p = actor as usize;
    if p == 0 {
        return None;
    }
    for i in 0..BLADE_SIDE_LEN {
        if BLADE_SIDE_PTR[i] == p {
            BLADE_SIDE_PTR[i] = 0;
            return Some(BLADE_SIDE_FLAG[i]);
        }
    }
    None
}

/// True if `actor` is a grass blade item that is still waiting to be picked
/// up.
pub unsafe fn blade_side_contains(actor: *mut c_void) -> bool {
    let p = actor as usize;
    if p == 0 {
        return false;
    }
    for i in 0..BLADE_SIDE_LEN {
        if BLADE_SIDE_PTR[i] == p {
            return true;
        }
    }
    false
}

/// The textbox key for a grass blade item, returned on the first call only.
/// That call loads the blade's names into a reserved slot, so setup_traps can
/// queue the textbox once per pickup. Later calls return None.
pub unsafe fn blade_first_textbox_key(actor: *mut c_void) -> Option<u16> {
    let p = actor as usize;
    if p == 0 {
        return None;
    }
    for i in 0..BLADE_SIDE_LEN {
        if BLADE_SIDE_PTR[i] == p {
            if BLADE_SIDE_KEY[i] != 0 {
                return None;
            }
            let key = load_blade_name(BLADE_SIDE_FLAG[i]);
            BLADE_SIDE_KEY[i] = key;
            return Some(key);
        }
    }
    None
}

/// Cut hook for a blade in blade mode. Spawns the blade's AP item and records
/// its flag.
unsafe fn grass_blade_cut(blade: *mut u8, roomid: u32, pos: *mut math::Vec3f, packed: u32) -> u32 {
    let flag = (packed & 0xFFFF) as u16;
    if pos.is_null() {
        return 0;
    }
    // A collected blade is never spawned (see grass_spawn_skip_hook), so this only
    // guards against a stale value.
    if check_blade_flag(flag) {
        return 0;
    }
    // Own-game items spawn as their real item, resolved the same way the pots
    // do. Other players' items keep the placeholder (216).
    let own_id = blade_game_item_id(flag);
    // Trap pseudo-items (249..=254) are not models, so they spawn as a Rupoor
    // carrying the trap id (254 - item id) in param2 bits 19-22. spawn_item_on_
    // destroy_marked moves that into bits 4-7, where setup_traps reads it. This
    // is the same encoding as give_item_with_archipelago_flag_and_trap and the
    // item buffer path. 0xF means "not a trap".
    let trap_id: u32 = if (249..=254).contains(&own_id) {
        (254 - own_id) as u32
    } else {
        0xF
    };
    let spawn_id = if trap_id != 0xF {
        34
    } else if own_id == 0 {
        BLADE_ITEM_ID
    } else if own_id == 219 || bird_statue_unlock_flag_index(own_id).is_some() {
        own_id
    } else {
        dAcItem__determineFinalItemid(own_id as u64) as u16
    };
    let blade_param2 = (BLADE_SYNTHETIC_PARAM2 & !(0xF << 19)) | (trap_id << 19);
    // Outgoing placeholders: importance from bit 25 of the blade value (see the
    // spawn-skip hook, which reads BLADE_IMPORTANT_BITS). Only placeholders
    // (216) use it.
    DROP_PLACEHOLDER_FILLER = (packed >> 25) & 1 == 0;
    let item_actor =
        spawn_item_on_destroy_marked(roomid, *pos, 0, spawn_id, blade_param2, BLADE_PARAM2_MARK);
    if item_actor.is_null() {
        return 0;
    }
    blade_side_insert(item_actor as *mut c_void, flag);
    1
}

// Blade mode. A blade patch's params2 is 0x80000000 | (count << 14) | base
// (see stagepatchhandler.patch_grass_blade_base). GRASS_ATTEMPT counts the
// spawn attempts on the current patch; attempt a (0-based) is blade base + a.
static mut GRASS_PATCH_IS_BLADE: bool = false;
static mut GRASS_PATCH_BLADE_BASE: u32 = 0;
static mut GRASS_PATCH_BLADE_COUNT: u32 = 0;
static mut GRASS_ATTEMPT: u32 = 0;
static mut GRASS_PATCH_SKIP: u32 = 0;
// [PRESENT] debug: patch params1 bit 18 (present-timeline flag from the BZS).
// Set in grass_patch_begin_hook, carried in blade value bit 24 to the cut
// hook.
static mut GRASS_PATCH_PRESENT: bool = false;
static mut GRASS_PENDING: [u32; 2048] = [0; 2048];

#[inline]
fn grass_is_group2_flag(flag: u16) -> bool {
    (flag & CUSTOM_FLAG_GROUP2) != 0
        && (flag & CUSTOM_FLAG_GROUP1) == 0
        && (flag & 0x3FF) != CUSTOM_FLAG_NONE
}

// Grass blade flags are 16-bit: bit 15 = flag space (0 scene, 1 dungeon), bits
// 7-14 = save index (34-255 scene, 34-252 dungeon), bits 0-6 = bit within the
// page. They match blade_flag_to_location in the APWorld. The index can be any
// save index, so the existing flag accessors (which reach indexes 30+ through
// scene_page / dungeon_page) are used as they are.
#[inline]
pub fn decode_blade_flag(flag: u16) -> (u16, u16, u16) {
    ((flag >> 15) & 1, (flag >> 7) & 0xFF, flag & 0x7F)
}

// Blade names (IPC version 17). The name lists and per-blade index live in
// AP_IPC_ROOT.blade_names; the textbox reads one reserved slot of the
// item-name table (the last entry) for the blade being picked up.
/// Blade textbox keys. Each pickup takes the next of these reserved slots, in
/// turn, so a few quick pickups keep their own names. The slots are the last
/// BLADE_RESERVED_SLOTS entries of the item-name table.
pub const BLADE_RESERVED_SLOTS: usize = 8;
pub const BLADE_RESERVED_KEY_BASE: u16 = 0xFFF0;
pub const BLADE_RESERVED_INDEX_BASE: usize = AP_ITEM_TABLE_MAX - BLADE_RESERVED_SLOTS;
static mut BLADE_NAME_NEXT: usize = 0;

/// Blade number of a blade flag: scene blades first, then dungeon blades. This
/// is the order the APWorld assigns flags in, and the index into the name
/// index.
pub fn blade_number(flag: u16) -> Option<usize> {
    let (space, index, bit) = decode_blade_flag(flag);
    if index < 34 {
        return None;
    }
    let local = ((index as usize) - 34) * 128 + bit as usize;
    Some(
        if space == 0 {
            local
        } else {
            BLADE_SCENE_BLOCK_FLAGS as usize + local
        },
    )
}

/// Copies the names for `blade_flag` into the next round-robin reserved slot
/// and returns that slot's textbox key. Blades with no name get the generic
/// "Archipelago Item" / "another player" text.
pub unsafe fn load_blade_name(blade_flag: u16) -> u16 {
    let slot_no = BLADE_NAME_NEXT % BLADE_RESERVED_SLOTS;
    BLADE_NAME_NEXT = BLADE_NAME_NEXT.wrapping_add(1);
    let key = BLADE_RESERVED_KEY_BASE + slot_no as u16;
    let slot = core::ptr::addr_of_mut!(
        crate::ipc::AP_IPC_ROOT.item_info_table.entries[BLADE_RESERVED_INDEX_BASE + slot_no]
    );

    let mut item_buf = [0u16; 32];
    let mut player_buf = [0u16; 16];
    if !resolve_blade_names(blade_flag, &mut item_buf, &mut player_buf) {
        for (i, b) in b"Archipelago Item".iter().enumerate() {
            item_buf[i] = *b as u16;
        }
        for (i, b) in b"another player".iter().enumerate() {
            player_buf[i] = *b as u16;
        }
    }
    core::ptr::copy_nonoverlapping(
        item_buf.as_ptr() as *const u8,
        core::ptr::addr_of_mut!((*slot).item_name) as *mut u8,
        64,
    );
    core::ptr::copy_nonoverlapping(
        player_buf.as_ptr() as *const u8,
        core::ptr::addr_of_mut!((*slot).player_name) as *mut u8,
        32,
    );
    core::ptr::write_unaligned(core::ptr::addr_of_mut!((*slot).flag_id), key);
    key
}

/// Reads the item and player names for `blade_flag` from the names block.
/// Returns false if the blade has no valid name entry.
unsafe fn resolve_blade_names(
    blade_flag: u16,
    item_out: &mut [u16; 32],
    player_out: &mut [u16; 16],
) -> bool {
    let Some(n) = blade_number(blade_flag) else {
        return false;
    };
    let names = core::ptr::addr_of!(crate::ipc::AP_IPC_ROOT.blade_names);
    let count = core::ptr::read_unaligned(core::ptr::addr_of!((*names).count)) as usize;
    if n >= count {
        return false;
    }
    let pair = core::ptr::addr_of!((*names).index[n]) as *const u16;
    let item_idx = core::ptr::read_unaligned(pair) as usize;
    let player_idx = core::ptr::read_unaligned(pair.add(1)) as usize;
    let item_count = core::ptr::read_unaligned(core::ptr::addr_of!((*names).item_count)) as usize;
    let player_count =
        core::ptr::read_unaligned(core::ptr::addr_of!((*names).player_count)) as usize;
    if item_idx >= item_count || player_idx >= player_count {
        return false;
    }
    // The name arrays are packed, so copy them as bytes instead of taking
    // references into them.
    core::ptr::copy_nonoverlapping(
        core::ptr::addr_of!((*names).item_names[item_idx]) as *const u16,
        item_out.as_mut_ptr(),
        32,
    );
    core::ptr::copy_nonoverlapping(
        core::ptr::addr_of!((*names).player_names[player_idx]) as *const u16,
        player_out.as_mut_ptr(),
        16,
    );
    true
}

/// The game item id a blade should spawn as: its own item's id when the item
/// belongs to this game, 0 when it is another player's item.
pub unsafe fn blade_game_item_id(blade_flag: u16) -> u16 {
    let Some(n) = blade_number(blade_flag) else {
        return 0;
    };
    let names = core::ptr::addr_of!(crate::ipc::AP_IPC_ROOT.blade_names);
    let count = core::ptr::read_unaligned(core::ptr::addr_of!((*names).count)) as usize;
    if n >= count {
        return 0;
    }
    core::ptr::read_unaligned(core::ptr::addr_of!((*names).item_ids[n]))
}

pub unsafe fn set_blade_flag(flag: u16) {
    let (space, index, bit) = decode_blade_flag(flag);
    if space == 0 {
        flag::set_global_sceneflag(index, bit);
    } else {
        flag::set_global_dungeonflag(index, bit);
    }
}

pub unsafe fn check_blade_flag(flag: u16) -> bool {
    let (space, index, bit) = decode_blade_flag(flag);
    if space == 0 {
        flag::check_global_sceneflag(index, bit) != 0
    } else {
        flag::check_global_dungeonflag(index, bit) != 0
    }
}

unsafe fn grass_pending_bit(flag: u16) -> (usize, u32) {
    // Covers every 16-bit flag: patch-mode IDs (0x800 | local) and blade IDs.
    let idx = (flag as usize) >> 5;
    let bit = 1u32 << ((flag & 0x1F) as u32);
    (idx, bit)
}

// Grass blade count (landingpad #119, grass.asm G). Called where the game
// turns the random fraction into the blade count: fraction = floor(random *
// valid), with valid = the spawn points that passed the test. For blade
// patches the count is the valid points capped at the patch's blade count
// (params2 bits 14-21), so every blade can spawn. Vanilla patches keep the
// random count. Blade patch = params2 bit 31 set and low 24 bits not all ones
// (same test the begin hook uses).
#[no_mangle]
pub extern "C" fn grass_blade_count_hook(fraction: u32, valid: u32, patch: *mut c_void) -> u32 {
    if !grass_shuffle_on() {
        return fraction;
    }
    unsafe {
        let params2 =
            ((patch as *const u8).add(GRASS_PATCH_PARAMS2_OFFSET) as *const u32).read_unaligned();
        let is_blade = (params2 & 0x8000_0000) != 0 && (params2 & 0x00FF_FFFF) != 0x00FF_FFFF;
        if !is_blade {
            return fraction;
        }
        let blades = (params2 >> 14) & 0xFF;
        let result = valid.min(blades);
        result
    }
}

#[no_mangle]
pub extern "C" fn grass_patch_begin_hook(patch: *mut c_void) {
    if !grass_shuffle_on() {
        unsafe {
            GRASS_PATCH_IS_BLADE = false;
            GRASS_CURRENT_BLADE_VALUE = 0;
            GRASS_PATCH_SKIP = 0;
        }
        return;
    }
    unsafe {
        let params2 =
            ((patch as *const u8).add(GRASS_PATCH_PARAMS2_OFFSET) as *const u32).read_unaligned();
        let flag = (params2 & 0xFFF) as u16;
        GRASS_PATCH_IS_BLADE = false;
        if (params2 & GRASS_BLADE_MODE_BIT) != 0 && (params2 & 0xFFFFFF) != 0xFFFFFF {
            // Blade mode. Vanilla grass (low 24 bits all set, bit 31 maybe set) is
            // excluded above.
            GRASS_PATCH_IS_BLADE = true;
            GRASS_PATCH_BLADE_BASE = params2 & 0x3FFF;
            GRASS_PATCH_BLADE_COUNT = (params2 >> 14) & 0xFF;
            GRASS_PATCH_PRESENT =
                ((*(patch as *const actor::dAcOBase)).basebase.members.param1 >> 18) & 1 != 0;
            GRASS_ATTEMPT = 0;
            GRASS_CURRENT_BLADE_VALUE = 0;
            GRASS_PATCH_SKIP = 0;
        } else if grass_is_group2_flag(flag) {
            let item = (params2 >> 12) & 0x1FF;
            let trap = (params2 >> 21) & 0xF;
            // Bit 25: the outgoing placeholder is important (progression/useful), so it
            // keeps its textbox in every mode except All. Clear = filler.
            let important = (params2 >> 25) & 1;
            GRASS_CURRENT_BLADE_VALUE =
                (flag as u32) | (item << 12) | (trap << 21) | (important << 25);
            GRASS_PATCH_SKIP = check_ap_custom_flag(flag) as u32;
            // Recreating the patch means any item from an earlier cut is gone.
            let (idx, bit) = grass_pending_bit(flag);
            GRASS_PENDING[idx] &= !bit;
        } else {
            GRASS_CURRENT_BLADE_VALUE = 0;
            GRASS_PATCH_SKIP = 0;
        }
    }
}

/// Guest heap range that the grass-kind objects and blades were seen in. Any
/// pointer outside it is treated as corrupt so the hook never reads it.
#[inline]
fn grass_guest_ptr_ok(p: u64) -> bool {
    (0x0800_0000..0x1000_0000).contains(&p) && (p & 7) == 0
}

/// True when the free list at shared+0x50 is empty (head is the anchor at
/// +0x48) or the head node's prev link points back at the anchor.
/// spawnSingleGrass's pop relies on that link (it writes the head slot when
/// prev == anchor). Range checks alone are not enough: the Rust debug string
/// buffers sit inside the guest heap range and were accepted as nodes.
unsafe fn grass_free_list_ok(shared: *const u8) -> bool {
    let anchor = shared.add(0x48) as u64;
    let head = (shared.add(0x50) as *const u64).read_unaligned();
    if head == anchor {
        return true;
    }
    if !grass_guest_ptr_ok(head) {
        return false;
    }
    let prev = (head as *const u64).read_unaligned();
    let next = ((head + 8) as *const u64).read_unaligned();
    if prev != anchor {
        return false;
    }
    if next == anchor {
        return true;
    }
    grass_guest_ptr_ok(next) && (next as *const u64).read_unaligned() == head
}

// Blade numbers already spawned for the current room load. The two twins of a
// patch (past and present copies at the same spot) both spawn, so each blade
// would appear twice. The first copy to claim a number keeps it. Claims reset
// when the shared grass-kind object changes (it is per room load).
static mut GRASS_CLAIM_SHARED: usize = 0;
static mut GRASS_CLAIM_BITS: [u64; 1000] = [0; 1000];

unsafe fn grass_claim_blade(shared: usize, n: u32) -> bool {
    if GRASS_CLAIM_SHARED != shared {
        GRASS_CLAIM_SHARED = shared;
        GRASS_CLAIM_BITS = [0; 1000];
    }
    let word = (n / 64) as usize;
    let bit = 1u64 << (n % 64);
    if GRASS_CLAIM_BITS[word] & bit != 0 {
        return false;
    }
    GRASS_CLAIM_BITS[word] |= bit;
    true
}

#[no_mangle]
pub extern "C" fn grass_spawn_skip_hook(_shared: *mut c_void) -> u32 {
    if !grass_shuffle_on() {
        // Vanilla: spawnSingleGrass runs unchanged (return 0 = normal path in
        // grass.asm B).
        return 0;
    }
    unsafe {
        // spawnSingleGrass pops a blade from the shared grass-kind object's free
        // list (sentinel +0x48, head +0x50) without checking it. If the list is
        // not a valid linked list the guest dereferences garbage and crashes. Skip
        // the patch instead of walking a corrupt list.
        if _shared.is_null() {
            return 1;
        }
        let shared = _shared as *const u8;
        let ok = grass_free_list_ok(shared);
        if !ok {
            return 1;
        }
        // spawnSingleGrass gets a shared grass-kind object here, not the patch, so
        // params2 can't be read from it. grass_patch_begin_hook runs with the real
        // patch and already set GRASS_CURRENT_BLADE_VALUE and GRASS_PATCH_SKIP.
        if GRASS_PATCH_IS_BLADE {
            let attempt = GRASS_ATTEMPT;
            GRASS_ATTEMPT = attempt.wrapping_add(1);
            if attempt >= GRASS_PATCH_BLADE_COUNT {
                // Past the blade count the APWorld knows for this patch. Report success
                // without creating a blade (code 2). Returning 0 here made vanilla blades,
                // which drop vanilla items (the soup), so extra spawn points were not
                // harmless.
                GRASS_CURRENT_BLADE_VALUE = 0;
                return 2;
            }
            let n = GRASS_PATCH_BLADE_BASE + attempt;
            if n >= BLADE_CAPACITY {
                GRASS_CURRENT_BLADE_VALUE = 0;
                return 2;
            }
            let flag = blade_number_to_flag(n);
            let collected = check_blade_flag(flag);
            if collected {
                // Collected earlier: report success without creating the blade (code 2).
                GRASS_CURRENT_BLADE_VALUE = 0;
                return 2;
            }
            // The other twin already spawned this blade in this room load.
            if !grass_claim_blade(shared as usize, n) {
                GRASS_CURRENT_BLADE_VALUE = 0;
                return 2;
            }
            GRASS_CURRENT_BLADE_VALUE = GRASS_BLADE_MODE_BIT
                | (flag as u32)
                | ((blade_is_important(n) as u32) << 25)
                | ((GRASS_PATCH_PRESENT as u32) << 24);
            return 0;
        }
        GRASS_PATCH_SKIP
    }
}

#[no_mangle]
pub extern "C" fn grass_blade_init_hook(blade: *mut u8) {
    // Vanilla: keep the blade's own value at +0x38 (the original store already
    // ran).
    if !grass_shuffle_on() {
        return;
    }
    unsafe {
        (blade.add(GRASS_BLADE_VALUE_OFFSET) as *mut u32)
            .write_unaligned(GRASS_CURRENT_BLADE_VALUE);
    }
}

#[no_mangle]
pub extern "C" fn grass_cut_drop_hook(
    param2_s0x18: u8,
    roomid: u32,
    pos: *mut math::Vec3f,
    param_4: u32,
    param_5: *mut c_void,
    blade: *mut u8,
) -> u32 {
    if !grass_shuffle_on() {
        unsafe {
            return checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5);
        }
    }
    unsafe {
        let packed = (blade.add(GRASS_BLADE_VALUE_OFFSET) as *const u32).read_unaligned();
        if (packed & GRASS_BLADE_MODE_BIT) != 0 {
            return grass_blade_cut(blade, roomid, pos, packed);
        }
        let flag = (packed & 0xFFF) as u16;
        if !grass_is_group2_flag(flag) {
            // Not a shuffled grass item. The vanilla drop reads the packed blade value as
            // an item id, so it gave random items (cold pumpkin soup). Drop a
            // Green Rupee instead. Vanilla param2 (0xFFFFFFFF) means no AP
            // custom flag, so there is no check.
            if pos.is_null() {
                return 0;
            }
            let rupee_actor = spawn_item_on_destroy_marked(
                roomid,
                *pos,
                0,
                GRASS_FALLBACK_RUPEE_ITEMID,
                0xFFFF_FFFF,
                0,
            );
            return if rupee_actor.is_null() { 0 } else { 1 };
        }
        // Every cut blade drops its own item (no one-item-per-patch limit).
        let (idx, bit) = grass_pending_bit(flag);
        if pos.is_null() {
            return 0;
        }

        let item_id = ((packed >> 12) & 0x1FF) as u16;
        let trap_nibble = (packed >> 21) & 0xF;
        let new_itemid = if item_id == 219 || bird_statue_unlock_flag_index(item_id).is_some() {
            item_id
        } else {
            dAcItem__determineFinalItemid(item_id as u64) as u16
        };
        let local_flag = (flag & 0x3FF) as u32;
        let synthetic_param2: u32 =
            (0xFF << 24) | (1 << 18) | (trap_nibble << 19) | (local_flag << 8);

        // Outgoing placeholders: importance from params2 bit 25 (see
        // grass_patch_begin_hook).
        DROP_PLACEHOLDER_FILLER = (packed >> 25) & 1 == 0;
        let item_actor = spawn_item_on_destroy_marked(
            roomid,
            *pos,
            0,
            new_itemid,
            synthetic_param2,
            GROUP2_PARAM2_MARK,
        );
        if item_actor.is_null() {
            return 0;
        }
        GRASS_PENDING[idx] |= bit;
        1
    }
}

/// Pot sanity: replaces the `bl checkParam2OnDestroy` calls that drop a pot's
/// vanilla item. Two call sites reach it through a jumptable stub (landingpad
/// #108) that passes the actor (x19) as a sixth argument:
///   - runtime 0x7100eca45c: the shared object base-class update, which is
///     what drops items for almost every pot (314 of 318 have param1 bits
///     14-15 set and never enter the Rebirth state). It serves many actor
///     types, so the actor id is checked here.
///   - runtime 0x71009b96a4: dAcOtubo_c's Rebirth state (4 pots in D301).
///
/// Patched pots carry the TgReact param2 layout, except the item id is stored
/// in param2 bits 0-7 (+ bit 23 as the 9th bit), since a pot's param1 has no
/// room. Anything that isn't a pot, pots whose custom flag is 0x3FF
/// (unpatched, the vanilla value), ammo pots (vanilla drop id 0xFE) and pots
/// whose check was already collected keep the vanilla drop. After spawning,
/// the actor's custom flag is set to 0x3FF in memory so the repeated per-frame
/// call (and the second call site) can't drop a second item.
#[no_mangle]
pub extern "C" fn pot_spawn_custom_item(
    param2_s0x18: u8,
    roomid: u32,
    pos: *mut math::Vec3f,
    param_4: u32,
    param_5: *mut c_void,
    pot: *mut actor::dAcOBase,
) -> u32 {
    unsafe {
        let is_pot = !pot.is_null()
            && ((*pot).basebase.members.actorid == actor::ACTORID::OBJ_TUBO as u16
                || (*pot).basebase.members.actorid == actor::ACTORID::OBJ_TUBO_BIG as u16
                || (*pot).basebase.members.actorid == PUMPKIN_ACTORID
                || (*pot).basebase.members.actorid == BARREL_ACTORID);

        if is_pot {
            let param2 = (*pot).members.base.param2;
            let raw_flag = (param2 >> 8) & 0x3FF;

            // Pumpkin shuffle: the actor's params are wiped after creation, so look
            // the item up by position in the patcher-written table instead. Calls
            // with vanilla drop id 0xFF are the "delete without dropping anything"
            // path, so they never drop.
            if (*pot).basebase.members.actorid == PUMPKIN_ACTORID {
                if param2_s0x18 != 0xFF && pumpkin_drop_custom_item(pot, param2_s0x18, roomid, pos)
                {
                    // Bit 0 set = "an item was dropped", same as vanilla
                    return 1;
                }
                // Delete-branch hook (pumpkin.asm, w3 = PUMPKIN_NO_VANILLA_DROP): that
                // branch never dropped a vanilla item, so don't start now.
                if param_4 == PUMPKIN_NO_VANILLA_DROP {
                    return 0;
                }
                return checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5);
            }

            // Barrels: the item comes from the position-keyed table. barrel.asm NOPs
            // the vanilla "has a drop" guard so barrels that drop nothing in vanilla
            // reach this hook too; for barrels not in the table the guard is
            // re-applied here (rebirth barrels, which have no guard, always keep
            // the vanilla call).
            if (*pot).basebase.members.actorid == BARREL_ACTORID {
                if barrel_drop_custom_item(pot, roomid, pos) {
                    // Bit 0 set = "an item was dropped", same as vanilla
                    return 1;
                }
                let base = pot as *const u8;
                if *base.add(BARREL_HAS_DROP_OFFSET) != 0 || *base.add(BARREL_REBIRTH_OFFSET) != 0 {
                    return checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5);
                }
                return 0;
            }

            // Big pots: vanilla drop id is always 0xFF (nothing drops), so unlike
            // pumpkins there is no 0xFF guard here; the item comes from the
            // position-keyed table.
            if (*pot).basebase.members.actorid == actor::ACTORID::OBJ_TUBO_BIG as u16 {
                if big_pot_drop_custom_item(pot, roomid, pos) {
                    // Bit 0 set = "an item was dropped", same as vanilla
                    return 1;
                }
                return checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5);
            }

            // Pots: the item comes from the position-keyed pot table (see
            // patch_pot_entry). A pot with no table entry keeps its vanilla
            // drop.
            if (*pot).basebase.members.actorid == actor::ACTORID::OBJ_TUBO as u16 {
                if pot_drop_custom_item(pot, roomid, pos) {
                    // Bit 0 set = "an item was dropped", same as vanilla
                    return 1;
                }
                return checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5);
            }

            // Pots use custom flag group 1 (extended pages).
            if raw_flag != 0x3FF
                && param2_s0x18 != 0xFE
                && !check_ap_custom_flag(raw_flag as u16 | CUSTOM_FLAG_GROUP1)
            {
                let new_itemid =
                    dAcItem__determineFinalItemid(item_id_9bit(param2 & 0xFF, param2 >> 23) as u64)
                        as u16;

                let drop_pos = if pos.is_null() {
                    (*pot).members.base.pos
                } else {
                    *pos
                };

                let item_actor = spawn_item_on_destroy(
                    roomid,
                    drop_pos,
                    (*pot).members.base.rot.y,
                    new_itemid,
                    param2,
                    true,
                );

                if !item_actor.is_null() {
                    (*pot).members.base.param2 |= 0x3FF00;
                    // Bit 0 set = "an item was dropped", same as vanilla
                    return 1;
                }
            }
        }

        checkParam2OnDestroy(param2_s0x18, roomid, pos, param_4, param_5)
    }
}

#[no_mangle]
pub extern "C" fn academy_bell_give_custom_item() {
    unsafe {
        let bell_actor: *mut actor::dAcObell;
        asm!("mov {0:x}, x19", out(reg) bell_actor);

        // Item id: params1 bits 0-7 + params2 bit 18 (9th bit).
        let itemid = item_id_9bit(
            (*bell_actor).base.basebase.members.param1 & 0xFF,
            (*bell_actor).base.members.base.param2 >> 18,
        ) as u32;
        let param1 = 0x19FC00 | itemid; // item will set sceneflag 127 on collection
        asm!("mov w1, {0:w}", in(reg) param1);

        // Read Archipelago custom_flag from Bell actor's params2 bits 8-17 (10 bits)
        // and set NEXT_CUSTOM_FLAG so spawned_actor_traps() propagates it
        // to the spawned item actor's params2
        let custom_flag = ((*bell_actor).base.members.base.param2 >> 8) & 0x3FF;
        if custom_flag != 0x3FF {
            NEXT_CUSTOM_FLAG = custom_flag as u16;
            NEXT_CUSTOM_FLAG_PENDING = 1;
        }

        // Replaced instructions
        asm!("mov w4, #0xFFFFFFFF", "mov w5, wzr");
    }
}

#[no_mangle]
pub extern "C" fn check_bucha_local_sceneflag(flag: u32) -> u16 {
    unsafe {
        if &CURRENT_STAGE_NAME[..5] == b"F100\0" {
            return flag::check_local_sceneflag(flag);
        }
        return 1;
    }
}

#[no_mangle]
pub extern "C" fn check_stage_on_bucha_interaction(param1: u64) -> u64 {
    unsafe {
        if &CURRENT_STAGE_NAME[..5] != b"F100\0" {
            asm!("add lr, lr, #0x234");
        }

        // Replaced intructions
        asm!(
            "mov x19, {0:x}",
            "mov w8, #0x2651",
            in(reg) param1,
        );
        return param1;
    }
}

#[no_mangle]
pub extern "C" fn fix_bottle_items_from_npcs(param1: u64, param2: u64, param3: u32) {
    unsafe {
        if flag::check_storyflag(894) == 0 {
            ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;
        }

        // Replaced instructions
        asm!("mov w0, #0x281", "mov w3, #2", "mov x1, {0:x}", "mov w2, {1:w}", in(reg) param2, in(reg) param3);
    }
}

#[no_mangle]
pub extern "C" fn rotate_freestanding_items(item_actor: *mut dAcItem) {
    unsafe {
        let mut degrees = 1.5f32;

        // If is trap
        if ((*item_actor).base.members.base.param2 >> 4) & 0xF != 0xF {
            degrees = -1.5;
        }

        // Spin items if not a stamina or light fruit
        if (*item_actor).itemid != 42 && (*item_actor).itemid != 47 {
            (*item_actor).rot_increment.x = getRotFromDegrees(degrees);
        }
    }
}

#[no_mangle]
pub extern "C" fn fix_freestanding_item_y_offset(item_actor: *mut dAcItem) {
    unsafe {
        let actor_param1 = (*item_actor).base.basebase.members.param1;

        if (*item_actor).itemid != 42 {
            let mut use_default_scaling = false;
            let mut y_offset = 0.0f32;
            let item_rot = (*item_actor).base.members.base.rot;

            // Item id
            match dAcItem__determineFinalItemid((actor_param1 & 0x1FF).into()) {
                // Sword + Sailcloth | Harp | Digging Mitts | Scattershot | Beedle's Insect Cage | Ancient Flower | Sot | Songs
                9..=15 | 16 | 56 | 105 | 159 | 166 | 180 | 186..=193 => y_offset = 20.0,
                // Bow | Iron Bow | Sacred Bow | Sea Chart | Wooden Shield | Hylian Shield
                19 | 90 | 91 | 98 | 116 | 125 => y_offset = 23.0,
                // Clawshots | Spiral Charge | Loftwing | Mogma Mitts | Life Tree Seedling
                20 | 21 | 219 | 99 | 197 => y_offset = 25.0,
                // Bird Statue Unlocks
                300..=327 => y_offset = 5.0,
                // AC BK | FS BK
                25 | 26 => y_offset = 30.0,
                // SSH BK, ET Key, SVT BK, ET BK | Amber Tablet
                27..=30 | 99 | 179 => y_offset = 24.0,
                // LMF BK
                31 => y_offset = 27.0,
                // Crystal Pack | 5 Bombs | Single Crystal | Beetle | Pouch | Pouch Expansion | Small Bomb Bag | Big Bug Net | Eldin Ore
                35 | 40 | 48 | 53 | 112 | 113 | 134 | 140 | 165 => y_offset = 18.0,
                // Bellows | Bug Net | Bomb Bag
                49 | 71 | 92 => y_offset = 26.0,
                36          // Glittering Spores
                | 52        // Slingshot
                | 54        // Bottle of Water
                | 55        // Mushroom Spores
                | 65        // Guardian Potion
                | 66        // Guardian Potion+
                | 68        // Water Dragon's Scale
                | 70        // Bug Medal
                | 74        // Sacred Water
                | 78        // Heart Potion
                | 79        // Heart Potion+
                | 81        // Heart Potion++
                | 84        // Stamina Potion
                | 85        // Stamina Potion+
                | 86        // Air Potion
                | 87        // Air Potion+
                | 88        // Fairy in a Bottle
                | 100..=104 // Medals
                | 108..=111 // Wallets
                | 114       // Life Medal
                | 126       // Revitalizing Potion
                | 127       // Revitalizing Potion+
                | 153       // Empty Bottle
                | 161..=164 // Treasures
                | 167..=170 // Treasures
                | 172..=174 // Treasures
                | 178       // Ruby Tablet
                | 194       // Revitalizing Potion++
                | 195       // Hot Pumpkin Soup
                | 196       // Cold Pumpkin Soup
                | 198       // Life Tree Fruit
                | 217       // Greg The Green Rupee
                | 218       // Tim The Tumbleweed
                | 199 => y_offset = 16.0,
                // 10 Deku Seeds
                60 => {
                    y_offset = 15.0;
                    use_default_scaling = true;
                },
                // Beetle Upgrades
                75..=77 => y_offset = 10.0,
                // Heart Container
                93 => use_default_scaling = true,
                // Triforces
                95..=97 => {
                    y_offset = 24.0;
                    use_default_scaling = true;
                },
                // Sailcloth | Seed Satchel | Golden Skull
                15 | 128 | 175 => y_offset = 14.0,
                // Map | Quiver | Whip | Emerald Tablet | Maps
                50 | 131 | 137 | 177 | 207..=213 => y_offset = 19.0,
                // Earrings
                138 => y_offset = 6.0,
                // Letter | Monster Horn
                158 | 171 => y_offset = 12.0,
                // Archipelago Item (Letter model uses smaller offset, custom models float higher)
                216 => y_offset = if RANDOMIZER_SETTINGS.archipelago_item_model == 0 { 12.0 } else { 30.0 },
                // Rattle
                160 => {
                    y_offset = 5.0;
                    use_default_scaling = true;
                },
                // Goddess Plume
                176 => y_offset = 17.0,
                // 10 Bombs | 5 Deku Seeds
                41 | 57 => use_default_scaling = true,
                // Heart | 10 Arrows
                6 | 8 => use_default_scaling = true,
                _ => y_offset = 0.0,
            }

            // Only apply the offset if the item isn't tilted
            if item_rot.x < 0x2000 || item_rot.x > 0xE000 {
                (*item_actor).freestanding_y_offset = y_offset;
            }

            if use_default_scaling {
                (*item_actor).base.members.base.rot.y |= 1;
            } else {
                (*item_actor).base.members.base.rot.y &= 0xFFFE;
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn fix_freestanding_item_horizontal_offset(item_actor: *mut dAcItem) {
    unsafe {
        // If the item is facing sideways, apply a horizontal offset (i.e. stamina
        // fruit on walls) and rotate the item if necessary
        let item_rot = (*item_actor).base.members.base.rot;
        if item_rot.x > 0x2000 && item_rot.x < 0xE000 {
            let actor_param1 = (*item_actor).base.basebase.members.param1;
            let mut h_offset = 0.0f32;
            let mut angle_change_x = 0u16;
            let mut angle_change_y = 0u16;
            let mut angle_change_z = 0u16;

            // Item id
            match actor_param1 & 0x1FF {
                // Rupees + Greg The Green Rupee
                2 | 3 | 4 | 32 | 33 | 34 | 217 => h_offset = 20.0,
                // Progressive Sword
                9..=14 => {
                    h_offset = 7.0;
                    angle_change_x = 0xD900;
                    angle_change_y = 0xF400;
                    angle_change_z = 0xF600;
                },
                // Goddess's Harp | All Songs
                16 | 186..=193 => {
                    h_offset = 17.0;
                    angle_change_x = 0x0800;
                    angle_change_y = 0x2500;
                    angle_change_z = 0x0800;
                },
                // Progressive Bow
                19 | 90 | 91 => h_offset = 17.0,
                // Clawshots
                20 => {
                    h_offset = 25.0;
                    angle_change_x = 0x0500;
                    angle_change_y = 0x2400;
                },
                // Spiral Charge | Loftwing | Bird Statue Unlocks
                21 | 219 | 300..=327 => {
                    h_offset = 27.0;
                    angle_change_y = 0x3000;
                    angle_change_z = 0x0300;
                },
                // AC BK
                25 => {
                    h_offset = 50.0;
                    angle_change_x = 0xEF00;
                },
                // FS BK | SVT BK
                26 | 29 => h_offset = 40.0,
                // SSH BK
                27 => h_offset = 47.0,
                // Key Piece
                28 => {
                    h_offset = 10.0;
                    angle_change_x = 0x0800;
                    angle_change_y = 0x2000;
                    angle_change_z = 0x0800;
                },
                // ET BK
                30 => h_offset = 60.0,
                // LMF BK | Small Seed Satchel | Whip
                31 | 128 | 137 => h_offset = 25.0,
                // Gratitude Crystal Pack | Single Crystal
                35 | 48 => h_offset = 28.0,
                // 5 Bombs | 10 Bombs
                40 | 41 => {
                    h_offset = 20.0;
                    angle_change_y = 0x1600;
                },
                // Gust Bellows
                49 => {
                    h_offset = 35.0;
                    angle_change_x = 0x1100;
                    angle_change_z = 0x2000;
                },
                // Progressive Slingshot
                52 | 105 => {
                    h_offset = 30.0;
                    angle_change_x = 0x1000;
                    angle_change_z = 0x1000;
                },
                // Progressive Beetle
                53 | 75..=77 => {
                    h_offset = 40.0;
                    angle_change_x = 0xE000;
                    angle_change_y = 0xCB00;
                    angle_change_z = 0xB000;
                },
                // Progressive Mitts
                56 | 99 => {
                    h_offset = 45.0;
                    angle_change_y = 0xE800;
                },
                // Water Dragon Scale | Sea Chart
                68 | 98 => h_offset = 15.0,
                // Bug Medal | Life Medal
                70 | 114 => {
                    h_offset = 15.0;
                    angle_change_x = 0x0A80;
                },
                // Progressive Bug Net
                71 | 140 => {
                    h_offset = 30.0;
                    angle_change_x = 0x1000;
                    angle_change_y = 0xE800;
                    angle_change_z = 0x2000;
                },
                // Bomb Bag
                92 => h_offset = 45.0,
                // Heart Container | Progressive Pouch | Life Tree Fruit
                93 | 112 | 113 | 198 => h_offset = 35.0,
                // Heart Piece
                94 => h_offset = 40.0,
                // Triforce Pieces
                95..=97 => h_offset = 75.0,
                // Heart Medal | Rupee Medal | Treasure Medal | Potion Medal | Cursed Medal
                100..=104 => {
                    h_offset = 15.0;
                    angle_change_y = 0x4000;
                    angle_change_z = 0x0A00;
                },
                36          // Glittering Spores
                | 54        // Bottle of Water
                | 55        // Mushroom Spores
                | 65        // Guardian Potion
                | 66        // Guardian Potion+
                | 74        // Sacred Water
                | 78        // Heart Potion
                | 79        // Heart Potion+
                | 81        // Heart Potion++
                | 84        // Stamina Potion
                | 85        // Stamina Potion+
                | 86        // Air Potion
                | 87        // Air Potion+
                | 88        // Fairy in a Bottle
                | 108..=111 // Wallets
                | 126       // Revitalizing Potion
                | 127       // Revitalizing Potion+
                | 153       // Empty Bottle
                | 163       // Tumbleweed
                | 218       // Tim The Tumbleweed
                | 194       // Revitalizing Potion++
                | 195       // Hot Pumpkin Soup
                | 196       // Cold Pumpkin Soup
                | 199 => h_offset = 20.0, // Extra Wallet
                // Wooden Shield | Hylian Shield
                116 | 125 => {
                    h_offset = 25.0;
                    angle_change_x = 0x0800;
                    angle_change_y = 0x2400;
                    angle_change_z = 0x1000;
                },
                // Small Quiver
                131 => {
                    h_offset = 25.0;
                    angle_change_x = 0x1000;
                    angle_change_z = 0x1000;
                },
                // Small Bomb Bag
                134 => h_offset = 30.0,
                // Fireshield Earrings
                138 => h_offset = 20.0,
                // Cawlin's Letter | Archipelago Item
                158 | 216 => {
                    h_offset = 15.0;
                    angle_change_y = 0x2000;
                },
                // Beedle's Insect Cage
                159 => {
                    h_offset = 40.0;
                    angle_change_y = 0x2000;
                },
                // Rattle
                160 => {
                    h_offset = 25.0;
                    angle_change_y = 0xE000;
                },
                // Seeds | All Treasures
                57 | 60 | 63 | 64 | 165..=176 => h_offset = 25.0,
                // Tablets
                177..=179 => {
                    h_offset = 10.0;
                    angle_change_x = 0x0800;
                    angle_change_y = 0x2000;
                    angle_change_z = 0x0800;
                },
                // Stone of Trials
                180 => {
                    h_offset = 20.0;
                    angle_change_x = 0x0800;
                    angle_change_y = 0x2000;
                    angle_change_z = 0x0800;
                },
                // Small Keys
                1 | 200..=206 => {
                    h_offset = 5.0;
                    angle_change_x = 0x0C00;
                    angle_change_y = 0x1000;
                    angle_change_z = 0x0600;
                },
                // Maps
                50 | 207..=213 => {
                    h_offset = 30.0;
                    angle_change_x = 0x0800;
                    angle_change_y = 0x1000;
                    angle_change_z = 0x0800;
                },
                _ => h_offset = 0.0,
            }

            // Use trigonometry to figure out the horizontal offsets
            // Assume items are tilted on the x rotation and turned with the
            // y rotation to get whatever angle they have. If they're rotated with z
            // change it accordingly
            let mut facing_angle = item_rot.y;
            if facing_angle == 0 {
                facing_angle = 0 - item_rot.z;
                (*item_actor).base.members.base.rot.y = facing_angle;
                (*item_actor).base.members.base.rot.z = 0;
            }
            let facing_angle_radians: f32 = (facing_angle as f32 / 65535_f32) * 2.0 * 3.14159;
            let xOffset = sinf(facing_angle_radians) * h_offset;
            let zOffset = cosf(facing_angle_radians) * h_offset;
            (*item_actor).base.members.base.pos.x += xOffset;
            (*item_actor).base.members.base.pos.z += zOffset;
            (*item_actor).base.members.base.rot.x = 0;
            (*item_actor).base.members.base.rot.x += angle_change_x;
            (*item_actor).base.members.base.rot.y += angle_change_y;
            (*item_actor).base.members.base.rot.z += angle_change_z;
        }
    }
}

#[no_mangle]
pub extern "C" fn check_and_open_trial_gates(collected_item: u16) {
    unsafe {
        // Don't try to open any trial gates if the setting isn't on
        if RANDOMIZER_SETTINGS.skip_harp_playing == 0 {
            return;
        }

        // Return early if we aren't collecting any relevant items
        let relevant_items = [
            flag::ITEMFLAGS::GODDESS_HARP,
            flag::ITEMFLAGS::FARORE_COURAGE,
            flag::ITEMFLAGS::NAYRU_WISDOM,
            flag::ITEMFLAGS::DIN_POWER,
            flag::ITEMFLAGS::FARON_SONG_OF_THE_HERO_PART,
            flag::ITEMFLAGS::SONG_OF_THE_HERO,
        ];
        if !relevant_items
            .iter()
            .any(|&item| item as u16 == collected_item)
        {
            return;
        }

        let mut open_trial_gate = false;
        // If we have the Goddess Harp and the appropriate song, set
        // the scene flag for the trial gate being open. If we're in
        // the scene index where the trial is, try to find the trial gate actor and
        // open it.
        if flag::check_itemflag(flag::ITEMFLAGS::GODDESS_HARP) == 1 {
            if flag::check_itemflag(flag::ITEMFLAGS::FARORE_COURAGE) == 1 {
                flag::set_global_sceneflag(1, 17);
                if (*SCENEFLAG_MGR).sceneindex == 1 {
                    open_trial_gate = true;
                }
            }
            if flag::check_itemflag(flag::ITEMFLAGS::NAYRU_WISDOM) == 1 {
                flag::set_global_sceneflag(7, 91);
                if (*SCENEFLAG_MGR).sceneindex == 7 {
                    open_trial_gate = true;
                }
            }
            if flag::check_itemflag(flag::ITEMFLAGS::DIN_POWER) == 1 {
                flag::set_global_sceneflag(4, 70);
                if (*SCENEFLAG_MGR).sceneindex == 4 {
                    open_trial_gate = true;
                }
            }
            if flag::check_itemflag(flag::ITEMFLAGS::SONG_OF_THE_HERO) == 1 {
                flag::set_global_sceneflag(0, 69);
                if (*SCENEFLAG_MGR).sceneindex == 0 {
                    open_trial_gate = true;
                }
            }
        }

        // Open the trial gate if we're potentially on the same stage as the one that
        // we're opening
        if open_trial_gate {
            // Try to find the trial gate actor
            let mut trial_gate_actor =
                actor::find_actor_by_type(actor::ACTORID::OBJ_WARP, core::ptr::null_mut())
                    as *mut actor::dAcOWarp;
            // If it exists, change it's state to open
            if !trial_gate_actor.is_null() {
                ((*(*trial_gate_actor).state_mgr.vtable).change_state)(
                    &mut (*trial_gate_actor).state_mgr as *mut actor::StateMgr,
                    &mut dAcOWarp__StateGateOpen as *mut c_void,
                );
            }
        }
    }
}

// Bird Statue unlock items. Each one owns a scene flag in scene 6 (an index
// the game does not use) whose number is returned here. Keep this in sync with
// ALL_BIRD_STATUE_UNLOCK_ITEMS in constants/itemconstants.py and the
// Archipelago custom flag pool, which reserves the same flags (IDs 0-31) so
// nothing else ever writes to them.
pub const BIRD_STATUE_UNLOCK_SCENE_INDEX: u16 = 6;
// Scale applied to the SaveObjectA statue model when it is used as an item.
const BIRD_STATUE_ITEM_MODEL_SCALE: f32 = 0.2;
// Bird Statue unlock items occupy ids 300..=327 (28 items, one per statue).
// The flag index is `id - 300`, matching the item's index in
// ALL_BIRD_STATUE_UNLOCK_ITEMS. Keep these in sync with data/items.yaml and
// custom-items.asm.
pub const BIRD_STATUE_UNLOCK_FIRST_ITEM_ID: u16 = 300;
pub const BIRD_STATUE_UNLOCK_LAST_ITEM_ID: u16 = 327;

// ---------------------------------------------------------------------------
// Bird Statues Give Items
//
// Each of the 28 Bird Statues is a location. Touching one sets a flag
// (a scene flag for most, a story flag 800-807 for some). Each region's
// starting statue has its flag preset at game start, so its flag can't tell us
// it was touched; the patcher marks those statues (BIRD_STATUE_STARTING_BIT in
// their custom flag entry) and they only give their item once the player walks
// up to the statue. Once the flag reads set (and, for a starting statue, the
// player is next to it), the item
// the patcher stored for that statue is given with the normal item-get
// animation (or as a real trap actor), exactly like decoupled Goddess Cubes.
// ---------------------------------------------------------------------------

/// "BIRD" as a little-endian u32; the patcher writes it next to the statue
/// tables only when at least one statue has an item.
const BIRD_STATUE_MAGIC_VALUE: u32 = 0x4452_4942;

#[derive(Copy, Clone, PartialEq, Eq)]
enum BirdStatueRegion {
    Faron,
    Eldin,
    Lanayru,
}

#[derive(Copy, Clone)]
enum BirdStatueTrigger {
    /// Global scene flag: (scene index, flag)
    Scene(u16, u16),
    /// Story flag
    Story(u16),
}

#[derive(Copy, Clone)]
struct BirdStatue {
    trigger: BirdStatueTrigger,
    region:  BirdStatueRegion,
}

const fn statue(trigger: BirdStatueTrigger, region: BirdStatueRegion) -> BirdStatue {
    BirdStatue { trigger, region }
}

/// Same order as BIRD_STATUE_LOCATION_NAMES in stagepatchhandler.py (and the
/// AP location codes 2773911..=2773936, then 2774485..=2774486). Flags match
/// bird_statue_data.yaml.
const BIRD_STATUES: [BirdStatue; 28] = {
    use BirdStatueRegion::*;
    use BirdStatueTrigger::*;
    [
        statue(Scene(10, 35), Faron),  // Sealed Grounds
        statue(Scene(10, 31), Faron),  // Behind the Temple
        statue(Story(800), Faron),     // Faron Woods Entry
        statue(Story(801), Faron),     // In the Woods
        statue(Story(802), Faron),     // Viewing Platform
        statue(Scene(1, 103), Faron),  // Deep Woods
        statue(Scene(1, 104), Faron),  // Forest Temple
        statue(Story(803), Faron),     // The Great Tree
        statue(Scene(2, 32), Faron),   // Lake Floria
        statue(Scene(2, 33), Faron),   // Floria Waterfall
        statue(Story(804), Eldin),     // Volcano Entrance
        statue(Story(805), Eldin),     // Volcano East
        statue(Story(806), Eldin),     // Volcano Ascent
        statue(Story(807), Eldin),     // Temple Entrance
        statue(Scene(7, 68), Lanayru), // Lanayru Mine Entry
        statue(Scene(7, 66), Lanayru), // Desert Entrance
        statue(Scene(7, 51), Lanayru), // West Desert
        statue(Scene(7, 77), Lanayru), // Desert Gorge
        statue(Scene(7, 78), Lanayru), // Temple of Time
        statue(Scene(7, 67), Lanayru), // North Desert
        statue(Scene(7, 2), Lanayru),  // Stone Cache
        statue(Scene(8, 10), Lanayru), // Ancient Harbour
        statue(Scene(8, 28), Lanayru), // Skipper's Retreat
        statue(Scene(8, 85), Lanayru), // Shipyard
        statue(Scene(8, 84), Lanayru), // Pirate Stronghold
        statue(Scene(9, 12), Lanayru), // Lanayru Gorge
        statue(Scene(5, 101), Eldin),  // Inside the Volcano
        statue(Scene(15, 114), Eldin), // Inside Fire Sanctuary
    ]
};

/// Bit 15 of a BIRD_STATUE_CUSTOM_FLAGS entry: this statue is its region's
/// starting statue (flag preset at game start), so the item is only given once
/// the player walks up to the statue. Set by the patcher (asmpatchhandler.py).
const BIRD_STATUE_STARTING_BIT: u16 = 0x8000;
/// The AP custom flag itself is 10 bits (0x3FF = no flag).
const BIRD_STATUE_CUSTOM_FLAG_MASK: u16 = 0x3FF;
/// How close the player has to be to a starting statue (horizontal distance,
/// then vertical distance) for it to count as walked up to.
const BIRD_STATUE_APPROACH_RADIUS: f32 = 250.0;
const BIRD_STATUE_APPROACH_HEIGHT: f32 = 200.0;

/// `dLytSaveMgr.save_obj_name_index` (the OBJ_SAVE actor's param2 low byte) of
/// every statue, in BIRD_STATUES order. Same mapping as
/// BIRD_STATUE_UNLOCK_FLAG_BY_SAVE_OBJ_INDEX in lyt.rs.
const BIRD_STATUE_SAVE_OBJ_INDEX: [u8; 28] = [
    28, // Sealed Grounds
    0,  // Behind the Temple
    1,  // Faron Woods Entry
    2,  // In the Woods
    3,  // Viewing Platform
    6,  // Deep Woods
    5,  // Forest Temple
    4,  // The Great Tree
    7,  // Lake Floria
    8,  // Floria Waterfall
    10, // Volcano Entrance
    11, // Volcano East
    12, // Volcano Ascent
    13, // Temple Entrance
    16, // Lanayru Mine Entry
    17, // Desert Entrance
    18, // West Desert
    21, // Desert Gorge
    22, // Temple of Time
    19, // North Desert
    20, // Stone Cache
    23, // Ancient Harbour
    24, // Skipper's Retreat
    25, // Shipyard
    26, // Pirate Stronghold
    27, // Lanayru Gorge
    14, // Inside the Volcano
    15, // Inside Fire Sanctuary
];

/// True if the player is standing next to the loaded statue actor for the
/// statue at `index` in BIRD_STATUES.
unsafe fn player_near_bird_statue(index: usize) -> bool {
    let wanted = BIRD_STATUE_SAVE_OBJ_INDEX[index] as u32;
    let player_pos = (*PLAYER_PTR).obj_base_members.base.pos;
    let mut near = false;
    actor::for_each_actor_by_type(actor::ACTORID::OBJ_SAVE, |statue| {
        let statue = statue as *mut actor::dAcOBase;
        let param2 = (*statue).members.base.param2;
        if (param2 & 0xFF) != wanted {
            return;
        }
        let pos = (*statue).members.base.pos;
        let dx = pos.x - player_pos.x;
        let dz = pos.z - player_pos.z;
        let dy = pos.y - player_pos.y;
        if dx * dx + dz * dz <= BIRD_STATUE_APPROACH_RADIUS * BIRD_STATUE_APPROACH_RADIUS
            && dy <= BIRD_STATUE_APPROACH_HEIGHT
            && dy >= -BIRD_STATUE_APPROACH_HEIGHT
        {
            near = true;
        }
    });
    near
}

/// Which surface region the current stage belongs to (same stage list the AP
/// client used to use for statue detection).
unsafe fn current_bird_statue_region() -> Option<BirdStatueRegion> {
    match &CURRENT_STAGE_NAME[..4] {
        b"F100" | b"F101" | b"F102" | b"F103" | b"F400" | b"F401" => Some(BirdStatueRegion::Faron),
        b"F200" | b"F201" | b"F210" | b"F211" | b"D201" => Some(BirdStatueRegion::Eldin),
        b"F300" | b"F301" | b"F302" => Some(BirdStatueRegion::Lanayru),
        _ => None,
    }
}

static mut BIRD_STATUE_TICK: u32 = 0;

/// Bird Statues Give Items: when a statue has been touched, give its
/// randomized item with the normal item-get animation and mark the location as
/// checked through its AP custom flag.
///
/// Does nothing unless the patcher wrote the statue tables (the "Bird Statues
/// Give Items" setting is on). Called every frame from the main loop but only
/// does real work every few frames.
pub fn handle_bird_statue_items() {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(BIRD_STATUE_MAGIC))
            != BIRD_STATUE_MAGIC_VALUE
        {
            return;
        }

        BIRD_STATUE_TICK = BIRD_STATUE_TICK.wrapping_add(1);
        // Offset from the goddess cube handler (every 10th tick) so the two never
        // try to spawn an item in the same frame.
        if BIRD_STATUE_TICK % 10 != 5 {
            return;
        }

        if ap_stage_cooldown_active() {
            return;
        }
        if &CURRENT_STAGE_NAME[..4] == b"F000" && (CURRENT_LAYER == 26 || CURRENT_LAYER == 29) {
            return;
        }
        if PLAYER_PTR.is_null() || ROOM_MGR.is_null() {
            return;
        }
        // Every surface statue lives in one of the three regions
        let region = current_bird_statue_region();

        for index in 0..BIRD_STATUES.len() {
            let raw_flag =
                core::ptr::read_volatile(core::ptr::addr_of!(BIRD_STATUE_CUSTOM_FLAGS[index]));
            let custom_flag = raw_flag & BIRD_STATUE_CUSTOM_FLAG_MASK;
            if custom_flag == BIRD_STATUE_CUSTOM_FLAG_MASK {
                continue;
            }

            let statue = &BIRD_STATUES[index];
            if Some(statue.region) != region {
                continue;
            }
            let touched = match statue.trigger {
                BirdStatueTrigger::Scene(scene, flag) => {
                    flag::check_global_sceneflag(scene, flag) != 0
                },
                BirdStatueTrigger::Story(flag) => flag::check_storyflag(flag) != 0,
            };
            if !touched {
                continue;
            }
            // A starting statue's flag is preset, so it only counts once the
            // player walks up to it (not the moment they drop into the region)
            if raw_flag & BIRD_STATUE_STARTING_BIT != 0 && !player_near_bird_statue(index) {
                continue;
            }
            // Already given (the custom flag is set once the location is checked)
            if check_ap_custom_flag(custom_flag) {
                continue;
            }

            // Wait until Link can actually receive the item, then try again
            if player_is_busy() {
                return;
            }

            let item_id =
                core::ptr::read_volatile(core::ptr::addr_of!(BIRD_STATUE_ITEM_IDS[index]));
            // Trap pseudo-items (249..=254, trap id = 254 - item id) are given as a
            // real trap actor: a Rupoor carrying the trap id.
            let item_actor = if (249..=254).contains(&item_id) {
                give_item_with_archipelago_flag_and_trap(34, custom_flag, (254 - item_id) as u8)
            } else {
                give_item_with_archipelago_flag(item_id, custom_flag)
            };
            if item_actor.is_null() {
                return;
            }
            (*item_actor).prevent_timed_despawn = 1;

            // Mark the location as checked right away, which also pre-sets
            // LAST_AP_ITEM_FLAG_ID so the item textbox shows the right item/player
            // and keeps us from spawning the item again next time.
            set_ap_custom_flag(custom_flag);

            // One statue per call so two items never spawn in the same frame
            return;
        }
    }
}

/// Unlock flag index for a Bird Statue unlock item (ids 300..=327, in the
/// same order as ALL_BIRD_STATUE_UNLOCK_ITEMS, so the flag is `id - 300`).
pub fn bird_statue_unlock_flag_index(item_id: u16) -> Option<u16> {
    match item_id {
        BIRD_STATUE_UNLOCK_FIRST_ITEM_ID..=BIRD_STATUE_UNLOCK_LAST_ITEM_ID => {
            Some(item_id - BIRD_STATUE_UNLOCK_FIRST_ITEM_ID)
        },
        _ => None,
    }
}

#[no_mangle]
// NOTE: `collected_item` is a raw item id (u16), NOT `flag::ITEMFLAGS`. Custom
// item ids (Bird Statue unlocks 300..=327, key rings, ...) are not variants of
// that enum, and a repr(u16) enum with out-of-range values is undefined
// behavior: rustc attaches a valid-range to it, so the optimizer can delete
// the `300..=325` branch below and the unlock flag is never set.
pub extern "C" fn after_item_collection_hook(collected_item: u16) -> u16 {
    unsafe {
        fix::fix_ammo_counts(collected_item);
        check_and_open_trial_gates(collected_item);
        if collected_item == flag::ITEMFLAGS::LOFTWING as u16 {
            flag::set_storyflag(27);
        }

        // Bird Statue unlock items set their own unlock flag. The statue landing
        // map reads these flags when "Bird Statues Need to be Unlocked" is on.
        if let Some(flag_index) = bird_statue_unlock_flag_index(collected_item) {
            flag::set_global_sceneflag(BIRD_STATUE_UNLOCK_SCENE_INDEX, flag_index);
        }

        // Replaced code
        asm!("mov w8, {0:w}", in(reg) (collected_item.wrapping_sub(2)));

        return collected_item;
    }
}

#[no_mangle]
pub extern "C" fn resolve_progressive_item_models(
    mut model_name: *const c_char,
    item_id: u16,
    arc_or_model: u8,
) -> *const c_char {
    unsafe {
        // Deal with unique archive names
        if arc_or_model == 1 {
            model_name = match item_id {
                15 => c"Demo11_01".as_ptr(),
                21 | 219 => c"GetBirdStatue".as_ptr(),
                300..=327 => c"SaveObjectA".as_ptr(),
                214 => c"Onp".as_ptr(),
                215 => c"DesertRobot".as_ptr(),
                216 => {
                    match RANDOMIZER_SETTINGS.archipelago_item_model {
                        0 => c"GetKobunALetter".as_ptr(),
                        2 => c"ArchipelagoItem2".as_ptr(),
                        _ => c"ArchipelagoItem".as_ptr(),
                    }
                },
                217 => c"GetRupee".as_ptr(),
                218 => c"GetSozaiC".as_ptr(),
                220..=226 => c"KeyRing".as_ptr(),
                227 => c"SkeletonKey".as_ptr(),
                _ => model_name,
            };

            if item_id == 112 {
                if flag::check_itemflag(flag::ITEMFLAGS::ADVENTURE_POUCH) == 0 {
                    model_name = c"GetPouchA".as_ptr();
                } else {
                    model_name = c"GetPouchB".as_ptr();
                }
            }
        // Deal with unique model names
        } else if arc_or_model == 2 {
            model_name = match item_id {
                15 => c"GetStole".as_ptr(),
                21 | 219 => c"GetBirdStatue".as_ptr(),
                // The Bird Statue unlock items use the statue's own model
                // (SaveObjectA is already in ObjectPack).
                300..=327 => c"SaveObjectA".as_ptr(),
                // Randomly pick which of the two tadtone models is used for fun :p
                214 if (s_rng & 1) == 0 => c"OnpA".as_ptr(),
                214 => c"OnpB".as_ptr(),
                215 => c"DesertRobot".as_ptr(),
                216 => {
                    match RANDOMIZER_SETTINGS.archipelago_item_model {
                        0 => c"GetKobunALetter".as_ptr(),
                        // Model name inside the BRRES is always "ArchipelagoItem"
                        // regardless of which arc (ArchipelagoItem or ArchipelagoItem2)
                        _ => c"ArchipelagoItem".as_ptr(),
                    }
                },
                217 => c"GetRupee".as_ptr(),
                218 => c"GetSozaiC".as_ptr(),
                220..=226 => c"KeyRing".as_ptr(),
                227 => c"SkeletonKey".as_ptr(),
                _ => model_name,
            };

            if item_id == 112 {
                if flag::check_itemflag(flag::ITEMFLAGS::ADVENTURE_POUCH) == 0 {
                    model_name = c"GetPorchA".as_ptr();
                } else {
                    model_name = c"GetPorchB".as_ptr();
                }
            }
        }

        match item_id {
            // Progressive Sword — always use Practice Sword model.
            // Also handle individual sword tier IDs (9, 11-14) that
            // determineFinalItemid may resolve to — these have oarc=null
            // in items.yaml so their game-table arc names may not exist
            // in Object/NX.  Using GetSwordA (which IS in Object/NX)
            // ensures a valid model is always available.
            10 | 9 | 11 | 12 | 13 | 14 => {
                return c"GetSwordA".as_ptr();
            },
            // Progressive Bow + individual tiers
            19 | 90 | 91 => {
                if flag::check_itemflag(flag::ITEMFLAGS::BOW) == 0 {
                    return c"GetBowA".as_ptr();
                }
                if flag::check_itemflag(flag::ITEMFLAGS::IRON_BOW) == 0 {
                    return c"GetBowB".as_ptr();
                }
                return c"GetBowC".as_ptr();
            },
            // Progressive Slingshot + Scattershot
            52 | 105 => {
                if flag::check_itemflag(flag::ITEMFLAGS::SLINGSHOT) == 0 {
                    return c"GetPachinkoA".as_ptr();
                }
                return c"GetPachinkoB".as_ptr();
            },
            // Progressive Beetle + individual tiers
            53 | 75 | 76 | 77 => {
                if flag::check_itemflag(flag::ITEMFLAGS::BEETLE) == 0 {
                    return c"GetBeetleA".as_ptr();
                }
                if flag::check_itemflag(flag::ITEMFLAGS::HOOK_BEETLE) == 0 {
                    return c"GetBeetleB".as_ptr();
                }
                if flag::check_itemflag(flag::ITEMFLAGS::QUICK_BEETLE) == 0 {
                    return c"GetBeetleC".as_ptr();
                }
                return c"GetBeetleD".as_ptr();
            },
            // Progressive Mitts + Mogma Mitts
            56 | 99 => {
                if flag::check_itemflag(flag::ITEMFLAGS::DIGGING_MITTS) == 0 {
                    return c"GetMoleGloveA".as_ptr();
                }
                return c"GetMoleGloveB".as_ptr();
            },
            // Progressive Bug Net + Big Bug Net
            71 | 140 => {
                if flag::check_itemflag(flag::ITEMFLAGS::BUG_NET) == 0 {
                    return c"GetNetA".as_ptr();
                }
                return c"GetNetB".as_ptr();
            },
            // Progressive Wallet + individual tiers
            108 | 109 | 110 | 111 => {
                if flag::check_itemflag(flag::ITEMFLAGS::MEDIUM_WALLET) == 0 {
                    return c"GetPurseB".as_ptr();
                }
                if flag::check_itemflag(flag::ITEMFLAGS::BIG_WALLET) == 0 {
                    return c"GetPurseC".as_ptr();
                }
                if flag::check_itemflag(flag::ITEMFLAGS::GIANT_WALLET) == 0 {
                    return c"GetPurseD".as_ptr();
                }
                return c"GetPurseE".as_ptr();
            },
            220..=226 => {
                // OARC name is "KeyRing" (matches KeyRing.arc), but the MDL0
                // model stored inside that BRRES is named "GetKeySmallNormal"
                // (same as the vanilla small key), not "KeyRing". Only the
                // arc_or_model==1 (oarc name) lookup should get "KeyRing";
                // the arc_or_model==2 (model name) lookup needs the real
                // internal model name or the engine can't find it inside
                // 3DModels(NW4R) and falls back incorrectly.
                if arc_or_model == 1 {
                    return c"KeyRing".as_ptr();
                }
                return c"GetKeySmallNormal".as_ptr();
            },
            227 => {
                // Same situation as KeyRing above: OARC is "SkeletonKey"
                // (matches SkeletonKey.arc), but the MDL0 inside it is also
                // named "GetKeySmallNormal", not "SkeletonKey".
                if arc_or_model == 1 {
                    return c"SkeletonKey".as_ptr();
                }
                return c"GetKeySmallNormal".as_ptr();
            },
            _ => {
                return model_name;
            },
        }
    }
}

// Helper function to get fallback models for items without defined models.
// Returns an ObjectPack archive name that is guaranteed to be loaded in every
// stage.  Used as the last-resort fallback when the item's real OARC is not
// available.  We intentionally use only GetRupee here because it is the one
// archive that is unconditionally present in ObjectPack across all stages.
// Attempting to use other archive names (even ones that "should" be in
// ObjectPack) risks a null model pointer if the game's internal naming
// doesn't match our assumption.
fn get_fallback_model_for_item(_item_id: u16) -> *const c_char {
    c"GetRupee".as_ptr()
}

// Set to true before spawning AP-delivered item actors so other code
// can detect items originating from the Archipelago buffer.
static mut AP_FORCE_FALLBACK_MODEL: bool = false;

// Set by hook #46 when it falls back to GetRupee brres data.
// Checked by hook #47 to also return "GetRupee" model name.
static mut AP_HOOK46_USED_FALLBACK: bool = false;

#[no_mangle]
pub extern "C" fn get_arc_model_from_item(
    arc_table: *mut c_void,
    arc_name: *const c_char,
    item_id: u16,
) -> *mut c_void {
    unsafe {
        AP_HOOK46_USED_FALLBACK = false;

        // Safety: arc_table can be null/uninitialized during very early boot
        // (same underlying issue as the stage-bzs arc table being unready at
        // title screen). Calling dRawArcTable_c__getDataFromOarc with an
        // invalid arc_table crashes deep inside the game's arc lookup code
        // (observed as a null-pointer strlen crash). Bail out to a null
        // result so callers fall back gracefully instead of crashing.
        if arc_table.is_null() {
            return core::ptr::null_mut();
        }

        // Resolve the arc name through progressive item logic. arc_name may
        // itself be null here (the vanilla item table has no oarc entry for
        // this item_id yet during early boot); resolve_progressive_item_models
        // only overrides specific item_ids and otherwise returns its input
        // unchanged, so a null arc_name can flow straight through.
        let resolved_model_name = resolve_progressive_item_models(arc_name, item_id, 1);

        // If resolution returned null, use GetRupee fallback. This also
        // catches the case where arc_name was null and no override applied.
        if resolved_model_name.is_null() {
            AP_HOOK46_USED_FALLBACK = true;
            let fallback_model = get_fallback_model_for_item(item_id);
            return dRawArcTable_c__getDataFromOarc(
                arc_table,
                fallback_model,
                c"g3d/model.brres".as_ptr(),
            );
        }

        // All item OARCs are injected into every room's ARCN layer 0
        // at build time, so they load synchronously during stage transitions.
        // This lookup should always succeed.
        let result = dRawArcTable_c__getDataFromOarc(
            arc_table,
            resolved_model_name,
            c"g3d/model.brres".as_ptr(),
        );
        if !result.is_null() {
            return result;
        }

        // Fallback to GetRupee if the OARC wasn't found (shouldn't happen
        // with ARCN injection, but provides a safety net).
        AP_HOOK46_USED_FALLBACK = true;
        let fallback_model = get_fallback_model_for_item(item_id);
        dRawArcTable_c__getDataFromOarc(arc_table, fallback_model, c"g3d/model.brres".as_ptr())
    }
}

#[no_mangle]
pub extern "C" fn get_item_model_name_ptr(
    model_name: *const c_char,
    item_id: u16,
) -> *const c_char {
    unsafe {
        // If hook #46 fell back to GetRupee brres data, the model name MUST
        // also be "GetRupee" — otherwise the game tries to find e.g.
        // "GetSwordA" inside GetRupee's brres, which fails silently and
        // the item actor becomes invisible.
        if AP_HOOK46_USED_FALLBACK {
            AP_HOOK46_USED_FALLBACK = false;

            // Replaced code still needs to execute
            asm!("mov x1, {0:x}", in(reg) item_id);
            asm!("cmp x1, #0x1C");

            return c"GetRupee".as_ptr();
        }

        // Resolve progressive model names.  We pass model_name even if null —
        // for individual progressive tiers (e.g., id=13 Master Sword) the game's
        // item table has model=null, but resolve_progressive_item_models returns
        // the correct model name (e.g., "GetSwordA") via its match arms.
        let resolved_model_name = resolve_progressive_item_models(model_name, item_id, 2);

        // Replaced code still needs to execute
        asm!("mov x1, {0:x}", in(reg) item_id);
        asm!("cmp x1, #0x1C");

        // If still null after resolution, use fallback. This is the primary
        // guard against passing a null c_char* back to the game's string
        // lookup code (observed to crash inside a null-pointer strlen call).
        if resolved_model_name.is_null() {
            return get_fallback_model_for_item(item_id);
        }

        return resolved_model_name;
    }
}

// Applys a fixed value for the scale of a model in dAcItem::update
#[no_mangle]
pub extern "C" fn change_model_scale(item_actor: *mut dAcItem, world_matrix: *mut math::Matrix) {
    unsafe {
        let mut scale = match (*item_actor).final_determined_itemid {
            214 => 0.5f32, // Tadtone
            215 => 0.3f32, // Scrapper
            // Bird Statue Unlock items: the SaveObjectA statue model is far
            // bigger than a normal item model, so scale it way down.
            300..=327 => BIRD_STATUE_ITEM_MODEL_SCALE,
            _ => 1.0f32,
        };

        (*item_actor).base.members.base.scale.x *= scale;
        (*item_actor).base.members.base.scale.y *= scale;
        (*item_actor).base.members.base.scale.z *= scale;

        // Change Tadtone height during item get
        if (*item_actor).itemid == 214 {
            let current_player_action = (*PLAYER_PTR).current_action;

            if current_player_action == player::PLAYER_ACTIONS::ITEM_GET {
                (*world_matrix).yw += -20.0;
            }
        }

        // Change Bird Statue Unlock item height during item get
        if ((*item_actor).itemid >= BIRD_STATUE_UNLOCK_FIRST_ITEM_ID
            && (*item_actor).itemid <= BIRD_STATUE_UNLOCK_LAST_ITEM_ID)
        {
            let current_player_action = (*PLAYER_PTR).current_action;

            if current_player_action == player::PLAYER_ACTIONS::ITEM_GET {
                (*world_matrix).yw += -45.0;
            }
        }

        // Replaced code
        // Safety check: skip if item_model_ptr is null (model failed to load)
        if !(*item_actor).item_model_ptr.is_null() {
            ((*(*(*item_actor).item_model_ptr).vtable).set_local_matrix)(
                (*item_actor).item_model_ptr,
                world_matrix,
            );
        }
    }
}

// This specifically happens after item scaling stuff has been determined so
// there isn't weird inconsistencies between items that have textboxes and
// those that don't
#[no_mangle]
pub extern "C" fn force_traps_to_have_textboxes(item_actor: *mut dAcItem) {
    unsafe {
        let current_item = (*item_actor).base.basebase.members.param1 & 0x1FF;

        // If the item isn't a trap and it's a minor item, don't force a textbox.
        // Also exclude stamina fruit and tears (42-47) — bit 9 must stay SET for these
        // so the game uses the vanilla vessel-fill path (tears) or no-textbox path
        // (stamina/light fruit) instead of the AP-patched-item event path.
        if ((*item_actor).base.members.base.param2 >> 4) & 0xF != 0xF
            && !matches!(current_item, 42..=47)
        {
            (*item_actor).base.basebase.members.param1 &= !0x200u32;
        }
    }
}

#[no_mangle]
pub extern "C" fn get_custom_freestanding_item_scale() -> f32 {
    // dAcItem->freestandingModelScale gets bound to different functions depending
    // on the itemid during dAcItem::init. The function for "small" items gets
    // patched to call this function.
    //
    // However, these functions literally just return a float. They don't have any
    // references to the item actor they are being used for. Through some
    // Ghidra wizardry, it is know that the item actor of interest is stored
    // either in x19 or x20. So, this function first assumes that x19 is correct.
    // It checks for the actorid field to verify that x19 holds an item actor.
    // If this check fails, the item actor must be in x20 so that gets used
    // instead.
    //
    // After all this, the item id can then be used to return unique freestanding
    // item scales for each item. That this works at all is ridiculous...
    unsafe {
        let mut actorid: u16;
        asm!("ldrh {0:w}, [x19, #0x10]", out(reg) actorid);

        let item_actor: *mut dAcItem;
        if actorid == 641 {
            asm!("mov {0:x}, x19", out(reg) item_actor);
        } else {
            asm!("mov {0:x}, x20", out(reg) item_actor);
        }

        // Just to be extra safe
        if item_actor.is_null() {
            return 1.0;
        }

        return match (*item_actor).final_determined_itemid {
            40 => 1.5, // 5 Bombs
            // Tumbleweed, Ancient Flower, Dusk Relic, Blue Bird Feather, Goddess Plume
            60 | 163 | 166 | 168 | 174 | 176 => 2.0,
            _ => 1.0,
        };
    }
}

#[no_mangle]
pub extern "C" fn get_silent_realm_item_glow_color(item_id: u32) -> u32 {
    unsafe {
        // Only proceed if in a silent realm and we're not currently in the process of
        // receiving the spirit vessel or the trial reward
        let current_action = (*PLAYER_PTR).current_action;
        if CURRENT_STAGE_NAME[0] == b'S'
            && current_action != player::PLAYER_ACTIONS::RECEIVE_GODDESS_FRUIT
            && current_action != player::PLAYER_ACTIONS::SPIRIT_VESSEL_CHEST_EXIT
        {
            // Return the proper tear subtype depending on the passed in item
            match item_id {
                // Item is a tear, return expected subtype
                43..=46 => return ((CURRENT_STAGE_NAME[1] as u32) + 3) & 3,

                // Item is stamina fruit | light fruit, return 4 for no glow
                42 | 47 => return 4,

                // For all other cases, return the subtype for the opposite color from the expected
                // one for this realm
                _ => return ((CURRENT_STAGE_NAME[1] as u32) + 1) & 3,
            }
        }
    }
    return 4;
}

#[no_mangle]
pub extern "C" fn give_tadtone_random_item(tadtone_actor: *const actor::dAcOClef) {
    unsafe {
        // Item id: rot.z (a full 16 bits; the patcher writes the whole 9-bit id).
        let itemid: u16 = ((*tadtone_actor).base.members.base.rot.z as u16) & 0x1FF;
        let tadtone_group_index: u8 =
            ((((*tadtone_actor).base.basebase.members.param1 >> 3) & 0x1F) - 1) as u8;

        // Read Archipelago custom_flag from Clef actor's params2 bits 8-17 (10 bits)
        // and set NEXT_CUSTOM_FLAG so spawned_actor_traps() propagates it
        // to the spawned item actor's params2
        let custom_flag = ((*tadtone_actor).base.members.base.param2 >> 8) & 0x3FF;
        if custom_flag != 0x3FF {
            NEXT_CUSTOM_FLAG = custom_flag as u16;
            NEXT_CUSTOM_FLAG_PENDING = 1;
        }

        give_item_with_sceneflag(itemid, TADTONE_SCENEFLAGS[tadtone_group_index as usize]);
    }
}

#[no_mangle]
pub extern "C" fn spawn_tree_of_life_item() -> *mut dAcItem {
    let tree_actor: *mut actor::dAcOBase;

    unsafe {
        // Safety check: Don't try to spawn item if ROOM_MGR is not initialized
        if ROOM_MGR.is_null() {
            return core::ptr::null_mut();
        }

        asm!("mov {0:x}, x19", out(reg) tree_actor);

        let tree_param1 = (*tree_actor).basebase.members.param1;

        // Adjust item spawn height so it's not stuck in a tree branch ^^'
        (*ACTOR_PARAM_POS).y -= 80.0;

        NUMBER_OF_ITEMS = 0;
        ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;

        let item_actor: *mut dAcItem = actor::spawn_actor(
            actor::ACTORID::ITEM,
            (*ROOM_MGR).roomid.into(),
            // Item id: params1 bits 23-31 (9 bits).
            0xFF9C0200 | (52 << 10) | (tree_param1 >> 23),
            ACTOR_PARAM_POS,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            // The tree actor already has param2 setup correctly.
            (*tree_actor).members.base.param2,
        ) as *mut dAcItem;

        ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;
        NUMBER_OF_ITEMS = 0;

        return item_actor;
    }
}

#[no_mangle]
pub extern "C" fn setup_gossip_stone_item_params(
    roomid: u32,
    mut param1: u32,
    actor_pos: *mut math::Vec3f,
    actor_rot: *mut math::Vec3s, // unused, redefined later
    mut param2: u32,
    hrphint_actor: *mut actor::dAcOBase,
) -> *mut dAcItem {
    unsafe {
        let sceneflag: u32 = (*hrphint_actor).basebase.members.param1 & 0xFF;
        let trapid: u32 = (*hrphint_actor).members.base.param2 & 0xF;
        // Item id: params2 bits 4-11 + bit 22 (9th bit).
        let itemid: u32 = item_id_9bit(
            ((*hrphint_actor).members.base.param2 >> 4) & 0xFF,
            (*hrphint_actor).members.base.param2 >> 22,
        ) as u32;
        // Bits 12-21 hold a 10-bit AP custom flag
        // (flag[0-6]|scene_sel[7-8]|flag_space[9]) or the sentinel 0x3FF
        // meaning no AP flag (use vanilla sceneflag).
        let raw_flag: u32 = ((*hrphint_actor).members.base.param2 >> 12) & 0x3FF;

        if raw_flag != 0x3FF {
            // AP mode: build param1 with 0xFF in bits 10-17 (required by
            // check_and_modify_item_actor) and encode the custom flag into param2.
            let flag_num = (raw_flag & 0x7F) as u32;
            let scene_sel = ((raw_flag >> 7) & 0x3) as u32;
            let flag_space = ((raw_flag >> 9) & 0x1) as u32;
            param1 = (itemid as u32) | (0xFFu32 << 10) | 0x580000;
            param2 = (flag_num << 8) | (scene_sel << 15) | (flag_space << 17) | (trapid << 4);
        } else {
            // Vanilla mode: use the vanilla local sceneflag from param1.
            param1 = 0x180000u32 | (sceneflag << 10) | itemid;
            param2 &= 0xFFFFFF0F;
            param2 |= trapid << 4;
        }

        // Redefine actor_rot
        // Can't use the vanilla rot on the stack as, unfathomably, this causes the
        // item not to spawn at all
        let mut actor_rot = (*hrphint_actor).members.base.rot;
        let actor_rot_ptr = &mut actor_rot as *mut math::Vec3s;

        let item_actor: *mut dAcItem = actor::spawn_actor(
            actor::ACTORID::ITEM,
            roomid,
            param1,
            actor_pos,
            actor_rot_ptr,
            core::ptr::null_mut(),
            param2,
        ) as *mut dAcItem;

        if item_actor.is_null() {
            return item_actor;
        }

        (*item_actor).prevent_timed_despawn = 1;

        return item_actor;
    }
}

// Archipelago item receiving system
// Buffer structure: 1024 slots, 4 bytes each
// Byte 0: Item ID (0 = empty slot)
// Byte 1: Flags (0x01 = show animation, 0x02 = play jingle)
// Bytes 2-3: Reserved
pub const ARCHIPELAGO_BUFFER_SIZE: usize = 1024;

#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct ArchipelagoItemSlot {
    /// Low byte of the item id. A slot is pending when this is non-zero, so
    /// ids whose low byte is 0 (256, 512) can't be delivered.
    pub item_id:    u8,
    pub flags:      u8,
    /// Must stay untouched: the Python client's buffer access test writes
    /// here.
    pub _reserved:  u8,
    /// High byte of the item id (the item actor's id field is 9 bits wide).
    pub item_id_hi: u8,
}
assert_eq_size!([u8; 4], ArchipelagoItemSlot);

const fn build_archipelago_item_buffer() -> [ArchipelagoItemSlot; ARCHIPELAGO_BUFFER_SIZE] {
    let mut buffer = [ArchipelagoItemSlot {
        item_id:    0,
        flags:      0,
        _reserved:  0,
        item_id_hi: 0,
    }; ARCHIPELAGO_BUFFER_SIZE];

    // Slot 0 is never used as a real item slot (loops below start at index 1).
    // This used to double as a magic signature for an external per-buffer
    // scan; that scan no longer happens (see ipc.rs — the whole IPC surface
    // is now found via ONE scan for AP_IPC_ROOT.magic), but the sentinel
    // value is left in place since it's harmless and avoids touching this
    // const-eval'd buffer any further than necessary.
    buffer[0] = ArchipelagoItemSlot {
        item_id:    0x41,
        flags:      0x50,
        _reserved:  0x00,
        item_id_hi: 0x01,
    };

    buffer
}

// Initial value for the item queue. The live instance of this buffer now
// lives at AP_IPC_ROOT.item_buffer (see ipc.rs) instead of a standalone
// static, so the external client only needs ONE scan (for AP_IPC_ROOT's
// magic) to find every mailbox, this one included.
pub const EMPTY_ARCHIPELAGO_ITEM_BUFFER: [ArchipelagoItemSlot; ARCHIPELAGO_BUFFER_SIZE] =
    build_archipelago_item_buffer();

#[inline(always)]
fn should_force_itemflag_for_buffer_item(item_id: u32) -> bool {
    // Only force itemflags for progressive tiers that are known to suffer
    // from resolve races when delivered through the AP buffer.
    matches!(
        item_id,
        // Progressive Sword
        9 | 10 | 11 | 12 | 13 | 14 |
        // Progressive Bow is intentionally NOT forced here: the client already
        // resolved the exact tier (19 -> 90 -> 91), and setting the itemflag at
        // spawn time made the game's own get-time tiering see the flag and bump
        // the first Bow to the Iron Bow (model was right, item/text were not).
        // Progressive Slingshot
        52 | 105 |
        // Progressive Beetle
        53 | 75 | 76 | 77 |
        // Progressive Mitts
        56 | 99 |
        // Progressive Bug Net
        71 | 140 |
        // Progressive Wallet
        108 | 109 | 110 | 111 |
        // Progressive Pouch / pouch expansion
        112 | 113 |
        // Loftwing
        219
    )
}

// Player actions during which we must NOT deliver an Archipelago item.
// Values match BUSY_PLAYER_ACTIONS in ItemSystemIntegration.py.
const BUSY_ACTIONS: [player::PLAYER_ACTIONS; 46] = [
    player::PLAYER_ACTIONS::DIVE_SKY,                    // 0x12
    player::PLAYER_ACTIONS::FREE_FALL,                   // 0x13
    player::PLAYER_ACTIONS::FALLING,                     // 0x14
    player::PLAYER_ACTIONS::VINES_USING_CLAWS,           // 0x26
    player::PLAYER_ACTIONS::PICK_UP,                     // 0x40
    player::PLAYER_ACTIONS::THROWING,                    // 0x41
    player::PLAYER_ACTIONS::HOLDING,                     // 0x43
    player::PLAYER_ACTIONS::USE_BOW,                     // 0x45
    player::PLAYER_ACTIONS::USE_SLINGSHOT,               // 0x46
    player::PLAYER_ACTIONS::DIE,                         // 0x4A
    player::PLAYER_ACTIONS::REVIVE,                      // 0x4B
    player::PLAYER_ACTIONS::INTERACT,                    // 0x58
    player::PLAYER_ACTIONS::USE_CLAWSHOTS,               // 0x59
    player::PLAYER_ACTIONS::BEING_PULLED_BY_CLAWS,       // 0x5A
    player::PLAYER_ACTIONS::HANG_FROM_PEAHAT,            // 0x5B
    player::PLAYER_ACTIONS::HANG_FROM_PEAHAT_USE_CLAWS_, // 0x5C
    player::PLAYER_ACTIONS::HANG_FROM_TARGET,            // 0x5D
    player::PLAYER_ACTIONS::HANG_FROM_TARGET_USE_CLAWS_, // 0x5E
    player::PLAYER_ACTIONS::USE_BEETLE,                  // 0x5F
    player::PLAYER_ACTIONS::FINAL_BLOW,                  // 0x60
    player::PLAYER_ACTIONS::FINAL_BLOW_FINISH,           // 0x61
    player::PLAYER_ACTIONS::USE_BELLOWS,                 // 0x69
    player::PLAYER_ACTIONS::USING_DOOR,                  // 0x6E
    player::PLAYER_ACTIONS::USE_DDOOR,                   // 0x6F
    player::PLAYER_ACTIONS::ZEV_EVENT_MAYBE,             // 0x77
    player::PLAYER_ACTIONS::ITEM_GET,                    // 0x78
    player::PLAYER_ACTIONS::RELATED_TO_NEW_SWORD_IN_CS_, // 0x7B
    player::PLAYER_ACTIONS::OPEN_CHEST,                  // 0x7D
    player::PLAYER_ACTIONS::SWORD_IN_DIAL,               // 0x86
    player::PLAYER_ACTIONS::ENTER_MINECART,              // 0x87
    player::PLAYER_ACTIONS::LEAVE_MINECART,              // 0x88
    player::PLAYER_ACTIONS::IN_TRUCK_MINECART,           // 0x89
    player::PLAYER_ACTIONS::ON_BIRD,                     // 0x8A
    player::PLAYER_ACTIONS::BIRD_REACH_FOR_STATUETTE,    // 0x8B
    player::PLAYER_ACTIONS::USE_WHIP,                    // 0x8D
    player::PLAYER_ACTIONS::WHIP_LOCKED,                 // 0x8E
    player::PLAYER_ACTIONS::RECEIVE_GODDESS_FRUIT,       // 0x91
    player::PLAYER_ACTIONS::SLEEPING,                    // 0x93
    player::PLAYER_ACTIONS::USE_BUGNET_CATCH,            // 0x94
    player::PLAYER_ACTIONS::IN_GROOSENATOR,              // 0x95
    player::PLAYER_ACTIONS::LAUNCH_FROM_GROOSENATOR,     // 0x96
    player::PLAYER_ACTIONS::IN_BOAT,                     // 0x99
    player::PLAYER_ACTIONS::PLACE_TABLET,                // 0xAF
    player::PLAYER_ACTIONS::ENTER_GODDESS_WALL,          // 0xB4
    player::PLAYER_ACTIONS::EXIT_GODDESS_WALL,           // 0xB6
    player::PLAYER_ACTIONS::SPIRIT_VESSEL_CHEST_EXIT,    // 0xB7
];

// Player held-item states during which we must NOT deliver an Archipelago
// item. Values match BUSY_ITEM_USED in ItemSystemIntegration.py.
const BUSY_ITEM_USED: [player::ITEM_BEING_USED; 13] = [
    player::ITEM_BEING_USED::BOMB_BAG,           // 0x0
    player::ITEM_BEING_USED::BOW,                // 0x1
    player::ITEM_BEING_USED::CLAWSHOTS,          // 0x2
    player::ITEM_BEING_USED::BEETLE,             // 0x3
    player::ITEM_BEING_USED::SLINGSHOT,          // 0x4
    player::ITEM_BEING_USED::GUST_BELLOWS,       // 0x5
    player::ITEM_BEING_USED::WHIP,               // 0x6
    player::ITEM_BEING_USED::MITTS,              // 0x7
    player::ITEM_BEING_USED::BUG_NET,            // 0x8
    player::ITEM_BEING_USED::HARP,               // 0x9
    player::ITEM_BEING_USED::POTION,             // 0xC
    player::ITEM_BEING_USED::WATER_DRAGON_SCALE, // 0x12
    player::ITEM_BEING_USED::GUIDE_PT_PM,        // 0x13
];

/// Returns true if the player is currently in a "busy" action and must not
/// receive an Archipelago item right now.
#[inline]
fn player_is_busy() -> bool {
    unsafe {
        if PLAYER_PTR.is_null() {
            return true; // No player yet — treat as busy
        }

        let action = core::ptr::read_volatile(core::ptr::addr_of!((*PLAYER_PTR).current_action));
        for &busy in &BUSY_ACTIONS {
            if action == busy {
                return true;
            }
        }

        let item_being_used =
            core::ptr::read_volatile(core::ptr::addr_of!((*PLAYER_PTR).item_being_used));
        for &busy in &BUSY_ITEM_USED {
            if item_being_used == busy {
                return true;
            }
        }

        false
    }
}

// ── Stage-transition cooldown ──────────────────────────────────────────
//
// When the game loads a new stage, there is a window (several hundred
// milliseconds) during which the room/actor/heap infrastructure is not
// fully initialised.  If we try to spawn an item actor during that
// window the spawn silently fails or produces a broken actor — the
// buffer slot gets consumed but the player never sees the item.
//
// We detect stage changes by comparing CURRENT_STAGE_NAME to a cached
// copy and impose a cooldown of STAGE_COOLDOWN_FRAMES (~1–2 s at
// 30/60 fps) before processing any buffer items.  This gives the
// engine enough time to finish loading rooms, OARCs and heaps.

/// Frames to wait after a stage transition before delivering items.
const STAGE_COOLDOWN_FRAMES: u32 = 90;

/// Maximum frames a single buffer slot will be retried before giving up
/// and clearing it (the Python direct-flag fallback ensures inventory
/// correctness regardless).
const MAX_RETRY_FRAMES: u32 = 300;

static mut AP_LAST_STAGE: [u8; 8] = [0u8; 8];
static mut AP_STAGE_COOLDOWN: u32 = 0;
static mut AP_RECEIVED_ITEMS_THIS_BATCH: u32 = 0;

const AP_RECEIVE_BATCH_LIMIT: u32 = 50;

// Reload / warp handling.
//
// `entrance::reload_current_stage()` (Left Stick + R + Y) and
// `warp_to_stage()` call `reset_ap_item_receive_batch()` at the moment the
// reload is TRIGGERED. This resets the 50-item batch so delivery resumes after
// a reload, and it ALSO starts a cooldown. Without the cooldown, the very next
// frame the buffer loop could spawn item actors into the old scene while it is
// fading out / being torn down (a same-stage reload doesn't change
// CURRENT_STAGE_NAME, so the stage-change cooldown below never applied). That
// was the crash on "stage stalled at 50 items, then reload".
const AP_RELOAD_COOLDOWN_FRAMES: u32 = 150;

#[no_mangle]
pub extern "C" fn reset_ap_item_receive_batch() {
    unsafe {
        AP_RECEIVED_ITEMS_THIS_BATCH = 0;
        AP_STAGE_COOLDOWN = AP_RELOAD_COOLDOWN_FRAMES;
    }
}

/// Per-slot retry counters — one for each buffer slot (excluding slot 0
/// which holds the magic signature).
static mut AP_SLOT_RETRIES: [u32; ARCHIPELAGO_BUFFER_SIZE] = [0u32; ARCHIPELAGO_BUFFER_SIZE];

/// `ArchipelagoItemSlot.flags` bit 0: deliver this item even if the loaded
/// save's seed doesn't match the patch (client sets it for `!getitem` items).
pub const AP_SLOT_FLAG_FORCE: u8 = 1;

/// Returns true if we are still in the post-stage-transition cooldown
/// and should NOT process buffer items this frame.
#[inline]
fn ap_stage_cooldown_active() -> bool {
    unsafe {
        // Detect stage change.
        let cur = core::ptr::read_volatile(core::ptr::addr_of!(CURRENT_STAGE_NAME));
        if cur != AP_LAST_STAGE {
            AP_LAST_STAGE = cur;
            AP_STAGE_COOLDOWN = STAGE_COOLDOWN_FRAMES;
            AP_RECEIVED_ITEMS_THIS_BATCH = 0;
        }

        if AP_STAGE_COOLDOWN > 0 {
            AP_STAGE_COOLDOWN -= 1;
            return true;
        }
        false
    }
}

/// Progressive Bow tier resolution. The client always sends the marker id 19;
/// the game picks the tier from the itemflags it really has (19 -> 90 -> 91),
/// so a fresh save, a restart or `!getitem` copies never disagree with the
/// received-items history. BOW_RECENT_FRAMES covers a second bow delivered
/// before the first one's pickup has set its flag.
static mut BOW_LAST_TIER: u16 = 0;
static mut BOW_RECENT_FRAMES: u32 = 0;

/// The bow actor the buffer handler spawned for AP, and the tier it was
/// spawned as. The pickup (handle_custom_item_get) gives this tier instead of
/// whatever the game re-tiered the actor to from the item flags.
static mut AP_BOW_ACTOR: *mut dAcItem = core::ptr::null_mut();
static mut AP_BOW_TIER: u16 = 0;

/// Set at a bow spawn. While it's armed and the bow actor is still waiting,
/// flag 90 turning on (with 19 owned) gets cleared once, so the pickup gives
/// the tier the client asked for. This is the fix that made the first Bow work
/// in commit 8129cfc; it was removed by mistake with the debug logging in
/// a0c5bad.
static mut BOW_WATCH_FRAMES: u32 = 0;
static mut BOW_TEST_ARMED: bool = false;

/// Textbox storyflags for Bow / Iron Bow / Sacred Bow (see the bow table in
/// the client's bow_storyflags.rs).
const BOW_TEXTBOX_STORYFLAGS: [u16; 3] = [957, 945, 946];

/// Sets the textbox storyflag for the bow tier being given and clears the
/// other two, so the pickup text matches the item. Must run before the item
/// actor is spawned, because the pickup event reads these flags as it starts.
unsafe fn set_bow_textbox_storyflag(keep: u16) {
    for sf in BOW_TEXTBOX_STORYFLAGS {
        if sf == keep {
            flag::set_storyflag(sf);
        } else {
            flag::unset_storyflag(sf);
        }
    }
}

unsafe fn resolve_progressive_bow_tier() -> u16 {
    let mut tier: u16 = if flag::check_itemflag_raw(19) == 0 {
        19
    } else if flag::check_itemflag_raw(90) == 0 {
        90
    } else {
        91
    };
    if BOW_RECENT_FRAMES > 0 && tier <= BOW_LAST_TIER && BOW_LAST_TIER < 91 {
        tier = if BOW_LAST_TIER == 19 { 90 } else { 91 };
    }
    tier
}

#[no_mangle]
pub extern "C" fn archipelago_check_item_buffer() {
    unsafe {
        if BOW_RECENT_FRAMES > 0 {
            BOW_RECENT_FRAMES -= 1;
        }

        if BOW_WATCH_FRAMES > 0 {
            BOW_WATCH_FRAMES -= 1;
            // Something sets 945 a moment after the spawn, before the pickup, and
            // the pickup reads whichever flag is set. So while this bow's actor is
            // still waiting, re-apply the exclusive set for its tier every frame.
            if !AP_BOW_ACTOR.is_null() {
                let keep = match AP_BOW_TIER {
                    90 => 945,
                    91 => 946,
                    _ => 957,
                };
                set_bow_textbox_storyflag(keep);
            }
            if BOW_TEST_ARMED
                && flag::check_itemflag_raw(19) == 1
                && flag::check_itemflag_raw(90) == 1
            {
                BOW_TEST_ARMED = false;
                flag::unset_itemflag_raw(90);
                flag::unset_itemflag_raw(91);
                flag::commit_itemflags();
            }
        }

        // Items from another seed's save may only be delivered when the client
        // marks the slot AP_SLOT_FLAG_FORCE (used for `!getitem` test items).
        let seed_ok = crate::savefile::save_seed_matches();

        // Wait for the stage to finish loading before we attempt any spawns.
        if ap_stage_cooldown_active() {
            return;
        }

        // F000 is used by both Skyloft and the title flow.
        // Only block AP delivery on known title layers.
        if &CURRENT_STAGE_NAME[..4] == b"F000" && (CURRENT_LAYER == 26 || CURRENT_LAYER == 29) {
            return;
        }

        // Pause after 50 successful deliveries until a reload or stage
        // transition resets the batch counter.
        if AP_RECEIVED_ITEMS_THIS_BATCH >= AP_RECEIVE_BATCH_LIMIT {
            return;
        }

        // Check each slot in the buffer
        // Skip slot 0 which contains the magic signature
        for i in 1..ARCHIPELAGO_BUFFER_SIZE {
            // Use volatile read because Python writes to this buffer via
            // cross-process WriteProcessMemory.  Without volatile the
            // compiler could hoist or elide loads across frames.
            let slot_ptr = crate::ipc::AP_IPC_ROOT.item_buffer.as_mut_ptr().add(i);
            let item_id_lo = core::ptr::read_volatile(core::ptr::addr_of!((*slot_ptr).item_id));

            // Skip empty slots
            if item_id_lo == 0 {
                continue;
            }

            // Never deliver regular items into a save that belongs to another
            // seed; only slots the client explicitly forced (cheat items).
            if !seed_ok
                && core::ptr::read_volatile(core::ptr::addr_of!((*slot_ptr).flags))
                    & AP_SLOT_FLAG_FORCE
                    == 0
            {
                continue;
            }

            // The clients write the whole 4-byte slot in one go, so the high
            // byte is already valid once the low byte is non-zero.
            let item_id_hi = core::ptr::read_volatile(core::ptr::addr_of!((*slot_ptr).item_id_hi));
            let item_id_val: u16 = ((item_id_hi as u16) << 8) | (item_id_lo as u16);

            // Item pending — check if the player is in a state where we can
            // safely deliver it.  If not, leave the slot and retry next frame.
            if player_is_busy() {
                return;
            }

            // Safety: skip if PLAYER_PTR is null.
            if PLAYER_PTR.is_null() {
                return;
            }

            // Trap pseudo-items (249..=254) are AP-only IDs and are not valid
            // vanilla item IDs.  Convert them into a normal rupoor item actor
            // and encode the trap id in param2 bits 4-7 so setup_traps can set
            // TRAP_ID and fire the runtime effect (e.g., Groose spawn).
            let is_buffer_trap = (249..=254).contains(&item_id_val);
            let trap_id = if is_buffer_trap {
                (254u16 - item_id_val) as u32
            } else {
                0xFu32
            };

            // Resolve progressive items (e.g., Progressive Bow → Iron Bow)
            // to their concrete tier based on the player's current inventory
            // so the correct OARC model is loaded and the right item actor
            // is spawned.
            // Progressive Bow / Progressive Loftwing: the client sends the tier-1
            // marker id and the game resolves the real tier from its itemflags.
            let item_id_val: u16 = if item_id_val == 19 {
                resolve_progressive_bow_tier()
            } else if item_id_val == 219 {
                // Loftwing (219) first, Spiral Charge (21) once Loftwing is owned.
                // "Owned" is storyflag 27 (the Loftwing-gotten flag that the
                // 003_219 item-get event sets), not itemflag 219: the natural
                // Loftwing pickup never sets itemflag 219, so checking it made
                // every copy resolve to Loftwing.
                if flag::check_storyflag(27) == 0 {
                    219
                } else {
                    21
                }
            } else {
                item_id_val
            };
            let item_id = item_id_val as u64;
            let final_id = if is_buffer_trap {
                34u16
            } else if item_id_val == 219
                || bird_statue_unlock_flag_index(item_id_val as u16).is_some()
                // Progressive Bow tiers (client-resolved: 19 -> 90 -> 91). The
                // client already picked the exact tier, so skip vanilla tiering.
                || matches!(item_id_val, 19 | 90 | 91)
            {
                // Loftwing and the Bird Statue Unlock items must keep their own
                // item id for AP delivery. Vanilla determineFinalItemid can remap
                // them to rupee logic, which forces GetRupee visuals instead of
                // GetBirdStatue (and would never set the unlock flag).
                item_id_val as u16
            } else {
                dAcItem__determineFinalItemid(item_id) as u16
            };

            NUMBER_OF_ITEMS = 0;
            ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;

            // Use the resolved item ID for spawning so the game's item
            // table can look up the correct OARC and model.
            let spawn_id = if final_id > 0 {
                final_id as u32
            } else {
                item_id_val as u32
            };
            let param1: u32 = spawn_id | (0xFFu32 << 10) | 0x580000;
            let param2: u32 = if is_buffer_trap {
                0xFFFFFF0F | (trap_id << 4)
            } else {
                0xFFFFFFFF
            };

            // All item OARCs are now in ObjectPack (loaded globally at boot),
            // so no async pre-load is needed — spawn immediately.

            // Bow pickup text: the event reads its textbox from these storyflags,
            // so set the one for the tier being given and clear the rest before
            // the actor exists. A failed spawn just retries with the same tier.
            match spawn_id {
                19 => set_bow_textbox_storyflag(957),
                90 => set_bow_textbox_storyflag(945),
                91 => set_bow_textbox_storyflag(946),
                _ => {},
            }

            AP_FORCE_FALLBACK_MODEL = true;

            // Safety: ROOM_MGR can be null during scene transitions.
            // The stage-cooldown check above should prevent us from
            // reaching here, but as an extra safety net, bail out if
            // ROOM_MGR was torn down between the cooldown check and now.
            if ROOM_MGR.is_null() {
                AP_FORCE_FALLBACK_MODEL = false;
                return;
            }

            let player_pos_ptr = core::ptr::addr_of_mut!((*PLAYER_PTR).obj_base_members.base.pos);

            // Incoming items follow the mode. The decision is made before the spawn so
            // that check_and_modify_item_actor sees it during init (see
            // SPAWN_TEXTBOX_OVERRIDE).
            let incoming_id = (param1 & 0x1FF) as u16;
            let incoming_trap = ((param2 >> 4) & 0xF) != 0xF;
            let incoming_keep = matches!(incoming_id, 19 | 42..=47 | 90 | 91) || incoming_trap;
            let incoming_removed = !incoming_keep
                && textbox_removed_for_mode(incoming_id, RANDOMIZER_SETTINGS.item_textbox_mode);
            // Subtype lives in param1 bits 20-22. 5 = forced get demo (the textbox), 4 =
            // straight to the Get state with no demo (see create() and
            // spawnItem4 in the decomp).
            let spawn_param1 = if incoming_removed {
                (param1 & !(0x7 << 20)) | (4 << 20)
            } else {
                param1
            };
            SPAWN_TEXTBOX_OVERRIDE = if incoming_removed { 1 } else { 0 };
            let item_actor: *mut dAcItem = actor::spawn_actor(
                actor::ACTORID::ITEM,
                (*ROOM_MGR).roomid.into(),
                spawn_param1,
                player_pos_ptr,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                param2,
            ) as *mut dAcItem;
            arm_pending_textbox(item_actor);

            AP_FORCE_FALLBACK_MODEL = false;

            ITEM_GET_BOTTLE_POUCH_SLOT = 0xFFFFFFFF;
            NUMBER_OF_ITEMS = 0;

            if !item_actor.is_null() {
                // Incoming items from other players follow the Item Textbox Mode. Progressive
                // bow tiers (19, 90, 91) and stamina/tear items (42-47) keep
                // the forced textbox, since their event paths depend on it.
                // Trap items are handled by force_traps_to_have_textboxes.
                let incoming_id = ((*item_actor).base.basebase.members.param1 & 0x1FF) as u16;
                let incoming_is_trap = ((*item_actor).base.members.base.param2 >> 4) & 0xF != 0xF;
                let keep_textbox =
                    matches!(incoming_id, 19 | 42..=47 | 90 | 91) || incoming_is_trap;
                if !keep_textbox
                    && textbox_removed_for_mode(incoming_id, RANDOMIZER_SETTINGS.item_textbox_mode)
                {
                    (*item_actor).base.basebase.members.param1 |= 0x200;
                } else {
                    (*item_actor).base.basebase.members.param1 &= !0x200u32;
                }
                (*item_actor).prevent_timed_despawn = 1;
                (*item_actor).no_longer_waiting = 1;

                // Progressive Bow tiers are resolved by the client (19 -> 90 -> 91).
                // Force the actor to keep exactly that id: the game's own item
                // init may re-tier it from the itemflags, which turned the first
                // Bow into the Iron Bow (right model, wrong text and item).
                if matches!(item_id_val, 19 | 90 | 91) {
                    (*item_actor).final_determined_itemid = item_id_val;
                    (*item_actor).itemid = item_id_val as _;
                    // Remember the tier only once the spawn really happened.
                    BOW_LAST_TIER = item_id_val;
                    BOW_RECENT_FRAMES = 900;
                    AP_BOW_ACTOR = item_actor;
                    AP_BOW_TIER = item_id_val;
                    BOW_WATCH_FRAMES = 900;
                    BOW_TEST_ARMED = true;
                }

                // Loftwing: mark it owned right away, so the next Progressive
                // Loftwing resolves to Spiral Charge even before this pickup's
                // event has run (the 003_219 event sets the same flag later).
                if spawn_id == 219 {
                    flag::set_storyflag(27);
                }

                // Explicitly set the item flag through the game's FlagMgr
                // vtable so determineFinalItemid sees it immediately for
                // progressive item resolution.  Buffer-spawned actors may
                // not reliably set flags through the normal stateGet flow.
                // We also commit immediately because set_flag only writes
                // to the uncommitted copy, and get_flag_or_counter reads
                // the committed copy.
                if (spawn_id <= 215 || spawn_id == 219)
                    && should_force_itemflag_for_buffer_item(spawn_id)
                {
                    flag::set_itemflag_raw(spawn_id as u16);
                    flag::commit_itemflags();
                }

                // Spawn succeeded — clear the buffer slot and reset retries.
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*slot_ptr).item_id), 0u8);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*slot_ptr).flags), 0u8);
                (*slot_ptr)._reserved = 0;
                (*slot_ptr).item_id_hi = 0;
                AP_SLOT_RETRIES[i] = 0;
                AP_RECEIVED_ITEMS_THIS_BATCH += 1;
            } else {
                // Spawn returned null — increment retry counter.
                // If we've retried too many times, give up and clear the
                // slot.  The Python client's DirectFlags fallback will
                // ensure the item is not lost (it writes save-file flags
                // after its own timeout).
                AP_SLOT_RETRIES[i] += 1;
                if AP_SLOT_RETRIES[i] >= MAX_RETRY_FRAMES {
                    core::ptr::write_volatile(core::ptr::addr_of_mut!((*slot_ptr).item_id), 0u8);
                    core::ptr::write_volatile(core::ptr::addr_of_mut!((*slot_ptr).flags), 0u8);
                    (*slot_ptr)._reserved = 0;
                    (*slot_ptr).item_id_hi = 0;
                    AP_SLOT_RETRIES[i] = 0;
                }
            }

            // Only process one item per frame to avoid overwhelming the game
            break;
        }
    }
}

/// Set dungeon-specific flags for boss keys, small keys, and maps.
/// Replicates the dungeon item logic from handle_custom_item_get() so
/// that AP-delivered dungeon items update both local and global dungeon
/// flags immediately, without needing the item actor's stateGet flow.
unsafe fn ap_set_dungeon_item_flags(itemid: u16) {
    const BK_TO_FLAGINDEX: [usize; 7] = [
        12,  // AC BK - item id 25
        15,  // FS BK - item id 26
        18,  // SSH BK - item id 27
        255, // unused (item id 28 = Key Piece, not a boss key)
        11,  // SVT BK - item id 29
        14,  // ET BK - item id 30
        17,  // LMF BK - item id 31
    ];

    const SK_TO_FLAGINDEX: [usize; 7] = [
        11, // SVT SK - item id 200
        17, // LMF SK - item id 201
        12, // AC SK - item id 202
        15, // FS SK - item id 203
        18, // SSH SK - item id 204
        20, // SK SK - item id 205
        9,  // Caves SK - item id 206
    ];

    const MAP_TO_FLAGINDEX: [usize; 7] = [
        11, // SVT MAP - item id 207
        14, // ET MAP - item id 208
        17, // LMF MAP - item id 209
        12, // AC MAP - item id 210
        15, // FS MAP - item id 211
        18, // SSH MAP - item id 212
        20, // SK MAP - item id 213
    ];

    let mut dungeon_item_mask: u16 = 0;

    if (itemid >= 25 && itemid <= 27) || (itemid >= 29 && itemid <= 31) {
        dungeon_item_mask = 0x80; // boss keys
    }
    if dungeon_item_mask == 0 && itemid >= 200 && itemid <= 206 {
        dungeon_item_mask = 0x0F; // small keys
    }
    if dungeon_item_mask == 0 && itemid >= 207 && itemid <= 213 {
        dungeon_item_mask = 0x02; // maps
    }

    if dungeon_item_mask == 0 {
        return; // Not a dungeon item
    }

    let current_scene_index = (*DUNGEONFLAG_MGR).sceneindex as usize;
    let dungeon_item_scene_index: usize;

    if dungeon_item_mask == 0x80 {
        dungeon_item_scene_index = BK_TO_FLAGINDEX[(itemid - 25) as usize];
    } else if dungeon_item_mask == 0x0F {
        dungeon_item_scene_index = SK_TO_FLAGINDEX[(itemid - 200) as usize];
    } else {
        dungeon_item_scene_index = MAP_TO_FLAGINDEX[(itemid - 207) as usize];
    }

    if dungeon_item_scene_index == 0xFF {
        return; // Invalid index (e.g., Key Piece at id 28)
    }

    // Set the local flag if the player is in the dungeon right now.
    if current_scene_index == dungeon_item_scene_index {
        if dungeon_item_mask != 0x0F {
            STATIC_DUNGEONFLAGS[0] |= dungeon_item_mask;
        } else {
            let mut current_key_count = STATIC_DUNGEONFLAGS[1] & 0xF;
            let mut obtained_key_count = (STATIC_DUNGEONFLAGS[1] >> 4) & 0xF;
            current_key_count += 1;
            obtained_key_count += 1;
            STATIC_DUNGEONFLAGS[1] = (obtained_key_count << 4) | current_key_count;
        }
    }

    // Always set the global (save file) flag.
    if dungeon_item_mask != 0x0F {
        (*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][0] |= dungeon_item_mask;
    } else {
        let mut current_key_count = (*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][1] & 0xF;
        let mut obtained_key_count =
            ((*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][1] >> 4) & 0xF;
        current_key_count += 1;
        obtained_key_count += 1;
        (*FILE_MGR).FA.dungeonflags[dungeon_item_scene_index][1] =
            (obtained_key_count << 4) | current_key_count;
    }
}

// Get the address of the Archipelago buffer. Kept for any in-game callers;
// the external client no longer needs this — it reaches the buffer via
// AP_IPC_ROOT.item_buffer (see ipc.rs) after one scan for AP_IPC_ROOT.magic.
#[no_mangle]
pub extern "C" fn get_archipelago_buffer_address() -> *mut ArchipelagoItemSlot {
    unsafe { crate::ipc::AP_IPC_ROOT.item_buffer.as_mut_ptr() }
}

// ============================================================================
// Archipelago Check Statistics (for help text pages 0a, 0b, 0c)
// Written by the Python client, read by Rust (lyt.rs) for help menu display.
// ============================================================================

#[repr(C, packed(1))]
pub struct ApCheckStats {
    pub magic:          [u8; 4], /* legacy per-struct signature; kept for layout compat only —
                                  * discovery is now via AP_IPC_ROOT.magic (see ipc.rs) */
    pub normal_checked: u16,
    pub normal_total:   u16,
    pub ap_checked:     u16,
    pub ap_total:       u16,
}
assert_eq_size!([u8; 12], ApCheckStats);

// The live instance of this struct now lives at AP_IPC_ROOT.check_stats
// (see ipc.rs) instead of a standalone static. Written by the Python
// client, read by lyt.rs via `crate::ipc::AP_IPC_ROOT.check_stats`.

// ============================================================================
// Archipelago Item Info Table (for item 216 textbox — item name + player name)
// Written once by the Python client on connect; read by Rust when item 216
// event flow triggers to inject dynamic text into the textbox.
// ============================================================================

// Must hold every location that can carry a custom flag (all shuffles + pots
// + pumpkins + barrels is ~1484). Mirrored in the client's ap-ipc crate.
pub const AP_ITEM_TABLE_MAX: usize = 1536;

#[repr(C, packed(1))]
#[derive(Copy, Clone)]
pub struct ApItemInfoEntry {
    pub flag_id:     u16,       // custom_flag_id (matches Python encoding)
    pub item_name:   [u16; 32], // UTF-16 item name  (null-terminated)
    pub player_name: [u16; 16], // UTF-16 player name (null-terminated)
}
assert_eq_size!([u8; 98], ApItemInfoEntry);

pub const EMPTY_AP_ENTRY: ApItemInfoEntry = ApItemInfoEntry {
    flag_id:     0xFFFF,
    item_name:   [0u16; 32],
    player_name: [0u16; 16],
};

#[repr(C, packed(1))]
pub struct ApItemInfoTable {
    pub magic:   [u8; 4], /* legacy per-struct signature; kept for layout compat only —
                           * discovery is now via AP_IPC_ROOT.magic (see ipc.rs) */
    pub count:   u16, // number of valid entries
    pub _pad:    u16,
    pub entries: [ApItemInfoEntry; AP_ITEM_TABLE_MAX],
}
assert_eq_size!([u8; 8 + 98 * 1536], ApItemInfoTable);

// The live instance of this struct now lives at AP_IPC_ROOT.item_info_table
// (see ipc.rs) instead of a standalone static. Written once by the Python
// client on connect, read by event.rs via
// `crate::ipc::AP_IPC_ROOT.item_info_table`.

// Tracks which item-216 location was most recently picked up.
// Set in setup_traps() (stateWait*GetDemoUpdate, BEFORE the event fires) and
// cmd 80 (NPC event flows).  Read and reset by cmd 81
// (set_ap_item_string_args). NOT set in handle_custom_item_get() — stateGet
// runs AFTER the event, so writing here would re-create a stale value after
// cmd 81 already cleared it.
#[no_mangle]
pub static mut LAST_AP_ITEM_FLAG_ID: u16 = 0xFFFF;

/// Refreshes `AP_IPC_ROOT.sceneflags` / `.dungeonflags` / `.tboxflags` /
/// `.static_tboxflags` / `.current_scene_index` / `.current_stage_name`
/// with live BY-VALUE COPIES (not addresses -- see ipc.rs's field docs
/// for why) of the save file's sceneflags/dungeonflags/tboxflags arrays,
/// the in-RAM STATIC_TBOXFLAGS working copy, the current scene index, and
/// the current stage code. Called once per frame from `mainloop.rs` so
/// the external client can batch-read these arrays directly out of
/// AP_IPC_ROOT's own memory (which it already reads/writes reliably for
/// item_buffer/check_stats/etc.) instead of issuing one flag_request
/// round trip per flag.
#[no_mangle]
pub extern "C" fn refresh_ipc_addresses() {
    unsafe {
        if !FILE_MGR.is_null() {
            let scene_ptr = core::ptr::addr_of!((*FILE_MGR).FA.sceneflags) as *const [u8; 416];
            crate::ipc::AP_IPC_ROOT.sceneflags = core::ptr::read_unaligned(scene_ptr);

            let dungeon_ptr = core::ptr::addr_of!((*FILE_MGR).FA.dungeonflags) as *const [u8; 416];
            crate::ipc::AP_IPC_ROOT.dungeonflags = core::ptr::read_unaligned(dungeon_ptr);

            let tbox_ptr = core::ptr::addr_of!((*FILE_MGR).FA.tboxflags) as *const [u8; 104];
            crate::ipc::AP_IPC_ROOT.tboxflags = core::ptr::read_unaligned(tbox_ptr);

            // Extended custom flag pages (group 1): scene/dungeon indexes 26-29.
            let ext_scene_ptr =
                core::ptr::addr_of!((*FILE_MGR).FA.sceneflags[GROUP1_FIRST_SCENE_INDEX as usize])
                    as *const [u8; 64];
            crate::ipc::AP_IPC_ROOT.ext_flags.sceneflags = core::ptr::read_unaligned(ext_scene_ptr);

            let ext_dungeon_ptr =
                core::ptr::addr_of!((*FILE_MGR).FA.dungeonflags[GROUP1_FIRST_SCENE_INDEX as usize])
                    as *const [u8; 64];
            crate::ipc::AP_IPC_ROOT.ext_flags.dungeonflags =
                core::ptr::read_unaligned(ext_dungeon_ptr);

            // Extended custom flag pages (group 2): scene/dungeon indexes 30-33.
            // Read by byte offset: the declared arrays stop at index 29, and
            // indexes 30-255 are reserved padding in the same save struct.
            let scene_base = core::ptr::addr_of!((*FILE_MGR).FA.sceneflags) as *const u8;
            crate::ipc::AP_IPC_ROOT.ext2_flags.sceneflags = core::ptr::read_unaligned(
                scene_base.add(GROUP2_FIRST_SCENE_INDEX as usize * 16) as *const [u8; 64],
            );
            let dungeon_base = core::ptr::addr_of!((*FILE_MGR).FA.dungeonflags) as *const u8;
            crate::ipc::AP_IPC_ROOT.ext2_flags.dungeonflags = core::ptr::read_unaligned(
                dungeon_base.add(GROUP2_FIRST_SCENE_INDEX as usize * 16) as *const [u8; 64],
            );

            // Grass blade flags (IPC v16): scene indexes 34-255 and dungeon indexes
            // 34-252, read by byte offset from index 34 (16 bytes per index).
            // The scene copy ends at byte 4096 (end of the scene block) and
            // the dungeon copy at 4048 (before the AP save block), so neither
            // reads past its own array.
            crate::ipc::AP_IPC_ROOT.blade_flags.sceneflags =
                core::ptr::read_unaligned(scene_base.add(34 * 16) as *const [u8; 3552]);
            crate::ipc::AP_IPC_ROOT.blade_flags.dungeonflags =
                core::ptr::read_unaligned(dungeon_base.add(34 * 16) as *const [u8; 3504]);
        }

        // STATIC_TBOXFLAGS doesn't depend on FILE_MGR (it's a fixed .bss
        // symbol, always valid once the binary is loaded), so this copy
        // isn't gated on the FILE_MGR null-check above.
        crate::ipc::AP_IPC_ROOT.static_tboxflags = STATIC_TBOXFLAGS;

        // SCENEFLAG_MGR can be null very early (before a save file/scene
        // is loaded) even when FILE_MGR is already set up, so guard it
        // separately rather than assuming FILE_MGR non-null implies it.
        crate::ipc::AP_IPC_ROOT.current_scene_index = if SCENEFLAG_MGR.is_null() {
            0xFFFF
        } else {
            (*SCENEFLAG_MGR).sceneindex
        };

        // Mirror the current stage code by value so the client can gate
        // stage-specific polling (e.g. Beedle's Airshop purchase
        // detection) on the player's actual location, the same way the
        // old Python client's `current_stage` did.
        crate::ipc::AP_IPC_ROOT.current_stage_name =
            core::ptr::read_volatile(core::ptr::addr_of!(CURRENT_STAGE_NAME));

        // Mirror the player's health and stamina by value so the client can
        // detect deaths / stamina exhaustion for DeathLink / BreathLink.
        // Health comes from the save file; stamina comes from the live
        // player struct, using the same per-stage offset overrides as
        // `cheats::handle_infinite_stamina`.
        let save_loaded = !FILE_MGR.is_null();
        let player_valid = !PLAYER_PTR.is_null();

        let (current_health, health_capacity) = if save_loaded {
            (
                core::ptr::read_unaligned(core::ptr::addr_of!((*FILE_MGR).FA.current_health)),
                core::ptr::read_unaligned(core::ptr::addr_of!((*FILE_MGR).FA.health_capacity)),
            )
        } else {
            (0u16, 0u16)
        };

        let stamina = if player_valid {
            // None while the stage is loading or when the stage-specific offset
            // doesn't look like stamina (see player::stamina_ptr). In that case
            // keep the previously mirrored value instead of reporting 0, so the
            // client never sees a bogus 1 -> 0 edge (false BreathLink).
            match crate::player::stamina_ptr() {
                Some(ptr) => core::ptr::read_unaligned(ptr as *const u32),
                None => {
                    core::ptr::read_unaligned(core::ptr::addr_of!(
                        crate::ipc::AP_IPC_ROOT.player_vitals.stamina
                    ))
                },
            }
        } else {
            0u32
        };

        crate::ipc::AP_IPC_ROOT.player_vitals = crate::ipc::ApPlayerVitals {
            current_health,
            health_capacity,
            stamina,
            save_loaded: save_loaded as u8,
            player_valid: player_valid as u8,
        };

        // Mirror the current/next stage-loading state (stage, room, layer,
        // entrance, night, trial, fade frames, ...) for the client's
        // `/stage_info` command.
        crate::entrance::refresh_stage_info();
        crate::traps::record_stage_history();

        // Seed info for the client's send/receive gating. A save without a
        // stored seed (created before this feature) adopts the installed
        // patch's seed once Link is in the world.
        if player_valid {
            crate::savefile::adopt_patch_seed_if_missing();
        }
        let patched = crate::savefile::patched_seed();
        let saved = crate::savefile::save_seed();
        crate::ipc::AP_IPC_ROOT.seed_info = crate::ipc::ApSeedInfo {
            patched_seed:  patched.to_le_bytes(),
            save_seed:     saved.to_le_bytes(),
            save_has_seed: (saved != 0) as u8,
            seed_match:    (save_loaded && crate::savefile::save_seed_matches()) as u8,
            _pad:          [0; 6],
        };
    }
}

/// Look up the table index for a given custom_flag_id.
/// Returns the index into AP_ITEM_INFO_TABLE.entries, or usize::MAX if not
/// found.
///
/// Uses volatile reads for `count` and `flag_id` because the Python client
/// writes this table via cross-process memory writes
/// (pymem/WriteProcessMemory) and the emulator's JIT may otherwise cache stale
/// values from the initial zeroed static.
pub fn lookup_ap_item_index(flag_id: u16) -> usize {
    if flag_id >= BLADE_RESERVED_KEY_BASE
        && ((flag_id - BLADE_RESERVED_KEY_BASE) as usize) < BLADE_RESERVED_SLOTS
    {
        return BLADE_RESERVED_INDEX_BASE + (flag_id - BLADE_RESERVED_KEY_BASE) as usize;
    }
    unsafe {
        let count_ptr = core::ptr::addr_of!(crate::ipc::AP_IPC_ROOT.item_info_table.count);
        let count = core::ptr::read_volatile(count_ptr) as usize;
        let limit = if count < AP_ITEM_TABLE_MAX {
            count
        } else {
            AP_ITEM_TABLE_MAX
        };
        for i in 0..limit {
            let flag_ptr =
                core::ptr::addr_of!(crate::ipc::AP_IPC_ROOT.item_info_table.entries[i].flag_id);
            if core::ptr::read_volatile(flag_ptr) == flag_id {
                return i;
            }
        }
        usize::MAX
    }
}
