//! Location-check detection.
//!
//! Ports the majority-case mechanism from `SSHDClient.py`'s
//! `check_custom_flags`: most SSHD locations are tracked via a "custom
//! flag" — a 10-bit encoding (see `ap_ipc::custom_flag`) that packs a
//! sceneflag-or-dungeonflag bit into one of 4 scenes the randomizer
//! reserves for this purpose. The AP server tells us, in `slot_data`,
//! which flag_id corresponds to which of its location codes
//! (`custom_flag_to_location`); we batch-read the relevant scene/dungeon
//! flag arrays directly (via addresses `rust-additions` now exposes in
//! `AP_IPC_ROOT`) and diff against the last-seen state, exactly like the
//! Python client did — a handful of reads covering potentially hundreds of
//! locations, not one `flag_request` round trip per location.
//!
//! The other three check-detection mechanisms from `SSHDClient.py` —
//! goddess chests, Beedle's shop, boss defeats — are ported in
//! `goddess_chests.rs`, `beedle_shop.rs`, and `boss_defeats.rs`
//! respectively; this file also owns `SlotData` since all of them read
//! from it.

use std::collections::HashMap;

use ap_ipc::{custom_flag, offsets};
use crate::hints::NoteFlag;

/// Which of `flag_ids` (custom flag encodings, see `ap_ipc::custom_flag`) are set
/// in the save right now. Reads the same batched arrays as `CustomFlagPoller::poll`,
/// so it's one memory read per array rather than one round trip per flag.
pub fn flags_set(
    mem: &mut impl ProcessMemory,
    root_addr: usize,
    flag_ids: &[u16],
) -> Result<std::collections::HashSet<u16>, MemError> {
    let mut set = std::collections::HashSet::new();
    if flag_ids.is_empty() {
        return Ok(set);
    }
    let sceneflags = mem.read_bytes(root_addr + offsets::SCENEFLAGS, FLAG_ARRAY_BYTES)?;
    let dungeonflags = mem.read_bytes(root_addr + offsets::DUNGEONFLAGS, FLAG_ARRAY_BYTES)?;
    let ext = mem.read_bytes(root_addr + offsets::EXT_FLAGS, EXT_FLAG_ARRAY_BYTES * 2)?;
    let (ext_sceneflags, ext_dungeonflags) = ext.split_at(EXT_FLAG_ARRAY_BYTES);
    // Group 2 flags (scene/dungeon indexes 30-33) live in `ext2_flags`.
    let ext2 = mem.read_bytes(root_addr + offsets::EXT2_FLAGS, EXT_FLAG_ARRAY_BYTES * 2)?;
    let (ext2_sceneflags, ext2_dungeonflags) = ext2.split_at(EXT_FLAG_ARRAY_BYTES);
    for &flag_id in flag_ids {
        let d = custom_flag::decode(flag_id);
        let (array, scene_base) = if d.group2 {
            let arr = if d.is_dungeonflag { ext2_dungeonflags } else { ext2_sceneflags };
            (arr, custom_flag::GROUP2_FIRST_SCENE_INDEX)
        } else {
            match (d.group1, d.is_dungeonflag) {
                (false, false) => (&sceneflags[..], 0u16),
                (false, true) => (&dungeonflags[..], 0u16),
                (true, false) => (ext_sceneflags, custom_flag::GROUP1_FIRST_SCENE_INDEX),
                (true, true) => (ext_dungeonflags, custom_flag::GROUP1_FIRST_SCENE_INDEX),
            }
        };
        let byte_offset = ((d.scene_index - scene_base) as usize) * 16 + d.array_index * 2;
        let Some(bytes) = array.get(byte_offset..byte_offset + 2) else {
            continue;
        };
        let value = u16::from_le_bytes([bytes[0], bytes[1]]);
        if (value >> d.bit_index) & 1 == 1 {
            set.insert(flag_id);
        }
    }
    Ok(set)
}
use process_memory::{MemError, ProcessMemory};
use serde::Deserialize;

/// One item-hint candidate from `slot_data["hint_pool_gossip"]` or
/// `slot_data["hint_pool_fi"]`. The APWorld
/// samples these from every game in the multiworld (progression/useful items
/// only), so the client picks a random one per stone interaction and hints it
/// by ID.
#[derive(Debug, Clone, Deserialize)]
pub struct HintPoolEntry {
    /// Display name of the player (slot) whose world holds the location.
    pub player: String,
    /// Slot number of that player, used when creating the hint.
    pub player_id: i64,
    /// Location name, for display.
    pub location: String,
    /// Location ID (address), used when creating the hint.
    pub location_id: i64,
}

/// Slot data received from the Archipelago server on connect. Only fields
/// this client currently uses are declared — serde ignores any other keys
/// the server's slot_data payload contains.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SlotData {
    /// flag_id (as encoded by `ap_ipc::custom_flag`) -> AP location code.
    /// The server sends this as a JSON object, whose keys are always
    /// strings even though the values are the game's numeric flag_ids —
    /// `deserialize_u16_keyed_map` parses those keys back to `u16`.
    #[serde(default, deserialize_with = "deserialize_u16_keyed_map")]
    pub custom_flag_to_location: HashMap<u16, i64>,

    /// Grass blade flags (16-bit, see `BladeFlagPoller`) -> AP location code,
    /// one entry per blade location in blade mode. Empty in other modes.
    #[serde(default, deserialize_with = "deserialize_u16_keyed_map")]
    pub blade_flag_to_location: HashMap<u16, i64>,

    /// AP location code -> (scene_index, chestflag), for goddess chests.
    /// The server sends this as `{"<location_code>": [scene_index,
    /// chestflag]}`.
    #[serde(default, deserialize_with = "deserialize_goddess_chest_map")]
    pub goddess_chest_scene_flags: HashMap<i64, (u16, u8)>,

    /// AP location code -> vanilla storyflag id, for decoupled goddess
    /// cubes (sent only when `decouple_goddess_cubes_and_chests` is on).
    /// The server sends this as `{"<location_code>": <storyflag>}`; see
    /// `goddess_cubes.rs` for how it's polled.
    #[serde(default, deserialize_with = "deserialize_goddess_cube_map")]
    pub goddess_cube_story_flags: HashMap<i64, u16>,

    /// flag_id (same `custom_flag` encoding as `custom_flag_to_location`)
    /// -> the real item name and owning player name for that location, so
    /// the game can show "You found a(n) X for Y!" instead of the generic
    /// "Archipelago Item" / "another player" placeholder text when the
    /// location's item belongs to someone else. Mirrors `SSHDClient.py`'s
    /// `ap_item_info` slot_data handling; see `item_info.rs` for what
    /// writes this into the game's `item_info_table`. The server sends
    /// this as `{"<flag_id>": {"item": ..., "player": ...}}`.
    #[serde(default, deserialize_with = "deserialize_item_info_map")]
    pub ap_item_info: HashMap<u16, ApItemInfo>,

    /// Grass blade names (see `item_info::write_blade_names`). `blade_name_indexes[n]`
    /// is `[item_index, player_index]` into the two name lists for blade n.
    #[serde(default)]
    pub blade_item_names: Vec<String>,
    #[serde(default)]
    pub blade_player_names: Vec<String>,
    #[serde(default)]
    pub blade_name_indexes: Vec<[u16; 2]>,

    /// Game item id to spawn for each blade, in the same order as
    /// `blade_name_indexes` (0 = placeholder; own-game items only).
    #[serde(default)]
    pub blade_game_item_ids: Vec<u16>,

    /// AP location code -> the item placed there and the slot that owns it.
    /// Used by `/go_mode` to count items sitting in locations you've already
    /// checked locally (before the server echoes them back). Sent as
    /// `{"<location_code>": {"item_id": ..., "player": ...}}`.
    #[serde(default, deserialize_with = "deserialize_location_item_map")]
    pub location_to_item_map: HashMap<i64, LocationItem>,

    /// Gossip-stone hints: this player's share of the multiworld item hints when
    /// gossip stones are on (see `HintPoolEntry`). Empty when they're off.
    #[serde(default)]
    pub hint_pool_gossip: Vec<HintPoolEntry>,

    /// Fi hints: this player's share when Fi is on. Same shape as the gossip list.
    /// Empty when Fi hints are off.
    #[serde(default)]
    pub hint_pool_fi: Vec<HintPoolEntry>,

    /// Gossip stones the player switched off, as stone indices (param1 of the
    /// stone's flow). Those stones never give a hint.
    #[serde(default)]
    pub excluded_gossip_stones: Vec<i64>,
    /// Fi notes: one custom flag per progression or useful location in this world.
    /// Hinting one sets its flag, which lives in the save (see `hints::NoteFlag`).
    #[serde(default)]
    pub note_flags: Vec<NoteFlag>,

    /// Starting spawn arrival as an sshd-rando connection string, from the APWorld's
    /// `entrance_start_spawn`. None when the spawn wasn't randomized.
    #[serde(default)]
    pub entrance_start_spawn: Option<String>,

    /// Vanilla topology: "stage:room:index" (physical exit) -> connection string.
    /// Used to name the exit side of a discovered transition.
    #[serde(default)]
    pub entrance_exit_lookup: HashMap<String, String>,

    /// Vanilla topology: "stage:room:entrance" (physical spawn) -> connection
    /// string. Used to name the arrival side of a discovered transition.
    #[serde(default)]
    pub entrance_spawn_lookup: HashMap<String, String>,

    /// DeathLink / BreathLink slot options (enable the matching tag on connect).
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_death_link")]
    pub option_death_link: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_breath_link")]
    pub option_breath_link: i64,

    /// Host-controlled (host.yaml `sshd_options.allow_kill_other_players`, written
    /// into slot_data at generation). When on, `/kill <SlotName>` may target other
    /// SSHD players. Not a player YAML option.
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_allow_kill_other_players")]
    pub option_allow_kill_other_players: i64,

    // ── Cheat toggles, mirroring SSHDClient.py's `option_cheat_*` slot_data
    // reads. Sent as 0/1 integers (not JSON booleans), matching Python's
    // `bool(slot_data.get(key, 0))` pattern, so these are `u8` rather than
    // `bool` to accept that shape directly.
    #[serde(default, rename = "option_cheat_infinite_health")]
    pub option_cheat_infinite_health: u8,
    #[serde(default, rename = "option_cheat_infinite_stamina")]
    pub option_cheat_infinite_stamina: u8,
    #[serde(default, rename = "option_cheat_infinite_ammo")]
    pub option_cheat_infinite_ammo: u8,
    #[serde(default, rename = "option_cheat_infinite_bugs")]
    pub option_cheat_infinite_bugs: u8,
    #[serde(default, rename = "option_cheat_infinite_materials")]
    pub option_cheat_infinite_materials: u8,
    #[serde(default, rename = "option_cheat_infinite_shield")]
    pub option_cheat_infinite_shield: u8,
    #[serde(default, rename = "option_cheat_infinite_skyward_strike")]
    pub option_cheat_infinite_skyward_strike: u8,
    #[serde(default, rename = "option_cheat_infinite_rupees")]
    pub option_cheat_infinite_rupees: u8,
    #[serde(default, rename = "option_cheat_moon_jump")]
    pub option_cheat_moon_jump: u8,
    #[serde(default, rename = "option_cheat_hovercraft")]
    pub option_cheat_hovercraft: u8,
    /// Present in the Python client's slot_data handling, but there's no
    /// corresponding field in `ApCheatFlags` on the Rust-additions side —
    /// that cheat was never implemented there. Kept here so `cheat_sync.rs`
    /// can at least log that it was requested but isn't supported.
    #[serde(default, rename = "option_cheat_infinite_beetle")]
    pub option_cheat_infinite_beetle: u8,
    #[serde(default, rename = "option_cheat_infinite_loftwing")]
    pub option_cheat_infinite_loftwing: u8,
    #[serde(default, rename = "option_cheat_no_electric_stun")]
    pub option_cheat_no_electric_stun: u8,
    #[serde(default, rename = "option_cheat_no_enemy_damage")]
    pub option_cheat_no_enemy_damage: u8,
    /// Tornadoes Don't Spawn. Sets `ApCheatFlags::no_tornado_spawn`.
    #[serde(default, rename = "option_cheat_no_tornado_spawn")]
    pub option_cheat_no_tornado_spawn: u8,
    /// Keeps the silent realm trial countdown full (see `cheats.rs`).
    #[serde(default, rename = "option_cheat_infinite_silent_realm_time")]
    pub option_cheat_infinite_silent_realm_time: u8,
    /// Stored as integer x10 (10 = 1.0x, 20 = 2.0x, ...), matching Python's
    /// `speed_raw / 10.0` convention exactly. Defaults to 10 (1.0x, i.e.
    /// no change) when absent, same as Python's `.get(..., 10)`.
    #[serde(default = "default_speed_multiplier", rename = "option_cheat_speed_multiplier")]
    pub option_cheat_speed_multiplier: u32,

    // ── Victory-condition options, read by `/go_mode` (see `go_mode.rs`),
    // mirroring `get_go_mode_requirements` in SSHDClient.py. The server may
    // send these as bool, int, or string depending on the option type, so
    // they go through `deserialize_lenient_i64` (same normalization as
    // Python's `_slot_option_enabled`) instead of a strict type.
    #[serde(default = "default_gate_of_time_sword", deserialize_with = "deserialize_lenient_i64", rename = "option_gate_of_time_sword_requirement")]
    pub option_gate_of_time_sword_requirement: i64,
    #[serde(default = "default_boss_key_shuffle", deserialize_with = "deserialize_lenient_i64", rename = "option_boss_key_shuffle")]
    pub option_boss_key_shuffle: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_dungeon_goal_requirement")]
    pub option_dungeon_goal_requirement: i64,
    #[serde(default = "default_required_dungeon_count", deserialize_with = "deserialize_lenient_i64", rename = "option_required_dungeon_count")]
    pub option_required_dungeon_count: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_require_triforce_pieces")]
    pub option_require_triforce_pieces: i64,
    #[serde(default = "default_required_triforce_pieces", deserialize_with = "deserialize_lenient_i64", rename = "option_required_triforce_pieces")]
    pub option_required_triforce_pieces: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_require_greg")]
    pub option_require_greg: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_require_tim")]
    pub option_require_tim: i64,
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_require_all_progression_items")]
    pub option_require_all_progression_items: i64,

    /// Victory goal: 0 = Defeat Demise, 1 = Defeat Ghirahim 3, 2 = Defeat Horde
    /// (see `goal.rs`).
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_goal")]
    pub option_goal: i64,

    /// `bird_statues_give_items` — when non-zero the 26 Bird Statue locations
    /// exist on the server and `bird_statues.rs` reports them. The AP world
    /// already sends every option as `option_<name>` in slot_data.
    #[serde(default, deserialize_with = "deserialize_lenient_i64", rename = "option_bird_statues_give_items")]
    pub option_bird_statues_give_items: i64,
}

fn default_speed_multiplier() -> u32 {
    10
}

impl SlotData {
    /// `ap_item_info` as the game needs it. Beedle's Airshop items are looked
    /// up in-game by `0x8000 | sold_out_storyflag` (see `shop.rs`), but
    /// seeds generated before the apworld fix key them by their ordinary
    /// custom flag instead (every location gets one). For each Beedle
    /// location, if there's no `0x8000|storyflag` entry yet, copy the one
    /// found under its custom flag to that key, so old and new seeds both
    /// work. Non-Beedle entries pass through untouched.
    pub fn item_info_for_game(&self) -> HashMap<u16, ApItemInfo> {
        let mut out = self.ap_item_info.clone();
        for &(storyflag, location_code) in crate::beedle_shop::BEEDLE_STORYFLAG_TO_LOCATION {
            let game_key = 0x8000 | storyflag;
            if out.contains_key(&game_key) {
                continue;
            }
            let custom_flag = self
                .custom_flag_to_location
                .iter()
                .find(|(_, &loc)| loc == location_code)
                .map(|(&flag, _)| flag);
            if let Some(info) = custom_flag.and_then(|f| self.ap_item_info.get(&f)) {
                out.insert(game_key, info.clone());
            }
        }
        out
    }
}

fn default_gate_of_time_sword() -> i64 {
    4
}

fn default_boss_key_shuffle() -> i64 {
    1
}

fn default_required_dungeon_count() -> i64 {
    2
}

fn default_required_triforce_pieces() -> i64 {
    3
}

/// Accepts a bool, integer, float, or string slot_data value and
/// normalizes it to an `i64` (bools -> 0/1; strings "true"/"on"/"yes" ->
/// 1, "false"/"off"/"no" -> 0, numeric strings parsed; anything
/// unparseable -> 0), mirroring Python's `_slot_option_enabled`
/// normalization.
fn deserialize_lenient_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Lenient {
        Bool(bool),
        Int(i64),
        Float(f64),
        Str(String),
    }

    Ok(match Lenient::deserialize(deserializer)? {
        Lenient::Bool(b) => b as i64,
        Lenient::Int(i) => i,
        Lenient::Float(f) => f as i64,
        Lenient::Str(s) => {
            let s = s.trim().to_lowercase();
            match s.as_str() {
                "true" | "on" | "yes" => 1,
                "false" | "off" | "no" | "" => 0,
                other => other.parse::<i64>().unwrap_or(0),
            }
        },
    })
}

fn deserialize_u16_keyed_map<'de, D>(deserializer: D) -> Result<HashMap<u16, i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: HashMap<String, i64> = HashMap::deserialize(deserializer)?;
    Ok(raw.into_iter().filter_map(|(k, v)| k.parse::<u16>().ok().map(|k| (k, v))).collect())
}

fn deserialize_goddess_chest_map<'de, D>(
    deserializer: D,
) -> Result<HashMap<i64, (u16, u8)>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: HashMap<String, (u16, u8)> = HashMap::deserialize(deserializer)?;
    Ok(raw.into_iter().filter_map(|(k, v)| k.parse::<i64>().ok().map(|k| (k, v))).collect())
}

fn deserialize_goddess_cube_map<'de, D>(deserializer: D) -> Result<HashMap<i64, u16>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: HashMap<String, u16> = HashMap::deserialize(deserializer)?;
    Ok(raw.into_iter().filter_map(|(k, v)| k.parse::<i64>().ok().map(|k| (k, v))).collect())
}

/// The real item name and owning player name for one `ap_item_info` entry
/// -- see `SlotData::ap_item_info`'s field doc.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ApItemInfo {
    #[serde(default)]
    pub item:   String,
    #[serde(default)]
    pub player: String,
}

/// One `location_to_item_map` entry.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct LocationItem {
    #[serde(default)]
    pub item_id: i64,
    #[serde(default)]
    pub player:  i64,
}

fn deserialize_location_item_map<'de, D>(
    deserializer: D,
) -> Result<HashMap<i64, LocationItem>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: HashMap<String, LocationItem> = HashMap::deserialize(deserializer)?;
    Ok(raw.into_iter().filter_map(|(k, v)| k.parse::<i64>().ok().map(|k| (k, v))).collect())
}

fn deserialize_item_info_map<'de, D>(
    deserializer: D,
) -> Result<HashMap<u16, ApItemInfo>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: HashMap<String, ApItemInfo> = HashMap::deserialize(deserializer)?;
    Ok(raw.into_iter().filter_map(|(k, v)| k.parse::<u16>().ok().map(|k| (k, v))).collect())
}

/// Polls the custom-flag location-check mechanism. Call `poll()` once per
/// loop tick; it returns any AP location codes that should be reported to
/// the server via `client.mark_checked(...)`.
pub struct CustomFlagPoller {
    flag_to_location: HashMap<u16, i64>,
    previous_state:   HashMap<u16, u8>,
    initialized:      bool,
}

const FLAG_ARRAY_BYTES: usize = 26 * 8 * 2; // [[u16; 8]; 26]
/// One page type of the extended (group 1) block: scene indexes 26-29, 4 pages
/// of `[u16; 8]`. `ApExtFlags` is the scene pages followed by the dungeon pages.
const EXT_FLAG_ARRAY_BYTES: usize = 4 * 8 * 2;

impl CustomFlagPoller {
    pub fn new(flag_to_location: HashMap<u16, i64>) -> Self {
        CustomFlagPoller { flag_to_location, previous_state: HashMap::new(), initialized: false }
    }

    pub fn location_count(&self) -> usize {
        self.flag_to_location.len()
    }

    /// Returns newly-checked AP location codes. On the very FIRST call, any
    /// flag that is ALREADY set is also returned — this mirrors the Python
    /// client's "recovered unsent check" behavior for checks completed
    /// while the client wasn't running, rather than silently swallowing
    /// them into the initial baseline. `already_checked` lets the caller
    /// suppress locations it already knows are done (e.g. from the AP
    /// server's own `checked_locations` on connect).
    pub fn poll(
        &mut self,
        mem: &mut impl ProcessMemory,
        root_addr: usize,
        already_checked: &impl Fn(i64) -> bool,
    ) -> Result<Vec<i64>, MemError> {
        if self.flag_to_location.is_empty() {
            return Ok(Vec::new());
        }

        let sceneflags = mem.read_bytes(root_addr + offsets::SCENEFLAGS, FLAG_ARRAY_BYTES)?;
        let dungeonflags = mem.read_bytes(root_addr + offsets::DUNGEONFLAGS, FLAG_ARRAY_BYTES)?;
        // Group 1 flags (pots) live in scene/dungeon indexes 26-29, which
        // AP_IPC_ROOT publishes separately (IPC v10) rather than extending the
        // 26-index arrays above.
        let ext = mem.read_bytes(root_addr + offsets::EXT_FLAGS, EXT_FLAG_ARRAY_BYTES * 2)?;
        let (ext_sceneflags, ext_dungeonflags) = ext.split_at(EXT_FLAG_ARRAY_BYTES);

        let is_first_poll = !self.initialized;
        // Group 2 flags (scene/dungeon indexes 30-33) live in `ext2_flags`.
        let ext2 = mem.read_bytes(root_addr + offsets::EXT2_FLAGS, EXT_FLAG_ARRAY_BYTES * 2)?;
        let (ext2_sceneflags, ext2_dungeonflags) = ext2.split_at(EXT_FLAG_ARRAY_BYTES);
        let mut newly_checked = Vec::new();

        for (&flag_id, &location_code) in &self.flag_to_location {
            let d = custom_flag::decode(flag_id);
            let (array, scene_base) = if d.group2 {
                let arr = if d.is_dungeonflag { ext2_dungeonflags } else { ext2_sceneflags };
                (arr, custom_flag::GROUP2_FIRST_SCENE_INDEX)
            } else {
                match (d.group1, d.is_dungeonflag) {
                    (false, false) => (&sceneflags[..], 0u16),
                    (false, true) => (&dungeonflags[..], 0u16),
                    (true, false) => (ext_sceneflags, custom_flag::GROUP1_FIRST_SCENE_INDEX),
                    (true, true) => (ext_dungeonflags, custom_flag::GROUP1_FIRST_SCENE_INDEX),
                }
            };
            let byte_offset = ((d.scene_index - scene_base) as usize) * 16 + d.array_index * 2;
            let Some(bytes) = array.get(byte_offset..byte_offset + 2) else {
                // Never index out of range on a bad flag id; skip it.
                continue;
            };
            let u16_val = u16::from_le_bytes([bytes[0], bytes[1]]);
            let bit = ((u16_val >> d.bit_index) & 1) as u8;

            let previous = self.previous_state.insert(flag_id, bit);
            if already_checked(location_code) {
                continue;
            }
            match previous {
                None if is_first_poll && bit == 1 => newly_checked.push(location_code),
                Some(0) if bit == 1 => newly_checked.push(location_code),
                _ => {},
            }
        }

        self.initialized = true;
        Ok(newly_checked)
    }
}

// ─── Grass blade flags (16-bit) ────────────────────────────────────────────
//
// A blade flag is 16 bits: bit 15 = flag space (0 scene, 1 dungeon), bits 7-14 =
// save index (34-255 scene, 34-252 dungeon), bits 0-6 = bit within the 128-bit
// page. The bit within a page uses the same convention as `custom_flag`:
// word = bit / 16, bit within the word = bit % 16. This matches the APWorld's
// `blade_flag_to_location` keys and the game's `blade_flags` mirror in ap-ipc.
const BLADE_FIRST_INDEX: u16 = 34;
const BLADE_SCENE_BYTES: usize = (256 - 34) * 16; // 3552: indexes 34-255
const BLADE_DUNGEON_BYTES: usize = (253 - 34) * 16; // 3504: indexes 34-252

/// Reads blade flags from the `blade_flags` mirror and returns the location
/// codes that have just been set. Same first-poll and already-checked rules
/// as `CustomFlagPoller`.
pub struct BladeFlagPoller {
    flag_to_location: HashMap<u16, i64>,
    previous_state:   HashMap<u16, u8>,
    initialized:      bool,
}

impl BladeFlagPoller {
    pub fn new(flag_to_location: HashMap<u16, i64>) -> Self {
        BladeFlagPoller { flag_to_location, previous_state: HashMap::new(), initialized: false }
    }

    pub fn location_count(&self) -> usize {
        self.flag_to_location.len()
    }

    pub fn poll(
        &mut self,
        mem: &mut impl ProcessMemory,
        root_addr: usize,
        already_checked: &impl Fn(i64) -> bool,
    ) -> Result<Vec<i64>, MemError> {
        if self.flag_to_location.is_empty() {
            return Ok(Vec::new());
        }
        let bytes = mem.read_bytes(
            root_addr + offsets::BLADE_FLAGS,
            BLADE_SCENE_BYTES + BLADE_DUNGEON_BYTES,
        )?;
        let (scene, dungeon) = bytes.split_at(BLADE_SCENE_BYTES);
        let is_first_poll = !self.initialized;
        let mut newly_checked = Vec::new();

        for (&flag_id, &location_code) in &self.flag_to_location {
            let is_dungeon = (flag_id >> 15) & 1 == 1;
            let index = (flag_id >> 7) & 0xFF;
            let bit = (flag_id & 0x7F) as usize;
            if index < BLADE_FIRST_INDEX {
                continue;
            }
            let array = if is_dungeon { dungeon } else { scene };
            let byte_offset = ((index - BLADE_FIRST_INDEX) as usize) * 16 + (bit / 16) * 2;
            let Some(word_bytes) = array.get(byte_offset..byte_offset + 2) else {
                continue;
            };
            let word = u16::from_le_bytes([word_bytes[0], word_bytes[1]]);
            let bit_now = ((word >> (bit % 16)) & 1) as u8;

            let previous = self.previous_state.insert(flag_id, bit_now);
            if already_checked(location_code) {
                continue;
            }
            match previous {
                None if is_first_poll && bit_now == 1 => newly_checked.push(location_code),
                Some(0) if bit_now == 1 => newly_checked.push(location_code),
                _ => {},
            }
        }

        self.initialized = true;
        Ok(newly_checked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_data_parses_string_keyed_json() {
        let json = r#"{"custom_flag_to_location": {"5": 2773006, "261": 2773100}}"#;
        let parsed: SlotData = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.custom_flag_to_location.get(&5), Some(&2773006));
        assert_eq!(parsed.custom_flag_to_location.get(&261), Some(&2773100));
    }

    #[test]
    fn slot_data_defaults_when_key_missing() {
        let parsed: SlotData = serde_json::from_str("{}").unwrap();
        assert!(parsed.custom_flag_to_location.is_empty());
        assert!(parsed.goddess_chest_scene_flags.is_empty());
    }

    #[test]
    fn slot_data_parses_goddess_chest_map() {
        let json = r#"{"goddess_chest_scene_flags": {"2773500": [21, 40]}}"#;
        let parsed: SlotData = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.goddess_chest_scene_flags.get(&2773500), Some(&(21, 40)));
    }

    #[test]
    fn slot_data_parses_goddess_cube_story_flags() {
        let json = r#"{"goddess_cube_story_flags": {"2773284": 227, "2773707": 250}}"#;
        let parsed: SlotData = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.goddess_cube_story_flags.get(&2773284), Some(&227));
        assert_eq!(parsed.goddess_cube_story_flags.get(&2773707), Some(&250));
        let empty: SlotData = serde_json::from_str("{}").unwrap();
        assert!(empty.goddess_cube_story_flags.is_empty());
    }

    #[test]
    fn slot_data_parses_ap_item_info_map() {
        let json = r#"{"ap_item_info": {"261": {"item": "Green Rupee", "player": "ShipOfHarkinianPlayer"}}}"#;
        let parsed: SlotData = serde_json::from_str(json).unwrap();
        let entry = parsed.ap_item_info.get(&261).expect("flag 261 present");
        assert_eq!(entry.item, "Green Rupee");
        assert_eq!(entry.player, "ShipOfHarkinianPlayer");
    }
}
