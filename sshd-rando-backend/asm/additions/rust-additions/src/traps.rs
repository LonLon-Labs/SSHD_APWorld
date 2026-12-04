#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(unused)]

use crate::actor;
use crate::debug;
use crate::entrance;
use crate::event;
use crate::flag;
use crate::item;
use crate::math;
use crate::mem;
use crate::player;
use crate::savefile;
use crate::settings;

use core::arch::asm;
use core::ffi::{c_char, c_void};
use core::ptr::{from_ref, read_unaligned};
use static_assertions::assert_eq_size;

const MAX_GROOSE_TRAP_SPAWNS_ACTIVE: u32 = 8;
static mut DID_SPAWN_EXTRA_DEMISE_THIS_LOAD: bool = false;

// Flag IDs of AP items whose textbox has not been shown yet. setup_traps()
// (and cmd 80 for NPC items) pushes one per item; cmd 81 pops the oldest one
// when it builds that item's textbox. A single global here lost every item but
// the last one when several were picked up at once (crawlspace).
const AP_FLAG_QUEUE_LEN: usize = 8;
/// Entries older than this many frames are dropped. A textbox normally follows
/// its pickup within a few seconds; anything older was orphaned (its item was
/// lost to a reload or an interrupted pickup) and would shift every later box.
const AP_FLAG_QUEUE_MAX_AGE: u32 = 300;
static mut AP_FLAG_QUEUE: [u16; AP_FLAG_QUEUE_LEN] = [0xFFFF; AP_FLAG_QUEUE_LEN];
static mut AP_FLAG_QUEUE_PUSHED_AT: [u32; AP_FLAG_QUEUE_LEN] = [0; AP_FLAG_QUEUE_LEN];
static mut AP_FLAG_QUEUE_HEAD: usize = 0;
static mut AP_FLAG_QUEUE_COUNT: usize = 0;
static mut AP_FLAG_FRAME: u32 = 0;
static mut AP_FLAG_QUEUE_STAGE: [u8; 4] = [0; 4];

// Flags whose textbox was already shown recently. setup_traps() can run more
// than once for the same item while it is still waiting, and without this the
// second call re-queues the flag after cmd 81 has popped it, so the item shows
// a second, shifted box. AP items only appear once, so a flag shown recently
// is never a real new pickup.
const AP_FLAG_RECENT_LEN: usize = 8;
const AP_FLAG_RECENT_MAX_AGE: u32 = 600;
static mut AP_FLAG_RECENT: [u16; AP_FLAG_RECENT_LEN] = [0xFFFF; AP_FLAG_RECENT_LEN];
static mut AP_FLAG_RECENT_AT: [u32; AP_FLAG_RECENT_LEN] = [0; AP_FLAG_RECENT_LEN];
static mut AP_FLAG_RECENT_NEXT: usize = 0;

fn ap_flag_was_recently_shown(flag_id: u16) -> bool {
    unsafe {
        for i in 0..AP_FLAG_RECENT_LEN {
            if AP_FLAG_RECENT[i] == flag_id
                && AP_FLAG_FRAME.wrapping_sub(AP_FLAG_RECENT_AT[i]) <= AP_FLAG_RECENT_MAX_AGE
            {
                return true;
            }
        }
        false
    }
}

fn ap_flag_mark_shown(flag_id: u16) {
    unsafe {
        let slot = AP_FLAG_RECENT_NEXT;
        AP_FLAG_RECENT[slot] = flag_id;
        AP_FLAG_RECENT_AT[slot] = AP_FLAG_FRAME;
        AP_FLAG_RECENT_NEXT = (slot + 1) % AP_FLAG_RECENT_LEN;
    }
}

/// Call once per frame. Clears the queue when the stage changes, and returns
/// true on that frame so the textbox queue can be cleared as well.
pub fn ap_queues_frame_tick() -> bool {
    unsafe {
        AP_FLAG_FRAME = AP_FLAG_FRAME.wrapping_add(1);
        let stage = [
            CURRENT_STAGE_NAME[0],
            CURRENT_STAGE_NAME[1],
            CURRENT_STAGE_NAME[2],
            CURRENT_STAGE_NAME[3],
        ];
        if stage != AP_FLAG_QUEUE_STAGE {
            AP_FLAG_QUEUE_STAGE = stage;
            AP_FLAG_QUEUE_HEAD = 0;
            AP_FLAG_QUEUE_COUNT = 0;
            return true;
        }
        false
    }
}

/// Queue an AP item's flag ID for its textbox. A flag that is already waiting
/// is not queued twice, since setup_traps can run more than once per item.
/// If the queue is full, the oldest entry is dropped.
pub fn ap_flag_queue_push(flag_id: u16) {
    // Blade keys are reused round-robin, and each pickup queues its key once
    // (see setup_traps), so they skip the duplicate checks below.
    let is_blade_key = flag_id >= item::BLADE_RESERVED_KEY_BASE;
    if !is_blade_key && ap_flag_was_recently_shown(flag_id) {
        return;
    }
    unsafe {
        for i in 0..AP_FLAG_QUEUE_COUNT {
            if !is_blade_key
                && AP_FLAG_QUEUE[(AP_FLAG_QUEUE_HEAD + i) % AP_FLAG_QUEUE_LEN] == flag_id
            {
                return;
            }
        }
        if AP_FLAG_QUEUE_COUNT >= AP_FLAG_QUEUE_LEN {
            AP_FLAG_QUEUE_HEAD = (AP_FLAG_QUEUE_HEAD + 1) % AP_FLAG_QUEUE_LEN;
            AP_FLAG_QUEUE_COUNT -= 1;
        }
        let slot = (AP_FLAG_QUEUE_HEAD + AP_FLAG_QUEUE_COUNT) % AP_FLAG_QUEUE_LEN;
        AP_FLAG_QUEUE[slot] = flag_id;
        AP_FLAG_QUEUE_PUSHED_AT[slot] = AP_FLAG_FRAME;
        AP_FLAG_QUEUE_COUNT += 1;
    }
}

/// Pop the oldest waiting AP flag ID. Returns 0xFFFF when nothing is waiting.
pub fn ap_flag_queue_pop() -> u16 {
    unsafe {
        while AP_FLAG_QUEUE_COUNT > 0 {
            let head = AP_FLAG_QUEUE_HEAD;
            let flag_id = AP_FLAG_QUEUE[head];
            let age = AP_FLAG_FRAME.wrapping_sub(AP_FLAG_QUEUE_PUSHED_AT[head]);
            AP_FLAG_QUEUE_HEAD = (AP_FLAG_QUEUE_HEAD + 1) % AP_FLAG_QUEUE_LEN;
            AP_FLAG_QUEUE_COUNT -= 1;
            if age <= AP_FLAG_QUEUE_MAX_AGE {
                ap_flag_mark_shown(flag_id);
                return flag_id;
            }
            // Orphaned entry: skip it and try the next one.
        }
        0xFFFF
    }
}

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

    static s_rng: u32;

    static FILE_MGR: *mut savefile::FileMgr;
    static ROOM_MGR: *mut actor::RoomMgr;
    static EVENT_MGR: *mut event::EventMgr;
    static FANFARE_SOUND_MGR: *mut c_void;

    static ITEMFLAG_MGR: *mut flag::FlagMgr;
    static mut GAME_RELOADER_PTR: *mut actor::GameReloader;
    static STAGE_MGR: *mut actor::dStageMgr;

    static ACTOR_ALLOCATOR_DEFINITIONS_PTR: *mut c_void;

    static mut ACTOR_PARAM_POS: *mut math::Vec3f;
    static mut ACTORBASE_PARAM2: u32;
    static mut ITEM_GET_BOTTLE_POUCH_SLOT: u32;

    static mut CURRENT_STAGE_NAME: [u8; 8];

    // Custom symbols
    static mut TRAP_ID: u8;
    static mut NEXT_TRAP_ID: u8;
    static mut TRAP_DURATION: u16;
    static mut NEXT_CUSTOM_FLAG: u16;
    static mut NEXT_CUSTOM_FLAG_PENDING: u8;
    static mut EXTRA_DEMISE_COUNT: u8;

    // Functions
    fn debugPrint_128(string: *const c_char, fstr: *const c_char, ...);
    fn playFanfareMaybe(soundMgr: *mut c_void, soundIndex: u16) -> u64;
    fn dPlayer__putItemAway(player: *mut player::dPlayer, unk1: u64, unk2: u64) -> i32;
    fn dRawArcTable_c__getArcOrLoadFromDisk(
        arc_table: *mut mem::ArcEntryTable,
        arc_name: *const c_char,
        parent_dir_name: *const c_char,
        heap: *mut mem::Heap,
    ) -> bool;
    static WORK2_HEAP: *mut mem::Heap;

    static RANDOMIZER_SETTINGS: settings::RandomizerSettings;
}

// IMPORTANT: when adding functions here that need to get called from the game,
// add `#[no_mangle]` and add a .global *symbolname* to
// additions/rust-additions.asm

/// Called once when the B400 arena finishes loading.
/// Spawns (EXTRA_DEMISE_COUNT) additional Demise actors at the player's
/// position, mirroring the Groose trap spawn pattern.
#[no_mangle]
pub extern "C" fn spawn_extra_demise() {
    unsafe {
        // Allow a fresh spawn when we leave B400 and later re-enter it.
        if &CURRENT_STAGE_NAME[..4] != b"B400" {
            DID_SPAWN_EXTRA_DEMISE_THIS_LOAD = false;
            return;
        }

        if DID_SPAWN_EXTRA_DEMISE_THIS_LOAD {
            return;
        }

        let extra = EXTRA_DEMISE_COUNT;
        if extra == 0 {
            return;
        }

        // Retry on later frames until the arena/player are fully initialized.
        if PLAYER_PTR.is_null() || ROOM_MGR.is_null() {
            return;
        }

        // Keep total Demises at 1 (vanilla) + extra. This avoids over-spawning
        // if this runs after some actors already exist.
        let existing = actor::count_actors_by_type(actor::ACTORID::B_LASTBOSS, 32);
        let target_total = 1u32 + (extra as u32);
        if existing >= target_total {
            DID_SPAWN_EXTRA_DEMISE_THIS_LOAD = true;
            return;
        }

        let to_spawn = target_total - existing;
        let player_pos = (*PLAYER_PTR).obj_base_members.base.pos;
        let mut spawned_count: u32 = 0;

        for i in 0..to_spawn {
            let actor_pos: *mut math::Vec3f = &mut math::Vec3f {
                x: player_pos.x,
                // Start above vanilla actor and fan out vertically.
                y: player_pos.y + (1000.0 * (i as f32 + 1.0)),
                z: player_pos.z,
            } as *mut math::Vec3f;

            let actor_rot: *mut math::Vec3s =
                &mut math::Vec3s { x: 0, y: 0, z: 0 } as *mut math::Vec3s;

            let actor_scale: *mut math::Vec3f = &mut math::Vec3f {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            } as *mut math::Vec3f;

            let spawned_actor = actor::spawn_actor(
                actor::ACTORID::B_LASTBOSS,
                (*ROOM_MGR).roomid.into(),
                // Matches the known-good static B400 BLasBos param1 value.
                0xFFFFFFC0,
                actor_pos,
                actor_rot,
                actor_scale,
                0xFFFFFFFF,
            );

            if !spawned_actor.is_null() {
                spawned_count += 1;
            }
        }

        if (s_rng & 1) == 0 {
            playFanfareMaybe(FANFARE_SOUND_MGR, 0x1705);
        } else {
            playFanfareMaybe(FANFARE_SOUND_MGR, 0x1707);
        }

        // Only lock this for the current load if we actually spawned extras.
        // If allocation failed (null actor pointers), keep retrying on later frames.
        if spawned_count > 0 || to_spawn == 0 {
            DID_SPAWN_EXTRA_DEMISE_THIS_LOAD = true;
        }
    }
}

/// Manual one-shot Demise spawn that works in any loaded stage.
#[no_mangle]
pub extern "C" fn spawn_demise_manual_current_stage() {
    spawn_actor_manual_current_stage(
        actor::ACTORID::B_LASTBOSS as u16,
        0xFFFFFFC0,
        0xFFFFFFFF,
        c"BLasBos".as_ptr(),
    );
}

unsafe fn try_preload_oarc(oarc_name: *const c_char) -> bool {
    if oarc_name.is_null() || *oarc_name == 0 {
        return false;
    }
    if mem::STAGE_ARC_MGR.is_null() || WORK2_HEAP.is_null() {
        return false;
    }

    let arc_table = &mut (*mem::STAGE_ARC_MGR).entries_table as *mut mem::ArcEntryTable;

    // Try likely parents in order. Different call sites/path configurations
    // can resolve archive names through different roots.
    dRawArcTable_c__getArcOrLoadFromDisk(arc_table, oarc_name, c"Object".as_ptr(), WORK2_HEAP)
        || dRawArcTable_c__getArcOrLoadFromDisk(
            arc_table,
            oarc_name,
            c"ObjectPack".as_ptr(),
            WORK2_HEAP,
        )
        || dRawArcTable_c__getArcOrLoadFromDisk(
            arc_table,
            oarc_name,
            c"ModReplace".as_ptr(),
            WORK2_HEAP,
        )
}

/// Manual one-shot actor spawn that works in any loaded stage.
#[no_mangle]
pub extern "C" fn spawn_actor_manual_current_stage(
    actorid_raw: u16,
    actor_param1: u32,
    actor_param2: u32,
    oarc_name: *const c_char,
) {
    unsafe {
        if PLAYER_PTR.is_null() || ROOM_MGR.is_null() {
            return;
        }

        if actorid_raw > actor::ACTORID::LAST as u16 {
            return;
        }

        let actorid: actor::ACTORID = core::mem::transmute::<u16, actor::ACTORID>(actorid_raw);

        let default_oarc = if actorid == actor::ACTORID::B_LASTBOSS {
            c"BLasBos".as_ptr()
        } else {
            core::ptr::null()
        };
        let oarc_to_load = if !oarc_name.is_null() && *oarc_name != 0 {
            oarc_name
        } else {
            default_oarc
        };

        if !oarc_to_load.is_null() {
            try_preload_oarc(oarc_to_load);
        }

        let player_pos = (*PLAYER_PTR).obj_base_members.base.pos;
        let actor_pos: *mut math::Vec3f = &mut math::Vec3f {
            x: player_pos.x,
            y: player_pos.y + 300.0,
            z: player_pos.z,
        } as *mut math::Vec3f;

        let actor_rot: *mut math::Vec3s = &mut math::Vec3s { x: 0, y: 0, z: 0 } as *mut math::Vec3s;

        let actor_scale: *mut math::Vec3f = &mut math::Vec3f {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        } as *mut math::Vec3f;

        let param1 = if actorid == actor::ACTORID::B_LASTBOSS && actor_param1 == 0xFFFFFFFF {
            0xFFFFFFC0
        } else {
            actor_param1
        };

        let _spawned_actor = actor::spawn_actor(
            actorid,
            (*ROOM_MGR).roomid.into(),
            param1,
            actor_pos,
            actor_rot,
            actor_scale,
            actor_param2,
        );
    }
}

// ─── Teleport trap (trap id 5) ─────────────────────────────────────────
// Sends the player to a random stage from STAGE_HISTORY. The teleport waits
// until the textbox that announced the trap is closed (see teleport_tick,
// which runs after handle_effect_timers' event check). If the Teleport Trap
// Duration setting is non-zero, the player is sent back to the stage they were
// in when the trap fired after that many seconds. 0 means never sent back.

const TELEPORT_TRAP_ID: u8 = 5;
const STAGE_HISTORY_MAX: usize = 256;

/// The /stage_info data for one stage load (see ipc::ApStageInfo's CURRENT_*
/// fields). Used both to record visited stages and to remember where to
/// return.
#[derive(Copy, Clone)]
pub struct StageHistoryEntry {
    pub stage_name:   [u8; 8],
    pub stage_suffix: [u8; 4],
    pub fade_frames:  u16,
    pub room:         u8,
    pub layer:        u8,
    pub entrance:     u8,
    pub night:        u8,
    pub trial:        u8,
    pub unk:          u8,
    pub layer_copy:   u8,
    pub respawn_type: u8,
}

static mut STAGE_HISTORY: [StageHistoryEntry; STAGE_HISTORY_MAX] = [StageHistoryEntry {
    stage_name:   [0; 8],
    stage_suffix: [0; 4],
    fade_frames:  0,
    room:         0,
    layer:        0,
    entrance:     0,
    night:        0,
    trial:        0,
    unk:          0,
    layer_copy:   0,
    respawn_type: 0,
}; STAGE_HISTORY_MAX];
static mut STAGE_HISTORY_COUNT: usize = 0;

static mut TELEPORT_PENDING: bool = false;
static mut TELEPORT_RETURN: Option<StageHistoryEntry> = None;
static mut TELEPORT_RETURN_FRAMES: u32 = 0;

/// Snapshot of the currently loaded stage, or None while no stage is loaded.
fn snapshot_current_stage() -> Option<StageHistoryEntry> {
    unsafe {
        let info =
            core::ptr::read_unaligned(core::ptr::addr_of!(crate::ipc::AP_IPC_ROOT.stage_info));
        if info.stage_mgr_valid == 0 || info.stage_name[0] == 0 {
            return None;
        }
        // The title screen (F000 layer 28) is never a teleport destination or
        // return point: warping there softlocks the game.
        if &info.stage_name[..5] == b"F000\0" && info.layer == 28 {
            return None;
        }
        Some(StageHistoryEntry {
            stage_name:   info.stage_name,
            stage_suffix: info.stage_suffix,
            fade_frames:  info.fade_frames,
            room:         info.room,
            layer:        info.layer,
            entrance:     info.entrance,
            night:        info.night,
            trial:        info.trial,
            unk:          info.unk,
            layer_copy:   info.layer_copy,
            respawn_type: info.respawn_type,
        })
    }
}

fn same_stage(a: &StageHistoryEntry, b: &StageHistoryEntry) -> bool {
    a.stage_name == b.stage_name
        && a.stage_suffix == b.stage_suffix
        && a.room == b.room
        && a.layer == b.layer
        && a.entrance == b.entrance
        && a.night == b.night
        && a.trial == b.trial
}

/// Called once per frame from item::refresh_ipc_addresses (after the stage
/// info has been refreshed). Adds the current stage to STAGE_HISTORY if it
/// isn't already there. Each distinct stage/room/entrance/night/trial is kept
/// once.
pub fn record_stage_history() {
    let Some(entry) = snapshot_current_stage() else {
        return;
    };
    unsafe {
        for i in 0..STAGE_HISTORY_COUNT {
            let existing = STAGE_HISTORY[i];
            if same_stage(&existing, &entry) {
                return;
            }
        }
        if STAGE_HISTORY_COUNT < STAGE_HISTORY_MAX {
            STAGE_HISTORY[STAGE_HISTORY_COUNT] = entry;
            STAGE_HISTORY_COUNT += 1;
        }
    }
}

/// True while the game is already in a stage transition or game over (a
/// void-out, a death, or another entrance trigger). Starting a warp on top of
/// that re-enters GameReloader__triggerEntrance mid-transition, which crashed
/// with PC = 0 when a teleport trap was armed during a void-out.
fn teleport_stage_busy() -> bool {
    unsafe {
        if GAME_RELOADER_PTR.is_null() || STAGE_MGR.is_null() {
            return true;
        }
        (*GAME_RELOADER_PTR).is_reloading != 0
            || core::ptr::read_volatile(core::ptr::addr_of!(
                (*STAGE_MGR).set_in_actually_trigger_entrance
            )) != 0
    }
}

/// Drops a teleport that was armed but not yet fired. Called when a void-out
/// starts so the trap can't land on top of the respawn.
pub fn cancel_pending_teleport() {
    unsafe {
        TELEPORT_PENDING = false;
    }
}

/// Runs once per frame after the textbox/event check in handle_effect_timers.
/// Performs a pending teleport, then counts down the return timer.
fn teleport_tick() {
    unsafe {
        // Wait out any stage transition or game over before touching the warp
        // state. The pending teleport and the return timer both resume after.
        if teleport_stage_busy() {
            return;
        }

        if TELEPORT_PENDING {
            // Still in the item-get pose: wait until Link can move again.
            if PLAYER_PTR.is_null()
                || core::ptr::read_unaligned(
                    core::ptr::addr_of!((*PLAYER_PTR).current_action) as *const u32
                ) == player::PLAYER_ACTIONS::ITEM_GET as u32
            {
                return;
            }
            TELEPORT_PENDING = false;

            if STAGE_HISTORY_COUNT == 0 {
                return;
            }

            let duration = RANDOMIZER_SETTINGS.teleport_trap_duration as u32;
            if duration == 0 {
                TELEPORT_RETURN = None;
                TELEPORT_RETURN_FRAMES = 0;
            } else if TELEPORT_RETURN.is_none() {
                // Remember home only when not already away from it, so a second
                // teleport doesn't overwrite where the player should return to.
                TELEPORT_RETURN = snapshot_current_stage();
                TELEPORT_RETURN_FRAMES = duration * 60;
            } else {
                TELEPORT_RETURN_FRAMES = duration * 60;
            }

            let index = (s_rng as usize) % STAGE_HISTORY_COUNT;
            let dest = STAGE_HISTORY[index];
            let _ = entrance::warp_to_stage(
                dest.stage_name,
                dest.layer,
                dest.room,
                dest.entrance,
                None,
                None,
            );
        }

        if TELEPORT_RETURN.is_some() && TELEPORT_RETURN_FRAMES > 0 {
            TELEPORT_RETURN_FRAMES -= 1;
            if TELEPORT_RETURN_FRAMES == 0 {
                if let Some(home) = TELEPORT_RETURN.take() {
                    let _ = entrance::warp_to_stage(
                        home.stage_name,
                        home.layer,
                        home.room,
                        home.entrance,
                        None,
                        None,
                    );
                }
            }
        }
    }
}

// Traps
#[no_mangle]
pub extern "C" fn setup_traps(item_actor: *mut item::dAcItem) -> u16 {
    unsafe {
        // ── Pre-set LAST_AP_ITEM_FLAG_ID for Archipelago items ──────────
        // This function runs at the BEGINNING of stateWait*GetDemoUpdate
        // (the item-get animation phase), which is BEFORE the event system
        // triggers event 003_216/003_217/003_218.  By setting the flag_id here, cmd 81
        // can read the correct value when it runs.
        //
        // For NPC-given items, cmd 80 sets this in the same event flow
        // instead.  handle_custom_item_get (stateGet) deliberately does NOT
        // set this — stateGet runs AFTER the event fires, so writing there
        // would leave stale values for the next item pickup.
        let itemid = (*item_actor).itemid;
        // Record this placeholder's textbox decision (see silent_textbox_removed).
        // fix_item_get only sees the item id, so the silent get path reads it from
        // here.
        if itemid == 216 {
            item::note_ap_pickup_textbox(item_actor);
        }
        if itemid == 216 && item::blade_side_contains(item_actor as *mut c_void) {
            // Grass blade: its names come from the blade's own reserved slot.
            // Queue it here, before the textbox event, not in handle_custom_item_get
            // (which runs too late). The first call loads the names and returns the key.
            if let Some(key) = item::blade_first_textbox_key(item_actor as *mut c_void) {
                ap_flag_queue_push(key);
            }
        } else if itemid == 216 || itemid == 217 || itemid == 218 {
            let params = item::unpack_custom_item_params(item_actor);
            if params.flag != 0x7F {
                // Full custom flag ID including the group bit, rebuilt straight
                // from param2 so it can't drift from the selector tables.
                let computed_flag_id =
                    item::custom_flag_id_from_item_param2((*item_actor).base.members.base.param2);
                ap_flag_queue_push(computed_flag_id);
            }
        }

        // Is trap if one of 0x000000F0 is unset
        let trapid_bitmask = 0xF;
        let trapid = ((*item_actor).base.members.base.param2 >> 4) & trapid_bitmask;

        let is_trappable_item = ((*item_actor).base.members.base.param2 & 0xF) == 0xF;

        if trapid != trapid_bitmask && is_trappable_item {
            // Set itemid to a rupoor for the frowny face and sound
            (*item_actor).itemid = 34;
            (*item_actor).final_determined_itemid = 34;

            TRAP_ID = trapid as u8;

            if trapid == 0 {
                TRAP_DURATION = 255;
            }
        }

        return (*item_actor).final_determined_itemid;
    }
}

#[no_mangle]
pub extern "C" fn update_traps() {
    unsafe {
        match TRAP_ID {
            // Burn trap
            0 => {
                (*PLAYER_PTR).burn_timer = 32;

                if trap_should_burn_shield() {
                    (*PLAYER_PTR).shield_burn_timer = 32;
                }

                TRAP_DURATION = 256;
            },
            // Curse trap
            1 => {
                (*PLAYER_PTR).cursed_timer = 512;
                TRAP_DURATION = 512;

                let item_being_used = (*PLAYER_PTR).item_being_used;

                if item_being_used != player::ITEM_BEING_USED::MITTS
                    || item_being_used != player::ITEM_BEING_USED::WATER_DRAGON_SCALE
                {
                    dPlayer__putItemAway(PLAYER_PTR, 0, 1);
                }
            },
            // Noise trap
            2 => {
                flag::set_storyflag(565); // z button bipping
                flag::set_storyflag(566); // c button bipping
                flag::set_storyflag(567); // map button bipping
                flag::set_storyflag(568); // pouch button bipping
                flag::set_storyflag(569); // b button bipping
                flag::set_storyflag(570); // interface selection bipping
                flag::set_storyflag(571); // gear button bipping
                flag::set_storyflag(818); // dowsing button bipping
                flag::set_storyflag(832); // help button bipping
                playFanfareMaybe(FANFARE_SOUND_MGR, 0x15C2);
            },
            // Groose trap
            3 => {
                let player_pos = (*PLAYER_PTR).obj_base_members.base.pos;
                let actor_pos: *mut math::Vec3f = &mut math::Vec3f {
                    x: player_pos.x,
                    y: player_pos.y,
                    z: player_pos.z,
                } as *mut math::Vec3f;

                let actor_rot: *mut math::Vec3s = &mut math::Vec3s {
                    x: 0,
                    y: 0,
                    z: 10404, // talk_behaviour
                } as *mut math::Vec3s;

                let actor_scale: *mut math::Vec3f = &mut math::Vec3f {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                } as *mut math::Vec3f;

                // Only spawn Groose if not in a Silent Realm because it lags for 2-3 seconds
                let active_grooses = actor::count_actors_by_type(
                    actor::ACTORID::NPC_RVL,
                    MAX_GROOSE_TRAP_SPAWNS_ACTIVE,
                );
                if (&CURRENT_STAGE_NAME[..1] != b"S" || &CURRENT_STAGE_NAME[..7] == b"D003_8\0")
                    && !ROOM_MGR.is_null()
                    && active_grooses < MAX_GROOSE_TRAP_SPAWNS_ACTIVE
                {
                    actor::spawn_actor(
                        actor::ACTORID::NPC_RVL,
                        (*ROOM_MGR).roomid.into(),
                        0xFFFFFFFF,
                        actor_pos,
                        actor_rot,
                        actor_scale,
                        0xFFFFFFFF,
                    );
                }

                if (s_rng & 1) == 0 {
                    playFanfareMaybe(FANFARE_SOUND_MGR, 0x1705); // Groose's Theme 2
                } else {
                    playFanfareMaybe(FANFARE_SOUND_MGR, 0x1707); // Silly Groose 1
                }
            },
            // Health Trap
            4 => {
                (*FILE_MGR).FA.current_health = 1;
                (*PLAYER_PTR).stamina_amount = 0;
                (*PLAYER_PTR).something_we_use_for_stamina = 0x5A; // Make player exhausted?
                (*PLAYER_PTR).stamina_recovery_timer = 64;
            },
            // Teleport trap: only arms the teleport. It fires in teleport_tick()
            // once the textbox is closed.
            TELEPORT_TRAP_ID => {
                TELEPORT_PENDING = true;
            },
            _ => (),
        }

        // Only reset the trapid if the trap has an immediate effect
        if TRAP_DURATION == 0 {
            TRAP_ID = u8::MAX;
        }
    }
}

#[no_mangle]
pub extern "C" fn handle_effect_timers() -> u32 {
    unsafe {
        // If in event, clear status effects
        if !EVENT_MGR.is_null() && (*EVENT_MGR).probably_state != 0 {
            // But if the cause is a trap, don't clear them
            if TRAP_DURATION > 0 {
                return 0;
            }

            return 1;
        }

        teleport_tick();

        if TRAP_DURATION > 0 {
            TRAP_DURATION -= 1;

            if TRAP_ID == 0 {
                if (*PLAYER_PTR).burn_timer == 0 {
                    (*PLAYER_PTR).burn_timer = 32;
                }
                if (*PLAYER_PTR).shield_burn_timer == 0 && trap_should_burn_shield() {
                    (*PLAYER_PTR).shield_burn_timer = 32;
                }
            } else if TRAP_ID == 1 {
                (*PLAYER_PTR).cursed_timer = 512;
            }
        } else {
            TRAP_ID = u8::MAX;
        }

        return 0;
    }
}

#[no_mangle]
pub extern "C" fn trap_should_burn_shield() -> bool {
    unsafe {
        let shield_pouch_slot = (*FILE_MGR).FA.shield_pouch_slot as usize;
        if shield_pouch_slot < 8 {
            let current_shield = (*FILE_MGR).FA.pouch_items[shield_pouch_slot] & 0xFF;
            // Wooden Shield, Banded Shield, Braced Shield
            if current_shield == 116 || current_shield == 117 || current_shield == 118 {
                return true;
            }
        }
        return false;
    }
}

#[no_mangle]
pub extern "C" fn npc_traps() {
    unsafe {
        let mut itemid: u16;
        let mut trapid: u8;
        asm!("ldr {0:w}, [x20, #0x4]", out(reg) itemid);

        // 11 cos signed numbers are bleh
        trapid = ((itemid >> 11) & 0xF) as u8;
        itemid &= 0x1FF;

        // NPC trapids are +1 in eventpatches.py to allow trapid != 0 so spawned NPC
        // items don't break
        if trapid != 0 {
            NEXT_TRAP_ID = trapid - 1;
        }

        // Replaced instructions
        asm!("mov w1, #0x9", "mov w2, {0:w}", in(reg) itemid);
    }
}

#[no_mangle]
pub extern "C" fn fix_tbox_traps() {
    unsafe {
        let tbox_actor: *mut item::dAcTbox;
        asm!("mov {0:x}, x19", out(reg) tbox_actor);

        let trapid = (((*tbox_actor).base.members.base.param2 >> 28) & 0xF) as u8;

        if trapid != 0xF {
            // Force a rupoor model (otherwise, you get a trap with a big item get anim and
            // sound)
            asm!("mov w20, #34"); // set tbox itemid to rupoor
            NEXT_TRAP_ID = trapid;
        }

        // Read Archipelago custom_flag from TBox params2.
        // Normal chests:   custom_flag lives in bits 8-17 (written by patcher).
        // Goddess Chests (chest_subtype == 3): custom_flag lives in bits 18-27.
        //   - Bits 8-17 encode the vanilla spawn-gate sceneflag and must NOT be used —
        //     their value is not an AP custom_flag.
        //   - The patcher writes the AP custom_flag into bits 18-27 instead, which are
        //     unused by vanilla and safe to use.
        //   - Propagating via NEXT_CUSTOM_FLAG lets spawned_actor_traps encode the
        //     flag into the item actor's param2 bits 8-17 so
        //     check_and_modify_item_actor and handle_custom_item_get work correctly
        //     for item 216 (Archipelago Item).
        //   - AP location completion is ALSO detected via the vanilla tboxflag polled
        //     by check_goddess_chest_flags in the AP client (belt-and-suspenders).
        let custom_flag = if (*tbox_actor).chest_subtype == 3 {
            // Goddess chest: AP custom_flag is in bits 18-27
            (((*tbox_actor).base.members.base.param2 >> 18) & 0x3FF) as u16
        } else {
            (((*tbox_actor).base.members.base.param2 >> 8) & 0x3FF) as u16
        };
        NEXT_CUSTOM_FLAG = custom_flag;
        NEXT_CUSTOM_FLAG_PENDING = 1;

        // Replaced instructions
        let max = u32::MAX;
        ITEM_GET_BOTTLE_POUCH_SLOT = max;
        asm!("mov w25, {0:w}", in(reg) max);
    }
}

#[no_mangle]
pub extern "C" fn spawned_actor_traps(
    actorid: actor::ACTORID,
    parent: *mut c_void,
    actor_param1: u32,
    actor_group_type: u8,
) {
    unsafe {
        if actorid == actor::ACTORID::ITEM {
            if NEXT_TRAP_ID != u8::MAX {
                ACTORBASE_PARAM2 &= 0xFFFFFF0F;
                ACTORBASE_PARAM2 |= (NEXT_TRAP_ID << 4) as u32;
                NEXT_TRAP_ID = u8::MAX;
            }

            // Propagate Archipelago custom_flag to spawned item actor's param2 bits 8-17
            // NEXT_CUSTOM_FLAG_PENDING is set by fix_tbox_traps when a chest is opened
            // This guard prevents the zero-initialized NEXT_CUSTOM_FLAG from causing
            // false flag writes on the first item spawn after game boot
            if NEXT_CUSTOM_FLAG_PENDING != 0 {
                if NEXT_CUSTOM_FLAG != 0x3FF {
                    // Chests/closets/etc. are group 0 only; the 10-bit mask keeps
                    // a group-1 ID from spilling into param2 bit 18.
                    ACTORBASE_PARAM2 &= 0xFFFC00FF; // clear bits 8-17
                    ACTORBASE_PARAM2 |= ((NEXT_CUSTOM_FLAG & 0x3FF) as u32) << 8;
                }
                NEXT_CUSTOM_FLAG_PENDING = 0;
            }
        }

        // Replaced instructions
        asm!("mov x8, {0:x}", in(reg) ACTOR_ALLOCATOR_DEFINITIONS_PTR);
    }
}

#[no_mangle]
pub extern "C" fn handle_closet_traps(item_id: u32) -> u32 {
    unsafe {
        let closet_actor: *mut actor::dAcOBase;
        asm!("mov {0:x}, x19", out(reg) closet_actor);

        let trapid = ((*closet_actor).members.base.param2 >> 4) & 0xF;

        ACTORBASE_PARAM2 &= 0xFFFFFF0F;
        ACTORBASE_PARAM2 |= trapid << 4;

        // Propagate Archipelago custom_flag from closet params2 bits 8-17 to
        // ACTORBASE_PARAM2
        let custom_flag = ((*closet_actor).members.base.param2 >> 8) & 0x3FF;
        if custom_flag != 0x3FF {
            ACTORBASE_PARAM2 &= 0xFFFC00FF; // clear bits 8-17
            ACTORBASE_PARAM2 |= custom_flag << 8;
        }

        // Extended (>= 256) item ids. The asm hands us the id after a byte load of
        // params1 bits 8-15 (and a pass through dAcItem__determineFinalItemid, which
        // would randomize some low ids), so the patcher clears params2 bit 18 (it is
        // 1 for every other closet) and we rebuild the full 9-bit id here.
        // Keep in sync with patch_closet in patches/stagepatchhandler.py.
        if (((*closet_actor).members.base.param2 >> 18) & 1) == 0 {
            return (((*closet_actor).basebase.members.param1 >> 8) & 0xFF) | 0x100;
        }

        return item_id;
    }
}

#[no_mangle]
pub extern "C" fn handle_bucha_traps() {
    unsafe {
        let bucha: *mut actor::dAcOBase;
        asm!("mov {0:x}, x19", out(reg) bucha);

        let trapid = ((*bucha).members.base.param2 >> 4) & 0xF;

        ACTORBASE_PARAM2 &= 0xFFFFFF0F;
        ACTORBASE_PARAM2 |= trapid << 4;

        // Propagate Archipelago custom_flag from Bucha params2 bits 18-27 (10 bits)
        // to NEXT_CUSTOM_FLAG so spawned_actor_traps() encodes it into the
        // spawned item actor's param2.
        let custom_flag = ((*bucha).members.base.param2 >> 18) & 0x3FF;
        if custom_flag != 0x3FF {
            NEXT_CUSTOM_FLAG = custom_flag as u16;
            NEXT_CUSTOM_FLAG_PENDING = 1;
        }

        // Replaced instructions
        asm!("ldr x8, [x19]", "mov x0, x19");
    }
}

// Extended (9-bit) item ids for AC boko, heart container and digspot.
//
// These three actors read their item id with a byte load in asm, so only 8
// bits of it reach the item actor's param1. The patcher therefore sets a 2-bit
// tag in params2 bits 22-23 whenever the id is >= 256, and this hook (which
// every one of them calls right before spawning the item, with w2 = the item
// actor's param1) rebuilds the full id from the actor and overwrites param1's
// id field.   tag 0: id = (params2 & 0xFF) | 0x100          (AC boko)
//   tag 1: id = ((params1 >> 16) & 0xFF) | 0x100  (heart container)
//   tag 2: id = ((params2 >> 24) & 0xFF) | 0x100  (digspot)
//   tag 3: no extended id (also the value of an unpatched actor's 0xFFFFFFFF)
// The id can't be fixed earlier because the asm passes the byte through
// dAcItem__determineFinalItemid, which randomizes some low ids (e.g. 61-64).
// Keep in sync with patches/stagepatchhandler.py.
#[no_mangle]
pub extern "C" fn handle_ac_boko_and_heartco_and_digspot_traps(_x0: u64, _x1: u64, param1: u32) {
    unsafe {
        let ac_boko: *mut actor::dAcOBase;
        asm!("mov {0:x}, x19", out(reg) ac_boko);

        let param2 = (*ac_boko).members.base.param2;
        let trapid = (param2 >> 8) & 0xF;

        ACTORBASE_PARAM2 &= 0xFFFFFF0F;
        ACTORBASE_PARAM2 |= trapid << 4;

        // Propagate Archipelago custom_flag from params2 bits 12-21 (10 bits)
        // to NEXT_CUSTOM_FLAG so spawned_actor_traps() encodes it into the
        // spawned item actor's param2.  Unpatched actors have 0x3FF sentinel
        // written by the Python BZS patcher, preventing false flag writes.
        let custom_flag = (param2 >> 12) & 0x3FF;
        if custom_flag != 0x3FF {
            NEXT_CUSTOM_FLAG = custom_flag as u16;
            NEXT_CUSTOM_FLAG_PENDING = 1;
        }

        // Rebuild extended (>= 256) item ids.
        let actor_param1 = (*ac_boko).basebase.members.param1;
        let extended_id: u32 = match (param2 >> 22) & 0x3 {
            0 => (param2 & 0xFF) | 0x100,
            1 => ((actor_param1 >> 16) & 0xFF) | 0x100,
            2 => ((param2 >> 24) & 0xFF) | 0x100,
            _ => 0,
        };
        let new_param1: u64 = if extended_id != 0 {
            ((param1 & !0x1FF) | extended_id) as u64
        } else {
            param1 as u64
        };

        // Replaced instructions (+ the possibly rewritten item actor param1 in w2)
        asm!(
            "mov w2, w9",
            "mov w0, #0x281",
            "mov w3, #2",
            in("x9") new_param1,
            out("x0") _,
            out("x2") _,
            out("x3") _,
        );
    }
}
