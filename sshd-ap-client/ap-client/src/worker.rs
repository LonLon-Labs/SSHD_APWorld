//! Background worker that bridges the (blocking) emulator-attach /
//! AP_IPC-scan / Archipelago-connection loop to the Iced GUI.
//!
//! # Why the actual work runs on a `std::thread`, not the async task
//! `Subscription::run`/`iced::stream::channel` schedule their closure as
//! a task on Iced's async executor (smol-based here — see the
//! `async-executor`/`async-io` deps this workspace pulls in, not
//! tokio). An async task is expected to yield control via genuine
//! `.await` points; it is NOT expected to call `std::thread::sleep` or
//! any other blocking syscall, because doing so can leave the executor
//! stuck inside that one task's poll forever, unable to deliver
//! anything it already produced — which is exactly what happened the
//! first time this was written with the loop below living directly in
//! an `async fn`: the window rendered fine (rendering is independent),
//! but not even the very first, unconditional log line ever arrived.
//!
//! So the actual attach/scan/poll loop (`run_blocking`, below) is a
//! perfectly ordinary, fully synchronous function running on its own
//! `std::thread::spawn`'d thread, exactly as if this were the
//! `--headless` CLI. It talks to the async world through two channels:
//! commands in via a `futures::channel::mpsc::Receiver<WorkerInput>`
//! (`try_recv` is non-blocking and safe to poll from a plain thread, so
//! nothing changes there), and events out via an
//! `UnboundedSender<WorkerEvent>` (`unbounded_send` is a plain
//! synchronous, non-blocking call — safe from any thread, no executor
//! needed). The `subscription()` closure itself does nothing but
//! forward those events into `output.send(...).await`, which is the
//! only piece of this that actually needs to be async.
//!
//! # One persistent loop, two independent activities
//! Like Archipelago's own Python client, this does NOT wait for the
//! user to press Connect before it starts doing anything: emulator
//! discovery (find the process, attach, scan for `AP_IPC_ROOT`) starts
//! the instant the app launches and keeps retrying forever in the
//! background, completely independent of whether there's an
//! Archipelago server connection yet.
//!
//! The Archipelago server connection is the only thing gated behind a
//! `Connect` command (from the GUI's button, or from the `/connect`
//! command typed into the bar). It's otherwise independent of emulator
//! state — you could in principle be talking to the AP server before
//! the emulator is even found, though nothing gets delivered in-game
//! until it is.
//!
//! Item delivery, all four location-check mechanisms (`locations.rs`'s
//! custom flags, `goddess_chests.rs`, `beedle_shop.rs`,
//! `boss_defeats.rs`), and `check_stats` reporting only run once BOTH
//! sides are ready (emulator attached AND fully connected to the AP
//! server, i.e. `Event::Connected` seen) — this mirrors `main.rs`'s
//! `run_headless` poll loop exactly, just reporting through channel
//! sends instead of `println!`/`eprintln!`.
//!
//! # Command bar
//! `WorkerInput::Command` handles one line typed into the GUI's
//! persistent command bar. `/`-prefixed text is a local command
//! (a small subset of what `SSHDClientCommandProcessor` supports in the
//! Python client — see `handle_command`); anything else, `!`-prefixed
//! server commands included, is sent to the Archipelago server as a
//! chat message via `Client::say`, unmodified — the server, not this
//! client, is what interprets `!hint` and friends.
//!
//! NOTE: like the rest of this workspace (see README.md), this has not
//! been compiled anywhere with a GUI-capable target available, so build
//! it (`cargo build`) and fix whatever comes up before trusting it.
//!
//! # Two log destinations, mirroring the Python client
//! `SSHDClient.py` had a separate, more verbose console/log window
//! alongside its curated main GUI window. This client reproduces that
//! split using the plain terminal/console window this process already
//! opens on Windows alongside the GUI (it's a normal console-subsystem
//! binary):
//! - `log!` sends a `WorkerEvent::Log`, which both lands in the GUI's
//!   own scrolling log panel AND gets echoed to that terminal (see
//!   `gui.rs`'s `push_log`, the single place that echo happens). Use
//!   this for what a player actually wants to see without leaving the
//!   GUI: location checks found, Archipelago server chat/print (which
//!   covers `!hint` and other command replies), connect/disconnect
//!   status, and this app's own command-bar feedback (`handle_command`).
//! - `vlog!` prints straight to stdout — the terminal only, never the
//!   GUI panel. Use this for everything else: emulator discovery,
//!   AP_IPC_ROOT scanning, per-tick poll/IPC errors, item-buffer
//!   bookkeeping, slot_data mapping counts — detail a player doesn't
//!   need cluttering the GUI but that's still useful when troubleshooting
//!   from the terminal.
//! So the terminal ends up showing everything (curated + verbose), and
//! the GUI panel shows only the curated subset — same as before.

use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

use ap_ipc::{
    offsets, ApHintText, AP_IPC_SUPPORTED_VERSION, HINT_ARG_LEN, HINT_RESULT_NONE_LEFT,
    HINT_RESULT_NOT_ENOUGH_POINTS, HINT_RESULT_OK, HINT_STATE_READY, HINT_STATE_REQUESTED,
};
use archipelago_rs::{
    BounceOptions, Client, ClientStatus, Connection, ConnectionOptions, DeathLinkOptions, Error, Event, Print,
};
use std::mem::offset_of;
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, StreamExt};
use iced::stream;
use iced::Subscription;
use process_memory::{find_ap_ipc_root, ProcessMemory, RootSearch, SUPPORTED_EMULATOR_NAMES};

#[cfg(target_os = "linux")]
use process_memory::linux::{find_processes_by_names, LinuxProcessMemory as Backend};
#[cfg(target_os = "macos")]
use process_memory::macos::{find_processes_by_names, MacOsProcessMemory as Backend};
#[cfg(target_os = "windows")]
use process_memory::windows::{find_processes_by_names, WindowsProcessMemory as Backend};

use crate::actorid;
use crate::beedle_shop::BeedleShopPoller;
use crate::bird_statues;
use crate::bow_storyflags::BowStoryflagSync;
use crate::boss_defeats;
use crate::cheat_sync;
use crate::go_mode;
use crate::goal::{self, GoalPoller};
use crate::ipc_requests;
use crate::stages;
use crate::colors::{self, LogSpan};
use crate::delivery::{self, DeliveryTracker};
use crate::goddess_chests::GoddessChestPoller;
use crate::goddess_cubes::GoddessCubePoller;
use crate::item_info;
use crate::items;
use crate::links::{self, LinkMonitor, LinkSignal};
use crate::hints::{self, FiNotes, NoteFlag};
use crate::locations::{ApItemInfo, BladeFlagPoller, CustomFlagPoller, SlotData};

/// Bounce tag for `/kill <SlotName>` requests between SSHD players.
const KILL_TAG: &str = "SSHDKill";

/// Commands the GUI sends into the running worker thread.
#[derive(Debug, Clone)]
pub enum WorkerInput {
    Connect { server: String, slot: String, password: Option<String> },
    Disconnect,
    /// One line typed into the command bar, unmodified — see
    /// `handle_command` for how it's interpreted.
    Command(String),
    /// Drop the current emulator attachment and search again from scratch
    /// (`/rescan`). Only ever produced by `handle_command`.
    RescanEmulator,
}

/// Events the worker thread sends back out to the GUI.
#[derive(Debug, Clone)]
pub enum WorkerEvent {
    /// Sent exactly once, right after the stream starts. Carries the
    /// sender the GUI should hold onto and use for every subsequent
    /// `WorkerInput`.
    Ready(mpsc::Sender<WorkerInput>),
    /// A short, current-state line ("Looking for an emulator...",
    /// "Connected", "Error: ..."). Meant for a single status label.
    Status(String),
    /// A line for the scrolling log/console.
    Log(String),
    /// A server message (item sends, chat, hints, ...) as per-part colored
    /// spans. See `colors.rs`.
    Print(Vec<LogSpan>),
    /// Latest `check_stats` mailbox contents.
    Stats { checked: u16, total: u16 },
    /// The Archipelago connection reached `Event::Connected`.
    Connected,
    /// The AP connection ended (error, or the user hit Disconnect).
    Disconnected,
    /// Something went wrong with the AP connection.
    Error(String),
}

/// Where `run_blocking` (and everything it calls) sends events — a
/// plain, synchronous, thread-safe sender. No executor/async context
/// required to use it, which is the whole point.
type EventSink = mpsc::UnboundedSender<WorkerEvent>;

fn send(output: &EventSink, event: WorkerEvent) {
    let _ = output.unbounded_send(event);
}

macro_rules! log {
    ($output:expr, $($arg:tt)*) => {{ send($output, WorkerEvent::Log(format!($($arg)*))); }};
}

/// Console-only line: printed directly to stdout (this process's plain
/// terminal/console window) but never sent to the GUI's own curated log
/// panel — use for verbose/internal detail (emulator discovery, per-tick
/// poll diagnostics, item-buffer bookkeeping) that would just be noise
/// there. Safe to call from this thread directly (no channel/GUI needed)
/// since `println!` locks stdout internally and this is a plain OS
/// thread. See `gui.rs`'s `push_log` for where curated (`log!`) lines
/// get their own echo to the same terminal — together these two give
/// the terminal window everything, and the GUI panel only the curated
/// subset, mirroring the Python client's separate, more verbose console
/// window.
macro_rules! vlog {
    ($($arg:tt)*) => {{ println!($($arg)*); }};
}

/// Per-session state for the four location-check mechanisms plus item
/// delivery — everything that needs a full reset on each new `Connect`,
/// bundled so `start_connection` can reset it in one assignment instead
/// of a growing parameter list.
struct SyncState {
    /// Crash-safe item delivery position + in-flight tracking (see delivery.rs).
    delivery:             DeliveryTracker,
    /// Keeps the bow textbox storyflags in line with the bow item flags (see bow_storyflags.rs).
    bow_flags:            BowStoryflagSync,
    location_poller:      Option<CustomFlagPoller>,
    blade_poller:         Option<BladeFlagPoller>,
    goddess_chest_poller: Option<GoddessChestPoller>,
    goddess_cube_poller:  Option<GoddessCubePoller>,
    // Beedle's shop needs no slot_data (its 10-entry table is hardcoded),
    // so it's always present rather than an `Option`.
    beedle_poller:        BeedleShopPoller,
    // Victory detection (see goal.rs): polls the goal storyflag for the slot's
    // `option_goal`, then reports the goal location + CLIENT_GOAL exactly once.
    goal_poller:          GoalPoller,
    goal_type:            i64,
    goal_sent:            bool,
    // Cheat toggles from slot_data, kept around (rather than only being
    // used once at `Event::Connected`) so they can be applied on a LATER
    // tick once the emulator is found, if it wasn't found yet at the
    // moment `Event::Connected` fired -- the AP_IPC_ROOT scan can take a
    // little while, and there's no reason a slow-to-attach emulator
    // should mean cheats silently never get applied for the whole
    // session. `None` once cheats have been successfully applied (or if
    // no `Event::Connected` has arrived yet this session).
    pending_cheat_slot_data: Option<SlotData>,
    // AP item-info entries (item/player names for textbox display) from
    // slot_data, kept around for the same reason as
    // `pending_cheat_slot_data` above -- retried on a later tick if the
    // emulator wasn't found yet at `Event::Connected`. `None` once
    // successfully written (or if no `Event::Connected` has arrived yet
    // this session).
    pending_item_info: Option<std::collections::HashMap<u16, ApItemInfo>>,
    // The item-info map for the CURRENT connection, kept for the whole
    // session (unlike `pending_item_info`, which is cleared once written)
    // so it can be periodically refreshed, re-written after the emulator
    // re-attaches, and verified against what's actually in game memory.
    item_info_live: Option<std::collections::HashMap<u16, ApItemInfo>>,
    // Grass blade names (IPC v17). `blade_names_live` keeps the session's slot_data
    // so the names can be re-written after a re-attach; `pending_blade_names` is the
    // retry queue, same pattern as `pending_item_info`.
    blade_names_live: Option<SlotData>,
    pending_blade_names: Option<SlotData>,
    item_info_last_refresh: Instant,
    // Set after every successful (re)write; the next tick reads the table
    // back from the game and logs whether it actually landed.
    item_info_verify_pending: bool,
    // Client tags we've told the server about (mirrors Python's
    // `ctx.tags`). `archipelago_rs` doesn't expose the client's own tags,
    // and `update_connection` REPLACES them, so `/deathlink` and
    // `/breathlink` toggle membership here and resend the whole set.
    active_tags: HashSet<String>,
    // Server hint messages seen this session, for `/hints`. Each entry is
    // (key, full text) where key is the text minus its trailing
    // "(found)"/"(not found)" status, so a status change replaces the old
    // entry instead of adding a duplicate.
    hints: Vec<(String, String)>,
    // Watches Link's health/stamina (via AP_IPC_ROOT.player_vitals) and
    // guards against echoing our own DeathLink/BreathLink back at us.
    link_monitor: LinkMonitor,
    // Whether `/kill <SlotName>` is allowed for this seed (host.yaml
    // `sshd_options.allow_kill_other_players`, read from slot_data on connect).
    kill_others_allowed: bool,
    // Last time the check counts were written to `AP_IPC_ROOT.check_stats`
    // (what the game's in-game help menu displays). Throttled since it
    // clones/unions the checked-location sets.
    check_stats_last_write: Option<Instant>,
    // Locations a poller reported in one burst larger than `CHECK_BURST_LIMIT`.
    // They are NOT sent to the server automatically (a burst like that has come
    // from reading a stale/garbage AP_IPC_ROOT while the emulator restarted the
    // game); `/accept_checks` sends them if they turn out to be real.
    held_checks: Vec<i64>,
    accept_held: bool,
    // Fi Notes: hints about locations in this player's own world (hints.rs).
    fi_notes: FiNotes,
    // Locations we've already asked the server to hint, so a stone never repeats one.
    hinted_locations: HashSet<i64>,
    // A stone hint we requested and are waiting on the server to echo back.
    stone_wait: Option<StoneWait>,
    // Bumped on every stone pick so consecutive picks get different seeds.
    hint_counter: u64,
    // Last location / position pushed to DataStorage by the tracker sync.
    // `None` forces a push (set on connect).
    tracker_location_last: Option<(String, i64, i64, i64)>,
    tracker_position_last: Option<[f32; 3]>,
    // When the position key was last written, for the 100 ms write interval.
    tracker_position_at: Option<Instant>,
    // Entrance pairs already sent to DataStorage this connection, so each is sent once.
    entrance_discovered: HashSet<(String, String)>,
    // Set by a successful /warp. The next location change inside the window is the
    // warp, not an exit, so it is not paired.
    warp_suppress_until: Option<Instant>,
    // seq of the last game exit record seen at a location change (IPC v20+).
    exit_seq_at_last_location: Option<u32>,
    // seq of the last triggerEntrance call that was processed (IPC v21+). Each call is handled once.
    entrance_seq_processed: u32,
    // Destination stage of the last processed triggerEntrance call: where the player is now.
    last_dest_stage: Option<String>,
    // A transition waiting for its destination room before the arrival can be named.
    pending_transition: Option<PendingTransition>,
    // /datastorage reads waiting for the server's Retrieved reply.
    pending_gets: Vec<PendingDatastoreGet>,
}

/// Minimum gap between tracker position writes to DataStorage.
const TRACKER_POSITION_INTERVAL: Duration = Duration::from_millis(100);

/// A transition whose arrival can't be named yet, because the game hasn't shown the destination room.
struct PendingTransition {
    exit: String,
    dest_stage: String,
    dest_entrance: i64,
    since: Instant,
}

/// How long a transition waits for the game to show its destination room.
const TRANSITION_ROOM_TIMEOUT: Duration = Duration::from_secs(10);

/// A `/datastorage` read that has been sent and is waiting for the server's reply.
struct PendingDatastoreGet {
    keys: Vec<String>,
    reply: oneshot::Receiver<Result<HashMap<String, serde_json::Value>, Error>>,
    asked_at: Instant,
}

/// Suffixes of every DataStorage key this client reads or writes, per seed + slot
/// (`sshd_rs_{seed}_{slot}_<suffix>`). The server can't list keys, so `/datastorage list`
/// reads these. Add a new suffix here whenever the client starts using a new key.
const DATASTORAGE_SUFFIXES: &[&str] = &[
    "delivery_index",
    "entrance_start_spawn",
    "entrance_discoveries",
    "tracker_location",
    "tracker_position",
];

/// Longest value printed on one line by `/datastorage list`.
const DATASTORAGE_LINE_CAP: usize = 300;

/// How long a `/datastorage` read waits for the server before it gives up.
const DATASTORAGE_GET_TIMEOUT: Duration = Duration::from_secs(15);

/// How long after a /warp the next location change is treated as the warp itself.
const WARP_SUPPRESS_TRANSITIONS: Duration = Duration::from_secs(15);

/// Most locations a single poll may newly report before it is held back as
/// suspicious. Real play finds a handful at once at most.
const CHECK_BURST_LIMIT: usize = 60;

/// After the emulator is lost, wait this long before searching again. The
/// old emulator process can linger for a moment while it closes, so an
/// immediate search keeps finding the same dying process.
const EMULATOR_RETRY_DELAY: Duration = Duration::from_secs(5);

/// True if `root_addr` still holds the live `AP_IPC_ROOT`. A plain "can I read
/// a byte there" test is not enough: when the emulator restarts the game, the
/// old address usually stays mapped but holds stale or reused memory, which
/// the pollers then happily read as (garbage) flags.
fn root_is_live(mem: &mut impl ProcessMemory, root_addr: usize) -> bool {
    match mem.read_bytes(root_addr + offsets::MAGIC, ap_ipc::AP_IPC_MAGIC.len()) {
        Ok(bytes) => bytes.as_slice() == ap_ipc::AP_IPC_MAGIC.as_slice(),
        Err(_) => false,
    }
}

impl SyncState {
    fn new() -> Self {
        SyncState {
            delivery:             DeliveryTracker::new(),
            bow_flags:            BowStoryflagSync::new(),
            location_poller:      None,
            blade_poller:         None,
            goddess_chest_poller: None,
            goddess_cube_poller:  None,
            beedle_poller:        BeedleShopPoller::new(),
            goal_poller:          GoalPoller::new(),
            goal_type:            0,
            goal_sent:            false,
            pending_cheat_slot_data: None,
            pending_item_info: None,
            blade_names_live: None,
            pending_blade_names: None,
            item_info_live: None,
            item_info_last_refresh: Instant::now(),
            item_info_verify_pending: false,
            active_tags: HashSet::from(["AP".to_string()]),
            hints: Vec::new(),
            link_monitor: LinkMonitor::new(),
            kill_others_allowed: false,
            check_stats_last_write: None,
            held_checks: Vec::new(),
            accept_held: false,
            fi_notes: FiNotes::new(),
            hinted_locations: HashSet::new(),
            stone_wait: None,
            hint_counter: 0,
            tracker_location_last: None,
            tracker_position_last: None,
            tracker_position_at: None,
            entrance_discovered: HashSet::new(),
            warp_suppress_until: None,
            exit_seq_at_last_location: None,
            entrance_seq_processed: 0,
            last_dest_stage: None,
            pending_transition: None,
            pending_gets: Vec::new(),
        }
    }
}

/// The `Subscription` the GUI adds in its `subscription()` method. Runs
/// for the whole lifetime of the app. Everything here is non-blocking:
/// it spawns the real worker thread once, then just forwards whatever
/// that thread sends into `output.send(...).await`.
pub fn subscription() -> Subscription<WorkerEvent> {
    Subscription::run(|| {
        stream::channel(100, |mut output| async move {
            let (input_tx, input_rx) = mpsc::channel::<WorkerInput>(32);
            let (event_tx, mut event_rx) = mpsc::unbounded::<WorkerEvent>();

            if output.send(WorkerEvent::Ready(input_tx)).await.is_err() {
                return;
            }

            thread::spawn(move || run_blocking(input_rx, event_tx));

            while let Some(event) = event_rx.next().await {
                if output.send(event).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// The one persistent, fully synchronous loop described in the module
/// docs above. Runs on its own `std::thread`.
fn run_blocking(mut input: mpsc::Receiver<WorkerInput>, output: EventSink) {
    // Emulator side: `None` while searching; `Some((mem, root_addr))` once
    // attached and `AP_IPC_ROOT` has been found.
    let mut emulator: Option<(Backend, usize)> = None;
    // Prevents re-logging "still searching" every ~16ms tick; reset
    // whenever the search outcome changes.
    let mut emulator_search_logged = false;
    // Emulator discovery is throttled (a process snapshot + full memory scan
    // per candidate is far too heavy to repeat every ~16ms tick), and the
    // last problem summary is remembered so a CHANGED failure reason is
    // still logged instead of only ever the first one.
    let mut last_discovery: Option<Instant> = None;
    let mut last_search_msg = String::new();
    // Per-emulator-pid memory of the AP_IPC_ROOT search: every address where the
    // marker was seen, so retries and re-attaches re-probe those instead of
    // rescanning the whole process (see `process_memory::find_ap_ipc_root`).
    let mut root_searches: HashMap<i64, RootSearch> = HashMap::new();
    // Earliest time a new emulator search may start after the emulator was lost.
    let mut emulator_retry_at: Option<Instant> = None;

    // Archipelago side: `None` until a `Connect` (button or command)
    // arrives; `ap_connected` only flips true once `Event::Connected`
    // is actually seen (a fresh `Connection` isn't connected yet).
    let mut connection: Option<Connection<SlotData>> = None;
    let mut ap_connected = false;
    let mut sync = SyncState::new();
    // This client's slot name, used by `colors.rs` to highlight "you"
    // differently from other players in server messages.
    let mut own_name = String::new();
    // AP location codes already reported to the server (via
    // mark_checked) by ANY of the four check mechanisms, so none of them
    // re-poll or re-report something another one already handled.
    let mut reported_locations: HashSet<i64> = HashSet::new();
    // Last seed-gate state (None until first read), so changes are logged once.
    let mut last_seed_gate: Option<crate::SeedStatus> = None;

    vlog!("Looking for a supported emulator ({SUPPORTED_EMULATOR_NAMES:?})...");

    loop {
        // ── Drain any commands from the GUI ──────────────────────────
        while let Ok(input_msg) = input.try_recv() {
            match input_msg {
                WorkerInput::Connect { server, slot, password } => {
                    own_name = slot.clone();
                    start_connection(
                        server,
                        slot,
                        password,
                        &mut connection,
                        &mut ap_connected,
                        &mut sync,
                        &mut reported_locations,
                        &output,
                    );
                },
                WorkerInput::Disconnect => {
                    do_disconnect(&mut connection, &mut ap_connected, &output);
                },
                WorkerInput::RescanEmulator => {
                    emulator = None;
                    emulator_search_logged = false;
                    root_searches.clear();
                    emulator_retry_at = None;
                },
                WorkerInput::Command(text) => {
                    if let Some(follow_up) = handle_command(
                        &text,
                        &mut connection,
                        ap_connected,
                        &mut emulator,
                        &mut sync,
                        &reported_locations,
                        &output,
                    ) {
                        match follow_up {
                            WorkerInput::RescanEmulator => {
                                emulator = None;
                                emulator_search_logged = false;
                                root_searches.clear();
                                emulator_retry_at = None;
                            },
                            WorkerInput::Connect { server, slot, password } => {
                                own_name = slot.clone();
                                start_connection(
                                    server,
                                    slot,
                                    password,
                                    &mut connection,
                                    &mut ap_connected,
                                    &mut sync,
                                    &mut reported_locations,
                                    &output,
                                );
                            },
                            WorkerInput::Disconnect => {
                                do_disconnect(&mut connection, &mut ap_connected, &output);
                            },
                            WorkerInput::Command(_) => {}, // handle_command never returns this
                        }
                    }
                },
            }
        }

        // ── Emulator discovery (always running, independent of AP) ───
        if emulator.is_none()
            && last_discovery.map_or(true, |t| t.elapsed() >= Duration::from_secs(2))
            && emulator_retry_at.map_or(true, |t| Instant::now() >= t)
        {
            last_discovery = Some(Instant::now());
            if !emulator_search_logged {
                last_search_msg.clear();
            }
            // Try EVERY matching process, not just the first one listed: a
            // launcher/updater/leftover with a matching name, or an emulator
            // instance without the mod loaded, shouldn't block the right one.
            let candidates = find_processes_by_names(SUPPORTED_EMULATOR_NAMES);
            root_searches.retain(|pid, _| candidates.iter().any(|(p, _)| *p as i64 == *pid));
            let mut problems: Vec<String> = Vec::new();
            for (pid, proc_name) in &candidates {
                match Backend::attach(*pid as _) {
                    Ok(mut mem) => {
                        // Only narrate the first attempt of a search; retries every
                        // 2s would otherwise repeat this for as long as the mod isn't loaded.
                        if !emulator_search_logged {
                            vlog!("Found emulator process {proc_name} (pid {pid}). Attaching...");
                            vlog!(
                                "Looking for AP_IPC_ROOT (guest-RAM mappings first; the first copy the game is actually updating wins)..."
                            );
                        }
                        let search = root_searches.entry(*pid as i64).or_insert_with(RootSearch::new);
                        let scans_before = search.scan_count();
                        let candidates_before = search.candidates().len();
                        let found = find_ap_ipc_root(&mut mem, search);
                        if search.scan_count() != scans_before
                            && (scans_before == 0 || search.candidates().len() != candidates_before)
                        {
                            let (bytes, took) = search.last_scan_summary();
                            vlog!(
                                "AP_IPC_ROOT scan: {} MiB read in {:.1}s, {} marker copy/copies seen.",
                                bytes / (1024 * 1024),
                                took.as_secs_f32(),
                                search.candidates().len()
                            );
                        }
                        match found {
                            Ok(root_addr) => {
                                vlog!("Found AP_IPC_ROOT at {root_addr:#x}");
                                match mem.read_bytes(root_addr + offsets::VERSION, 2) {
                                    Ok(bytes) => {
                                        let version = u16::from_le_bytes(bytes.try_into().unwrap());
                                        if version != AP_IPC_SUPPORTED_VERSION {
                                            log!(
                                                &output,
                                                "WARNING: game reports AP_IPC layout version {version}, \
                                                 this client expects {AP_IPC_SUPPORTED_VERSION}."
                                            );
                                        }
                                    },
                                    Err(e) => log!(&output, "WARNING: failed to read AP_IPC version: {e}"),
                                }
                                // A (re)attach means the game may have restarted with a
                                // blank table -- queue a fresh write of the item info.
                                if ap_connected {
                                    if let Some(live) = sync.item_info_live.as_ref() {
                                        sync.pending_item_info = Some(live.clone());
                                        sync.pending_blade_names = sync.blade_names_live.clone();
                                        sync.item_info_verify_pending = true;
                                    }
                                    // The game process is new, so its cheat flags are back to off.
                                    sync.pending_cheat_slot_data = sync.blade_names_live.clone();
                                }
                                // Fresh game process: anything not in its save is gone.
                                sync.delivery.game_lost();
                                emulator = Some((mem, root_addr));
                                emulator_search_logged = false;
                                break;
                            },
                            Err(e) => problems.push(format!(
                                "{proc_name} (pid {pid}): {e} — is Skyward Sword HD running with the mod loaded?"
                            )),
                        }
                    },
                    Err(e) => problems.push(format!(
                        "{proc_name} (pid {pid}): failed to attach: {e}"
                    )),
                }
            }
            if emulator.is_none() {
                let msg = if candidates.is_empty() {
                    format!(
                        "No supported emulator found ({SUPPORTED_EMULATOR_NAMES:?}). Please start your emulator."
                    )
                } else {
                    format!(
                        "Found {} supported emulator process(es) but couldn't use any:\n  {}",
                        candidates.len(),
                        problems.join("\n  ")
                    )
                };
                if msg != last_search_msg {
                    vlog!("{msg}");
                    last_search_msg = msg;
                }
                emulator_search_logged = true;
            }
        } else if let Some((mem, root_addr)) = emulator.as_mut() {
            // Cheap liveness check — if this fails, assume the emulator
            // closed (or the game/mod isn't there anymore) and go back
            // to searching.
            if !root_is_live(mem, *root_addr) {
                log!(&output, "WARNING: Lost connection to the emulator (the game closed or restarted). Searching again in {} seconds...", EMULATOR_RETRY_DELAY.as_secs());
                sync.delivery.game_lost();
                emulator = None;
                emulator_search_logged = false;
                emulator_retry_at = Some(Instant::now() + EMULATOR_RETRY_DELAY);
            }
        }

        // Print any /datastorage replies that have arrived.
        poll_datastorage_replies(&mut sync.pending_gets, &output);

        // ── Archipelago connection events ────────────────────────────
        if let Some(conn) = connection.as_mut() {
            for event in conn.update() {
                match event {
                    Event::Connected => {
                        send(&output, WorkerEvent::Status("Connected".to_string()));
                        log!(&output, "[AP] Connected.");
                        ap_connected = true;
                        // Force a fresh tracker location/position push for this slot.
                        sync.tracker_location_last = None;
                        sync.tracker_position_last = None;
                        sync.tracker_position_at = None;
                        send(&output, WorkerEvent::Connected);
                        // Tags the slot options ask for (DeathLink / BreathLink).
                        let mut want_tags: Vec<&'static str> = Vec::new();
                        if let Some(client) = conn.client() {
                            let slot_data = client.slot_data();

                            sync.goal_type = slot_data.option_goal;
                            sync.kill_others_allowed = slot_data.option_allow_kill_other_players != 0;
                            vlog!(
                                "[AP] Goal: {} (storyflag {}).",
                                goal::goal_name(sync.goal_type),
                                goal::goal_storyflag(sync.goal_type)
                            );

                            let custom_flags = slot_data.custom_flag_to_location.clone();
                            vlog!(
                                "[AP] Loaded {} custom-flag location mappings from slot_data.",
                                custom_flags.len()
                            );
                            sync.location_poller = Some(CustomFlagPoller::new(custom_flags));

                            let blade_flags = slot_data.blade_flag_to_location.clone();
                            if blade_flags.is_empty() {
                                sync.blade_poller = None;
                            } else {
                                vlog!(
                                    "[AP] Loaded {} blade-flag location mappings from slot_data.",
                                    blade_flags.len()
                                );
                                sync.blade_poller = Some(BladeFlagPoller::new(blade_flags));
                            }

                            let goddess_chests = slot_data.goddess_chest_scene_flags.clone();
                            vlog!(
                                "[AP] Loaded {} goddess chest location mappings from slot_data.",
                                goddess_chests.len()
                            );
                            sync.goddess_chest_poller = Some(GoddessChestPoller::new(goddess_chests));

                            let goddess_cubes = slot_data.goddess_cube_story_flags.clone();
                            vlog!(
                                "[AP] Loaded {} goddess cube location mappings from slot_data.",
                                goddess_cubes.len()
                            );
                            // The game hands out a decoupled cube's item itself (item-get
                            // animation), so own-world items from these locations must not
                            // be delivered a second time when the server echoes them back.
                            let mut native_locations: std::collections::HashSet<i64> =
                                goddess_cubes.keys().copied().collect();
                            // Same for Bird Statues Give Items: the game gives the item
                            // itself when the statue is touched.
                            if slot_data.option_bird_statues_give_items != 0 {
                                native_locations.extend(bird_statues::location_codes());
                            }
                            sync.delivery.set_native_locations(
                                native_locations,
                                client.this_player().slot() as i64,
                            );
                            sync.goddess_cube_poller = Some(GoddessCubePoller::new(goddess_cubes));


                            // Seed `reported_locations` with whatever the server already
                            // knows we've checked (e.g. from a previous session). Without
                            // this, each poller's own "recover pre-existing progress on the
                            // first poll" logic (see e.g. BeedleShopPoller::poll) treats
                            // those same locations as newly checked all over again and
                            // re-reports them via `mark_checked`, even though the server
                            // already has them -- this is what was causing already-checked
                            // Beedle's Airshop purchases to get "re-found" on every
                            // reconnect.
                            let already_known: Vec<i64> =
                                client.checked_locations().map(|loc| loc.id()).collect();
                            vlog!(
                                "[AP] Server already knows {} location(s) are checked.",
                                already_known.len()
                            );
                            reported_locations.extend(already_known);

                            // Stash a clone of slot_data so cheats can be (re)applied on
                            // a later tick once the emulator is found, if it isn't found
                            // yet right this instant -- the AP_IPC_ROOT scan can take a
                            // little while, and there's no reason a slow-to-attach
                            // emulator should mean cheats silently never get applied for
                            // the whole session. See the "Sync with the game" section
                            // below, which retries this every tick until it succeeds.
                            sync.pending_cheat_slot_data = Some(slot_data.clone());
                            let game_item_info = slot_data.item_info_for_game();
                            sync.pending_item_info = Some(game_item_info.clone());
                            sync.blade_names_live = Some(slot_data.clone());
                            sync.pending_blade_names = sync.blade_names_live.clone();
                            sync.item_info_live = Some(game_item_info);
                            sync.item_info_last_refresh = Instant::now();
                            sync.item_info_verify_pending = true;
                            // Fresh connection: restart the link monitor's grace period.
                            sync.link_monitor = LinkMonitor::new();
                            if slot_data.option_death_link != 0 {
                                want_tags.push("DeathLink");
                            }
                            if slot_data.option_breath_link != 0 {
                                want_tags.push("BreathLink");
                            }
                            if let Some((mem, root_addr)) = emulator.as_mut() {
                                match cheat_sync::apply_cheat_flags(mem, *root_addr, slot_data) {
                                    Ok(active) => {
                                        if !active.is_empty() {
                                            vlog!(
                                                "[AP] Active cheats from slot_data: {}",
                                                active.join(", ")
                                            );
                                        }
                                        sync.pending_cheat_slot_data = None;
                                    },
                                    Err(e) => log!(
                                        &output,
                                        "[IPC] failed to apply cheat flags from slot_data: {e}"
                                    ),
                                }

                                match item_info::write_item_info_table(
                                    mem,
                                    *root_addr,
                                    &slot_data.item_info_for_game(),
                                ) {
                                    Ok(count) => {
                                        vlog!(
                                            "[AP] Wrote {count} AP item info entries for \
                                             textbox display."
                                        );
                                        sync.pending_item_info = None;
                                    },
                                    Err(e) => log!(
                                        &output,
                                        "[IPC] failed to write AP item info table: {e}"
                                    ),
                                }
                            } else {
                                vlog!(
                                    "[AP] Emulator not found yet -- slot_data cheat toggles \
                                     and AP item info will be applied as soon as it's found."
                                );
                            }
                        }
                        // Tracker: publish the starting spawn (connection string) for this seed + slot.
                        if let Some(client) = conn.client_mut() {
                            let spawn = client.slot_data().entrance_start_spawn.clone();
                            if let Some(spawn) = spawn {
                                let seed = client.seed_name().to_string();
                                let slot = client.this_player().name().to_string();
                                let key = format!("sshd_rs_{seed}_{slot}_entrance_start_spawn");
                                match client.set(key.clone(), serde_json::Value::String(spawn.clone()), false) {
                                    Ok(()) => vlog!("[Tracker] Start spawn published to DataStorage: {key} = {spawn}"),
                                    Err(e) => vlog!("[Tracker] start spawn push failed: {e}"),
                                }
                            } else {
                                vlog!("[Tracker] No randomized starting spawn in slot data; nothing published.");
                            }
                        }
                        // Load the stored "safe" delivery index; item delivery waits for it.
                        if let Some(client) = conn.client_mut() {
                            sync.delivery.begin(client);
                        }
                        if !want_tags.is_empty() {
                            for t in &want_tags {
                                sync.active_tags.insert(t.to_string());
                            }
                            if let Some(client) = conn.client_mut() {
                                match client.update_connection(
                                    None,
                                    Some(sync.active_tags.iter().map(|t| t.as_str())),
                                ) {
                                    Ok(()) => log!(&output, "[AP] Enabled tags from slot options: {}", want_tags.join(", ")),
                                    Err(e) => log!(&output, "[AP] Failed to enable link tags: {e}"),
                                }
                            }
                        }
                    },
                    Event::DeathLink { source, cause, .. } => {
                        let alias = conn
                            .client()
                            .map(|c| c.this_player().alias().to_string())
                            .unwrap_or_default();
                        // Ignore our own DeathLink (echo) and anything while the tag is off.
                        if sync.active_tags.contains("DeathLink")
                            && source != alias
                            && source != own_name
                            && !sync.link_monitor.death_sent_recently()
                        {
                            let why = cause.unwrap_or_else(|| format!("{source} died."));
                            log!(&output, "[DeathLink] {why}");
                            match emulator.as_mut() {
                                Some((mem, root_addr)) => match links::request_kill(mem, *root_addr) {
                                    Ok(()) => sync.link_monitor.note_kill_requested(),
                                    Err(e) => log!(&output, "[DeathLink] failed to kill Link: {e}"),
                                },
                                None => log!(&output, "[DeathLink] emulator not attached; can't kill Link."),
                            }
                        }
                    },
                    Event::Bounce { tags, data, .. } => {
                        // /kill <SlotName> from another SSHD player: only the named
                        // player acts, and only if the host allowed it for this seed.
                        let is_kill = tags
                            .as_ref()
                            .is_some_and(|t| t.iter().any(|x| x.as_str() == KILL_TAG));
                        if is_kill && sync.kill_others_allowed {
                            let my_alias = conn
                                .client()
                                .map(|c| c.this_player().alias().to_string())
                                .unwrap_or_default();
                            let field = |k: &str| {
                                data.as_ref().and_then(|d| d.get(k)).and_then(|v| v.as_str()).map(str::to_string)
                            };
                            let target = field("target").unwrap_or_default();
                            let source = field("source").unwrap_or_else(|| "Someone".to_string());
                            if target == my_alias && source != my_alias {
                                log!(&output, "[Kill] {source} killed you.");
                                match emulator.as_mut() {
                                    Some((mem, root_addr)) => {
                                        if let Err(e) = links::request_kill(mem, *root_addr) {
                                            log!(&output, "[Kill] failed to kill Link: {e}");
                                        }
                                    },
                                    None => log!(&output, "[Kill] emulator not attached; can't kill Link."),
                                }
                            }
                        }
                        let is_breath = tags
                            .as_ref()
                            .is_some_and(|t| t.iter().any(|x| x.as_str() == "BreathLink"));
                        if is_breath && sync.active_tags.contains("BreathLink") {
                            let alias = conn
                                .client()
                                .map(|c| c.this_player().alias().to_string())
                                .unwrap_or_default();
                            let field = |k: &str| {
                                data.as_ref().and_then(|d| d.get(k)).and_then(|v| v.as_str()).map(str::to_string)
                            };
                            let source = field("source").unwrap_or_else(|| "Someone".to_string());
                            if source != alias && source != own_name && !sync.link_monitor.breath_sent_recently() {
                                let why = field("cause").unwrap_or_else(|| format!("{source} ran out of breath."));
                                log!(&output, "[BreathLink] {why}");
                                match emulator.as_mut() {
                                    Some((mem, root_addr)) => match links::request_drain(mem, *root_addr) {
                                        Ok(()) => sync.link_monitor.note_drain_requested(),
                                        Err(e) => log!(&output, "[BreathLink] failed to drain stamina: {e}"),
                                    },
                                    None => log!(&output, "[BreathLink] emulator not attached; can't drain stamina."),
                                }
                            }
                        }
                    },
                    Event::Print(print) => {
                        if let Print::Hint { item, .. } = &print {
                            // Fi Notes: hints about progression or useful items in our own world.
                            let own_slot = conn.client().map(|c| c.this_player().slot());
                            if own_slot == Some(item.sender().slot()) && (item.is_progression() || item.is_useful()) {
                                let location_id = item.location().id();
                                sync.fi_notes.record(location_id);
                                // The note's save flag is what keeps it across reloads.
                                if let (Some(client), Some((mem, root_addr))) = (conn.client(), emulator.as_mut()) {
                                    if let Some(note) = client.slot_data().note_flags.iter().find(|n| n.location_id == location_id) {
                                        if let Err(e) = set_note_flag(mem, *root_addr, note.flag_id) {
                                            log!(&output, "[Hint] Failed to record a Fi note: {e}");
                                        }
                                    }
                                }
                            }
                            // A stone is waiting on this hint: show its text now.
                            if let Some(wait) = sync.stone_wait {
                                if item.location().id() == wait.location_id
                                    && item.sender().slot() == wait.owner_slot
                                {
                                    sync.stone_wait = None;
                                    let args = [
                                        item.receiver().alias().to_string(),
                                        item.item().name().to_string(),
                                        format!("{} ({})", item.location().name(), item.sender().alias()),
                                    ];
                                    match emulator.as_mut() {
                                        Some((mem, root_addr)) => {
                                            if let Err(e) = write_stone_result(mem, *root_addr, HINT_RESULT_OK, Some(args)) {
                                                log!(&output, "[Hint] Failed to show the stone text: {e}");
                                            }
                                        },
                                        None => log!(&output, "[Hint] Emulator not attached; the stone will time out."),
                                    }
                                }
                            }
                        }
                        let print_spans = colors::print_to_spans(&print, &own_name);
                        // Remember server hint messages for `/hints`.
                        let plain: String = print_spans.iter().map(|s| s.text.as_str()).collect();
                        if plain.starts_with("[Hint]") {
                            record_hint(&mut sync.hints, plain);
                        }
                        let mut spans = vec![LogSpan::plain("[AP] ")];
                        spans.extend(print_spans);
                        send(&output, WorkerEvent::Print(spans));
                    },
                    Event::Error(err) => {
                        // `Error::Elsewhere` is a placeholder archipelago_rs uses when the
                        // real error has already been stashed in `Connection::state()`
                        // (see `Connection::update`'s docs) -- printing `err` directly
                        // here is exactly how "a full error is available elsewhere" ends
                        // up in the log/GUI instead of the actual connection failure.
                        // Fetch the real error from the connection's state in that case;
                        // for the non-fatal, recoverable errors that already carry the
                        // real error (e.g. `Error::ProtocolError`), use it as-is.
                        let message = if matches!(err, Error::Elsewhere) {
                            conn.err().to_string()
                        } else {
                            err.to_string()
                        };
                        log!(&output, "[AP] Error: {message}");
                        send(&output, WorkerEvent::Error(message));
                    },
                    _ => {},
                }
            }
        }

        // ── Sync with the game, only once both sides are ready ───────
        if ap_connected {
            if let (Some((mem, root_addr)), Some(conn)) = (emulator.as_mut(), connection.as_mut()) {
                let root_addr = *root_addr;

                // Retry applying cheat toggles from slot_data if they couldn't be
                // applied yet (the emulator wasn't found/attached at the moment
                // `Event::Connected` fired, or the write failed transiently). Runs
                // every tick until it succeeds, then `pending_cheat_slot_data` is
                // cleared so this becomes a no-op for the rest of the session.
                if let Some(slot_data) = sync.pending_cheat_slot_data.take() {
                    match cheat_sync::apply_cheat_flags(mem, root_addr, &slot_data) {
                        Ok(active) => {
                            if !active.is_empty() {
                                vlog!("[AP] Active cheats from slot_data: {}", active.join(", "));
                            }
                        },
                        Err(e) => {
                            vlog!("[IPC] failed to apply cheat flags from slot_data: {e}");
                            // Put it back so the next tick retries.
                            sync.pending_cheat_slot_data = Some(slot_data);
                        },
                    }
                }

                // Same retry pattern as `pending_cheat_slot_data` above, for the
                // AP item-info table (see `item_info.rs`).
                if let Some(item_info_map) = sync.pending_item_info.take() {
                    match item_info::write_item_info_table(mem, root_addr, &item_info_map) {
                        Ok(count) => {
                            vlog!("[AP] Wrote {count} AP item info entries for textbox display.");
                        },
                        Err(e) => {
                            vlog!("[IPC] failed to write AP item info table: {e}");
                            sync.pending_item_info = Some(item_info_map);
                        },
                    }
                }

                // Grass blade names (IPC v17): same retry-until-written pattern as the
                // item info above. The game reads these only at blade pickup.
                if let Some(blade_data) = sync.pending_blade_names.take() {
                    match item_info::write_blade_names_from_slot_data(mem, root_addr, &blade_data) {
                        Ok(count) => {
                            if count > 0 {
                                vlog!("[AP] Wrote {count} grass blade name entries.");
                            }
                        },
                        Err(e) => {
                            vlog!("[IPC] failed to write blade names: {e}");
                            sync.pending_blade_names = Some(blade_data);
                        },
                    }
                }

                // Item-info table upkeep, once the initial write has succeeded
                // (`pending_item_info` is None): verify it landed, then mirror the
                // Python client's ~5 s count refresh so a stale/zero count can't
                // linger and turn every textbox back into the generic fallback.
                if sync.pending_item_info.is_none() {
                    if let Some(live) = sync.item_info_live.as_ref() {
                        if !live.is_empty() {
                            if sync.item_info_verify_pending {
                                sync.item_info_verify_pending = false;
                                match item_info::verify_item_info_table(mem, root_addr, live) {
                                    Ok(r) => {
                                        log!(
                                            &output,
                                            "[AP] Item info in game: count={}, {}/{} entries match \
                                             ({}/{} Beedle's Airshop).",
                                            r.count_in_game,
                                            r.matched,
                                            r.expected,
                                            r.beedle_matched,
                                            r.beedle_expected
                                        );
                                        if !r.missing_sample.is_empty() {
                                            vlog!(
                                                "[AP] Item info missing/mismatched flag ids (sample): {:?}",
                                                r.missing_sample
                                            );
                                        }
                                    },
                                    Err(e) => vlog!("[IPC] item info verify failed: {e}"),
                                }
                            } else if sync.item_info_last_refresh.elapsed() >= Duration::from_secs(5) {
                                sync.item_info_last_refresh = Instant::now();
                                match item_info::refresh_item_info_table(mem, root_addr, live) {
                                    Ok(true) => {
                                        vlog!("[AP] Item info count in game was wrong -- re-wrote the table.");
                                        sync.item_info_verify_pending = true;
                                    },
                                    Ok(false) => {},
                                    Err(e) => vlog!("[IPC] item info refresh failed: {e}"),
                                }
                            }
                        }
                    }
                }

                // Seed gate (IPC v12+): the game publishes whether the loaded save
                // belongs to the seed of the installed patch. While it doesn't (or no
                // save is loaded) nothing is delivered and no location is reported,
                // so a save from another multiworld can't send or receive items.
                let seed_ok = match crate::read_seed_status(mem, root_addr) {
                    Ok(status) => {
                        if last_seed_gate != Some(status) {
                            if status.seed_match {
                                log!(&output, "[Seed] Loaded save matches the patched seed; syncing items and checks.");
                            } else if status.save_has_seed {
                                log!(
                                    &output,
                                    "[Seed] This save file belongs to a different seed ({:#x}) than the installed patch ({:#x}). \
                                     Item and location sync is paused.",
                                    status.save_seed,
                                    status.patched_seed
                                );
                            } else {
                                vlog!(
                                    "[Seed] No matching save loaded (patched seed {:#x}, save has seed: false); sync paused.",
                                    status.patched_seed
                                );
                            }
                            last_seed_gate = Some(status);
                        }
                        status.seed_match
                    },
                    Err(e) => {
                        vlog!("[IPC] seed status read failed: {e}");
                        false
                    },
                };

                // (Progressive Bow textbox storyflags are set per delivery in the game
                // code now; the periodic bow_storyflags reconcile was removed because it
                // set the cumulative flags after the pickup had already read them.)

                // Gossip stones (hints.rs): answer a stone the player just read.
                if let Some(client) = conn.client_mut() {
                    service_gossip_stone(mem, root_addr, client, &mut sync, &reported_locations, &output);
                }

                // Item delivery -- crash-safe, paced, resumable (see delivery.rs).
                if let Some(client) = conn.client_mut() {
                    if let Some(line) = sync.delivery.poll_load(client) {
                        if line.gui {
                            log!(&output, "{}", line.text);
                        } else {
                            vlog!("{}", line.text);
                        }
                    }
                }
                let tick = match conn.client() {
                    Some(client) if seed_ok => {
                        sync.delivery.cheat_reset();
                        sync.delivery.tick(mem, root_addr, client.received_items())
                    },
                    // Seed mismatch / no matching save: regular items are held back,
                    // but `!getitem` (cheat console) items are still delivered.
                    Some(client) => sync.delivery.tick_cheats(mem, root_addr, client.received_items()),
                    None => delivery::Tick::default(),
                };
                for line in tick.logs {
                    if line.gui {
                        log!(&output, "{}", line.text);
                    } else {
                        vlog!("{}", line.text);
                    }
                }
                if let Some(value) = tick.persist {
                    if let Some(client) = conn.client_mut() {
                        if let Err(e) = sync.delivery.persist(client, value) {
                            log!(&output, "[Delivery] Failed to save delivery index {value}: {e}");
                        }
                    }
                }

                // DeathLink / BreathLink SENDING: watch Link's health/stamina and
                // send one bounce per event (see links.rs for the latching and
                // echo suppression). The monitor is polled even with the tags off
                // so its latches stay current; signals are only sent when enabled.
                match sync.link_monitor.poll(mem, root_addr) {
                    Ok(signals) => {
                        for signal in signals {
                            if !seed_ok {
                                continue; // wrong/no save: don't send links for it
                            }
                            let tag = match signal {
                                LinkSignal::Death => "DeathLink",
                                LinkSignal::Breath => "BreathLink",
                            };
                            if !sync.active_tags.contains(tag) {
                                continue;
                            }
                            let Some(client) = conn.client_mut() else { continue };
                            let alias = client.this_player().alias().to_string();
                            let place = links::stage_display_name(&sync.link_monitor.stage_code);
                            match signal {
                                LinkSignal::Death => {
                                    let cause = format!("{alias} died in {place}.");
                                    match client.death_link(DeathLinkOptions::new().cause(cause.clone())) {
                                        Ok(()) => {
                                            sync.link_monitor.note_death_sent();
                                            log!(&output, "[DeathLink] Sent: {cause}");
                                        },
                                        Err(e) => log!(&output, "[DeathLink] send failed: {e}"),
                                    }
                                },
                                LinkSignal::Breath => {
                                    let cause = format!("{alias} ran out of breath in {place}.");
                                    let now = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .map(|d| d.as_secs_f64())
                                        .unwrap_or(0.0);
                                    let data = serde_json::json!({
                                        "time": now,
                                        "source": alias,
                                        "cause": cause,
                                    });
                                    match client.bounce(data, BounceOptions::new().tags(["BreathLink"])) {
                                        Ok(()) => {
                                            sync.link_monitor.note_breath_sent();
                                            log!(&output, "[BreathLink] Sent: {cause}");
                                        },
                                        Err(e) => log!(&output, "[BreathLink] send failed: {e}"),
                                    }
                                },
                            }
                        }
                    },
                    Err(e) => vlog!("[IPC] link monitor poll failed: {e}"),
                }

                // All four location-check mechanisms, unioned/deduped
                // and reported to the server in one `mark_checked` call
                // — same pattern as `main.rs`'s `run_headless`.
                let mut newly_checked_all: Vec<i64> = Vec::new();
                let already_checked = |code: i64| reported_locations.contains(&code);

                if seed_ok {
                if let Some(poller) = sync.location_poller.as_mut() {
                    match poller.poll(mem, root_addr, &already_checked) {
                        Ok(codes) => newly_checked_all.extend(codes),
                        Err(e) => vlog!("[IPC] custom-flag location poll failed: {e}"),
                    }
                }
                if let Some(poller) = sync.blade_poller.as_mut() {
                    match poller.poll(mem, root_addr, &already_checked) {
                        Ok(codes) => newly_checked_all.extend(codes),
                        Err(e) => vlog!("[IPC] blade flag poll failed: {e}"),
                    }
                }
                if let Some(poller) = sync.goddess_chest_poller.as_mut() {
                    match poller.poll(mem, root_addr, &already_checked) {
                        Ok(codes) => newly_checked_all.extend(codes),
                        Err(e) => vlog!("[IPC] goddess chest poll failed: {e}"),
                    }
                }
                if let Some(poller) = sync.goddess_cube_poller.as_mut() {
                    match poller.poll(mem, root_addr, &already_checked) {
                        Ok(codes) => newly_checked_all.extend(codes),
                        Err(e) => vlog!("[IPC] goddess cube poll failed: {e}"),
                    }
                }
                match sync.beedle_poller.poll(mem, root_addr, &already_checked) {
                    Ok(codes) => newly_checked_all.extend(codes),
                    Err(e) => vlog!("[IPC] Beedle's shop poll failed: {e}"),
                }
                match boss_defeats::poll(mem, root_addr, &already_checked) {
                    Ok(codes) => newly_checked_all.extend(codes),
                    Err(e) => vlog!("[IPC] boss defeat poll failed: {e}"),
                }

                // Victory: the goal storyflag (set by the game when the final
                // boss dies; see goal.rs) -> goal location + CLIENT_GOAL.
                if !sync.goal_sent {
                    match sync.goal_poller.poll(mem, root_addr, sync.goal_type) {
                        Ok(true) => {
                            sync.goal_sent = true;
                            log!(&output, "[AP] Goal reached: {} defeated!", goal::goal_name(sync.goal_type));
                            if !reported_locations.contains(&goal::GOAL_LOCATION_CODE) {
                                newly_checked_all.push(goal::GOAL_LOCATION_CODE);
                            }
                            if let Some(client) = conn.client_mut() {
                                match client.set_status(ClientStatus::Goal) {
                                    Ok(()) => log!(&output, "[AP] Sent goal completion to the server."),
                                    Err(e) => {
                                        sync.goal_sent = false; // retry next poll
                                        log!(&output, "[AP] Failed to send goal completion: {e}");
                                    },
                                }
                            }
                        },
                        Ok(false) => {},
                        Err(e) => vlog!("[IPC] goal poll failed: {e}"),
                    }
                }
                }

                // Burst guard: never auto-report an implausibly large batch.
                if sync.accept_held {
                    sync.accept_held = false;
                    newly_checked_all.append(&mut sync.held_checks);
                } else if newly_checked_all.len() > CHECK_BURST_LIMIT {
                    log!(
                        &output,
                        "[AP] WARNING: {} locations appeared at once -- that looks like a game restart or a bad \
                         memory read, so they were NOT sent. If they are real (e.g. you played offline), run \
                         /accept_checks to send them.",
                        newly_checked_all.len()
                    );
                    sync.held_checks.append(&mut newly_checked_all);
                    sync.held_checks.sort_unstable();
                    sync.held_checks.dedup();
                }

                if !newly_checked_all.is_empty() {
                    newly_checked_all.sort_unstable();
                    newly_checked_all.dedup();
                    log!(&output, "[AP] {} location(s) checked: {newly_checked_all:?}", newly_checked_all.len());
                    for &code in &newly_checked_all {
                        reported_locations.insert(code);
                    }
                    if let Some(client) = conn.client_mut() {
                        if let Err(e) = client.mark_checked(newly_checked_all) {
                            log!(&output, "[AP] mark_checked failed: {e}");
                        }
                    }
                }

                // Locations checked from OUTSIDE the game (`/send_location`,
                // `/collect`, `/release`): the server checked them but no poller
                // here did. The server never echoes an item back to the slot that
                // owns the location and the game only gives it when it checks the
                // location itself, so deliver our own items from those here.
                // (`reported_locations` is seeded with everything the server knew
                // at connect time, and every poller adds to it before reporting.)
                if seed_ok {
                    if let Some(client) = conn.client() {
                        let own_slot = client.this_player().slot() as i64;
                        let external: Vec<i64> = client
                            .checked_locations()
                            .map(|l| l.id())
                            .filter(|id| !reported_locations.contains(id))
                            .collect();
                        for loc in external {
                            reported_locations.insert(loc);
                            let Some(entry) = client.slot_data().location_to_item_map.get(&loc) else { continue };
                            if entry.player != own_slot {
                                continue; // someone else's item: the server sends it to them
                            }
                            let code = if entry.item_id >= items::AP_CODE_BASE {
                                entry.item_id
                            } else {
                                items::AP_CODE_BASE + entry.item_id
                            };
                            log!(&output, "[AP] Location {loc} was checked outside the game; delivering its item (code {code}).");
                            sync.delivery.queue_external(code);
                        }
                    }
                }

                // Tracker sync (DataStorage): mirror Link's live stage, layer,
                // room and entrance, and his X/Y/Z position, for this slot. The
                // location key is written only when one of those four values
                // changes; the position key only when X/Y/Z change. Both are
                // checked every tick (~60 Hz), so changes are pushed right away.
                if seed_ok {
                    let stage_info: Option<ap_ipc::ApStageInfo> = match mem.read_bytes(
                        root_addr + offsets::STAGE_INFO,
                        std::mem::size_of::<ap_ipc::ApStageInfo>(),
                    ) {
                        Ok(raw) => Some(ap_ipc::bytes::read(&raw)),
                        Err(_) => None,
                    };
                    let player_info: Option<ap_ipc::ApPlayerInfo> = match mem.read_bytes(
                        root_addr + offsets::PLAYER_INFO,
                        std::mem::size_of::<ap_ipc::ApPlayerInfo>(),
                    ) {
                        Ok(raw) => Some(ap_ipc::bytes::read(&raw)),
                        Err(_) => None,
                    };
                    if let (Some(stage), Some(player)) = (stage_info, player_info) {
                        let layer = stage.layer as i64;
                        let room = stage.room as i64;
                        let entrance = stage.entrance as i64;
                        let stage_code = sync.link_monitor.stage_code.clone();
                        let location = (stage_code.clone(), layer, room, entrance);
                        let location_changed = sync.tracker_location_last.as_ref() != Some(&location);

                        let player_valid = player.valid != 0;
                        let (px, py, pz) = (player.pos_x, player.pos_y, player.pos_z);
                        let position_changed = player_valid
                            && sync.tracker_position_last != Some([px, py, pz])
                            && sync.tracker_position_at.map_or(true, |t| t.elapsed() >= TRACKER_POSITION_INTERVAL);

                        // Last exit the game reported (IPC v20+); None on older ROMs.
                        let exit_record = read_last_exit(mem, root_addr);
                        let entrance_record = read_last_entrance(mem, root_addr);
                        // A triggerEntrance call that hasn't been processed yet. seq 0 is the empty startup record.
                        let new_entrance = match &entrance_record {
                            Some((seq, _, _, _, _, _)) => *seq != 0 && *seq != sync.entrance_seq_processed,
                            None => true,
                        };
                        if location_changed || position_changed {
                            if let Some(client) = conn.client_mut() {
                                let seed = client.seed_name().to_string();
                                let slot = client.this_player().name().to_string();
                                if location_changed {
                                    // A location change that follows a known previous location is
                                    // a transition: pair the old exit with the new arrival.
                                    let suppressed = sync.warp_suppress_until.take().map_or(false, |t| Instant::now() < t);
                                    if suppressed {
                                        vlog!("[Tracker] Skipping entrance pair after /warp (a warp is not an exit)");
                                    }
                                    let prev = sync.tracker_location_last.clone().filter(|_| !suppressed);
                                    // The game reports which exit it used. Use that record only if it's newer than
                                    // the last location change and was recorded in the room we are leaving.
                                    let exit_index = match (exit_record, sync.exit_seq_at_last_location, prev.as_ref()) {
                                        (Some((seq, rec_room, index)), last, Some(_)) if last != Some(seq) => Some((rec_room, index)),
                                        _ => {
                                            if new_entrance {
                                                match exit_record {
                                                    Some((seq, rec_room, index)) => vlog!("[Tracker] Game exit record not used: seq {seq}, room {rec_room}, index {index} (last seq seen: {:?})", sync.exit_seq_at_last_location),
                                                    None => vlog!("[Tracker] No game exit record (ROM older than IPC v20, or the exit hook did not run)"),
                                                }
                                            }
                                            None
                                        },
                                    };
                                    // Each triggerEntrance call is one transition. Location loads can flicker
                                    // through several stages, so only a new call consumes the exit record and
                                    // starts a transition.
                                    let departure_stage = sync.last_dest_stage.clone();
                                    if new_entrance {
                                        sync.exit_seq_at_last_location = exit_record.map(|(seq, _, _)| seq);
                                        if let Some((seq, caller, stage, entrance, arg6, arg7)) = &entrance_record {
                                            vlog!("[Tracker] Entrance call #{seq}: dest {stage} entrance {entrance} (args {arg6}, {arg7}) from caller 0x{caller:x}");
                                            sync.entrance_seq_processed = *seq;
                                            sync.last_dest_stage = Some(stage.clone());
                                        }
                                    }
                                    let dest = entrance_record.clone().filter(|_| new_entrance && !suppressed);
                                    // A transition still waiting for its destination room is finished first.
                                    if let Some(pending) = sync.pending_transition.take() {
                                        if stage_code == pending.dest_stage || pending.since.elapsed() > TRANSITION_ROOM_TIMEOUT {
                                            let arrival = if stage_code == pending.dest_stage {
                                                name_arrival(client.slot_data(), &pending.dest_stage, Some(room), pending.dest_entrance)
                                                    .unwrap_or_else(|| unnamed_arrival_without_room(&pending.dest_stage, pending.dest_entrance))
                                            } else {
                                                unnamed_arrival_without_room(&pending.dest_stage, pending.dest_entrance)
                                            };
                                            record_pair(client, &mut sync.entrance_discovered, &pending.exit, &arrival);
                                        } else {
                                            sync.pending_transition = Some(pending);
                                        }
                                    }
                                    if dest.is_some() && departure_stage.is_none() && prev.is_none() {
                                        // The first call after connecting is the game loading a save, not a player leaving
                                        // a stage, so there's no exit to pair it with.
                                        vlog!("[Tracker] Load call with no known departure; not recorded");
                                    }
                                    if let Some((_, caller, dest_stage, dest_entrance, _, _)) = dest.filter(|_| departure_stage.is_some() || prev.is_some()) {
                                        let dep_stage = departure_stage
                                            .unwrap_or_else(|| prev.as_ref().map(|p| p.0.clone()).unwrap_or_default());
                                        let prev_room = prev.as_ref().filter(|p| p.0 == dep_stage).map(|p| p.2);
                                        let exit_record_for_name = exit_index.map(|(rec_room, index)| (i64::from(rec_room), index));
                                        let exit = name_exit(client.slot_data(), &dep_stage, exit_record_for_name, prev_room, caller);
                                        let arrival_room = if stage_code == dest_stage { Some(room) } else { None };
                                        match name_arrival(client.slot_data(), &dest_stage, arrival_room, i64::from(dest_entrance)) {
                                            Some(arrival) => record_pair(client, &mut sync.entrance_discovered, &exit, &arrival),
                                            None => {
                                                sync.pending_transition = Some(PendingTransition {
                                                    exit,
                                                    dest_stage,
                                                    dest_entrance: i64::from(dest_entrance),
                                                    since: Instant::now(),
                                                });
                                            },
                                        }
                                    }
                                    let value = serde_json::json!({
                                        "stage": stage_code,
                                        "stage_name": links::stage_display_name(&stage_code),
                                        "layer": layer,
                                        "room": room,
                                        "entrance": entrance,
                                    });
                                    let key = format!("sshd_rs_{seed}_{slot}_tracker_location");
                                    match client.set(key, value, false) {
                                        Ok(()) => {
                                            sync.tracker_location_last = Some(location);
                                        },
                                        Err(e) => vlog!("[Tracker] location push failed: {e}"),
                                    }
                                }
                                if position_changed {
                                    let value = serde_json::json!({ "x": px, "y": py, "z": pz });
                                    let key = format!("sshd_rs_{seed}_{slot}_tracker_position");
                                    match client.set(key, value, false) {
                                        Ok(()) => {
                                            sync.tracker_position_last = Some([px, py, pz]);
                                            sync.tracker_position_at = Some(Instant::now());
                                        },
                                        Err(e) => vlog!("[Tracker] position push failed: {e}"),
                                    }
                                }
                            }
                        }
                    }
                }

                // Write the check counts the game's in-game help menu reads
                // (port of SSHDClient.py's `_update_ap_check_stats`). The game
                // only reads this mailbox, so without this it shows 0/0.
                if sync.check_stats_last_write.map_or(true, |t| t.elapsed() >= Duration::from_millis(500)) {
                    sync.check_stats_last_write = Some(Instant::now());
                    if let Some(client) = conn.client() {
                        let mut all_checked = reported_locations.clone();
                        all_checked.extend(client.checked_locations().map(|l| l.id()));
                        let own_slot = client.this_player().slot() as i64;
                        match crate::write_check_stats(mem, root_addr, client.slot_data(), &all_checked, own_slot) {
                            Ok(Some((checked, total))) => {
                                send(&output, WorkerEvent::Stats { checked, total });
                            },
                            Ok(None) => {},
                            Err(e) => vlog!("[IPC] failed to write check stats: {e}"),
                        }
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(16)); // ~60 Hz, matching the game's frame rate — fine
                                                   // here, this is a real OS thread, not an async task.
    }
}

/// A stone hint the server has been asked for and hasn't echoed yet.
#[derive(Clone, Copy)]
struct StoneWait {
    location_id: i64,
    owner_slot:  u32,
    started:     Instant,
}

/// Stone index the Fi hint request sends in place of a stone's index. Must match
/// `param1` of the "Fi Hint Request" flow in eventpatches.yaml.
const FI_HINT_REQUEST: u16 = 100;

/// Fi notes requests: reset the visit, and serve the next note. Must match the
/// `param1` of the "Fi Notes Reset" and "Fi Notes Next" flows in eventpatches.yaml.
const NOTE_RESET: u16 = 0xFFFE;
const NOTE_NEXT: u16 = 0xFFFD;
/// Storyflags that drive the Fi Notes branches in eventpatches.yaml. The flow only
/// uses plain 0/1 checks on these, because multi-value switches misroute 2 and 3.
/// READY: 1 while a note is ready to show, 0 when the visit is over.
/// MORE: 1 while more notes follow the one just shown.
const FI_NOTE_READY_STORYFLAG: u16 = 307;
const FI_NOTE_MORE_STORYFLAG: u16 = 308;

const STONE_ECHO_TIMEOUT: Duration = Duration::from_secs(5);

/// UTF-16, null-terminated, cut to fit one argument buffer.
fn encode_hint_arg(text: &str) -> Vec<u8> {
    let mut units: Vec<u16> = text.encode_utf16().take(HINT_ARG_LEN - 1).collect();
    units.resize(HINT_ARG_LEN, 0);
    units.iter().flat_map(|u| u.to_le_bytes()).collect()
}

/// Writes the stone's text (if any) and result, then READY last so the game
/// never reads READY with stale args.
fn write_stone_result(
    mem: &mut Backend,
    root_addr: usize,
    result_code: u8,
    args: Option<[String; 3]>,
) -> Result<(), String> {
    let base = root_addr + offsets::HINT_TEXT;
    if let Some(args) = args {
        let fields = [
            offset_of!(ApHintText, arg0),
            offset_of!(ApHintText, arg1),
            offset_of!(ApHintText, arg2),
        ];
        for (field, text) in fields.iter().zip(args.iter()) {
            mem.write_bytes(base + field, &encode_hint_arg(text)).map_err(|e| e.to_string())?;
        }
    }
    mem.write_bytes(base + offset_of!(ApHintText, result_code), &[result_code])
        .map_err(|e| e.to_string())?;
    mem.write_bytes(base + offset_of!(ApHintText, request_state), &[HINT_STATE_READY])
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Sets a Fi note's save flag (`SlotData::note_flags`), so the note survives a
/// reload. The flag is written to the save like any other story flag.
fn set_note_flag(mem: &mut Backend, root_addr: usize, flag_id: u16) -> Result<(), String> {
    let d = ap_ipc::custom_flag::decode(flag_id);
    let flag_type = if d.is_dungeonflag {
        ap_ipc::FLAG_TYPE_DUNGEONFLAG
    } else {
        ap_ipc::FLAG_TYPE_SCENEFLAG
    };
    ipc_requests::flag_request(mem, root_addr, flag_type, ap_ipc::FLAG_OP_SET, d.flag_num, 1, d.scene_index)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Sets or unsets a storyflag through the game's own flag manager (flag_request).
fn set_storyflag(mem: &mut Backend, root_addr: usize, flag_id: u16, on: bool) -> Result<(), String> {
    let op = if on { ap_ipc::FLAG_OP_SET } else { ap_ipc::FLAG_OP_UNSET };
    ipc_requests::flag_request(mem, root_addr, ap_ipc::FLAG_TYPE_STORYFLAG, op, flag_id, 0, ap_ipc::SCENE_INDEX_CURRENT)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Serves the next Fi note of the current visit: writes its text and reports OK,
/// or reports that none are left. A note counts only while its save flag is set
/// and its location is still unchecked.
fn serve_fi_note(
    mem: &mut Backend,
    root_addr: usize,
    client: &mut Client<SlotData>,
    sync: &mut SyncState,
    reported_locations: &HashSet<i64>,
) {
    let flag_ids: Vec<u16> = client.slot_data().note_flags.iter().map(|n| n.flag_id).collect();
    let set = match crate::locations::flags_set(mem, root_addr, &flag_ids) {
        Ok(set) => set,
        Err(_) => {
            let _ = set_storyflag(mem, root_addr, FI_NOTE_READY_STORYFLAG, false);
            let _ = write_stone_result(mem, root_addr, HINT_RESULT_OK, None);
            return;
        },
    };
    let checked: HashSet<i64> = reported_locations
        .iter()
        .copied()
        .chain(client.checked_locations().map(|l| l.id()))
        .collect();
    let live: Vec<NoteFlag> = client
        .slot_data()
        .note_flags
        .iter()
        .filter(|n| set.contains(&n.flag_id) && !checked.contains(&n.location_id))
        .cloned()
        .collect();
    let ordered: Vec<NoteFlag> = sync.fi_notes.ordered(&live).into_iter().cloned().collect();
    // Every reply is HINT_RESULT_OK. The game branches on the two storyflags
    // instead: READY (a note to show) and MORE (another note follows).
    match sync.fi_notes.take_next(&ordered) {
        Some(index) => {
            let more = sync.fi_notes.has_unserved(&ordered);
            let _ = set_storyflag(mem, root_addr, FI_NOTE_READY_STORYFLAG, true);
            let _ = set_storyflag(mem, root_addr, FI_NOTE_MORE_STORYFLAG, more);
            let note = &ordered[index];
            // Text args: location, who receives the item, the item.
            let args = [note.location.clone(), note.receiver.clone(), note.item.clone()];
            let _ = write_stone_result(mem, root_addr, HINT_RESULT_OK, Some(args));
        },
        None => {
            // The visit is over. The next visit starts again from the newest note.
            sync.fi_notes.start_visit();
            let _ = set_storyflag(mem, root_addr, FI_NOTE_READY_STORYFLAG, false);
            let _ = set_storyflag(mem, root_addr, FI_NOTE_MORE_STORYFLAG, false);
            let _ = write_stone_result(mem, root_addr, HINT_RESULT_OK, None);
        },
    }
}

/// Answers a gossip stone the player just used (state REQUESTED).
fn service_gossip_stone(
    mem: &mut Backend,
    root_addr: usize,
    client: &mut Client<SlotData>,
    sync: &mut SyncState,
    reported_locations: &HashSet<i64>,
    output: &EventSink,
) {
    let base = root_addr + offsets::HINT_TEXT;
    let state = match mem.read_bytes(base + offset_of!(ApHintText, request_state), 1) {
        Ok(bytes) => bytes[0],
        Err(_) => return,
    };
    if state != HINT_STATE_REQUESTED {
        return;
    }

    // Which source asked: a stone's index, or the Fi marker.
    let index_bytes = match mem.read_bytes(base + offset_of!(ApHintText, stone_index), 2) {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    let stone_index = u16::from_le_bytes([index_bytes[0], index_bytes[1]]);
    let is_fi = stone_index == FI_HINT_REQUEST;
    // Fi notes requests share the same request/poll chain; they don't touch hints.
    if stone_index == NOTE_RESET {
        sync.fi_notes.start_visit();
        let _ = write_stone_result(mem, root_addr, HINT_RESULT_OK, None);
        return;
    }
    if stone_index == NOTE_NEXT {
        serve_fi_note(mem, root_addr, client, sync, reported_locations);
        return;
    }
    // Stones the player switched off never give a hint. Fi is not affected.
    if !is_fi && client.slot_data().excluded_gossip_stones.contains(&i64::from(stone_index)) {
        let _ = write_stone_result(mem, root_addr, HINT_RESULT_NONE_LEFT, None);
        return;
    }

    // One pick at a time. If the echo is late, give up on that location and re-pick.
    if let Some(wait) = sync.stone_wait {
        if wait.started.elapsed() < STONE_ECHO_TIMEOUT {
            return;
        }
        log!(output, "[Hint] The server didn't confirm a hint; trying another location.");
        sync.hinted_locations.insert(wait.location_id);
        sync.stone_wait = None;
    }

    if !hints::can_afford(client.hint_points(), client.points_per_hint()) {
        let _ = write_stone_result(mem, root_addr, HINT_RESULT_NOT_ENOUGH_POINTS, None);
        return;
    }

    let mut excluded: HashSet<i64> = reported_locations.clone();
    excluded.extend(client.checked_locations().map(|l| l.id()));
    excluded.extend(sync.hinted_locations.iter().copied());

    sync.hint_counter = sync.hint_counter.wrapping_add(1);
    let seed = hints::fresh_seed(sync.hint_counter);
    let pool = if is_fi {
        &client.slot_data().hint_pool_fi
    } else {
        &client.slot_data().hint_pool_gossip
    };
    let picked = hints::pick_hint(pool, &excluded, seed).map(|e| {
        (e.location_id, e.player_id as u32, e.player.clone(), e.location.clone())
    });
    let Some((location_id, owner_slot, owner_name, location_name)) = picked else {
        let _ = write_stone_result(mem, root_addr, HINT_RESULT_NONE_LEFT, None);
        return;
    };

    // `!hint_location` is what the server charges hint points for and broadcasts to
    // everyone. The location ID is global across worlds, so this works for your own
    // locations and for locations in other worlds. The server's echo of the hint is
    // what shows the stone text (see the Print::Hint handler in worker.rs's event loop).
    match client.say(format!("!hint_location {location_id}")) {
        Ok(()) => {
            sync.stone_wait = Some(StoneWait { location_id, owner_slot, started: Instant::now() });
            let source = if is_fi { "Fi" } else { "Stone" };
            vlog!("[Hint] {source} hint requested: {owner_name}'s {location_name} (location {location_id}).");
        },
        Err(e) => {
            log!(output, "[Hint] Could not request a stone hint: {e}");
            let _ = write_stone_result(mem, root_addr, HINT_RESULT_NONE_LEFT, None);
        },
    }
}

/// Starts a new Archipelago connection and resets the per-session state
/// that goes with it. Shared by the GUI's Connect button and a typed
/// `/connect` command so the two can't leave `ap_connected`/the sync
/// state out of sync with each other.
fn start_connection(
    server: String,
    slot: String,
    password: Option<String>,
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: &mut bool,
    sync: &mut SyncState,
    reported_locations: &mut HashSet<i64>,
    output: &EventSink,
) {
    send(output, WorkerEvent::Status(format!("Connecting to {server}...")));
    log!(output, "Connecting to Archipelago server {server} as '{slot}'...");
    *connection = Some(Connection::new(
        server,
        slot.as_str(),
        Some("Skyward Sword HD"),
        password.map(|p| ConnectionOptions::new().password(p)).unwrap_or_else(ConnectionOptions::new),
    ));
    *ap_connected = false;
    *sync = SyncState::new();
    reported_locations.clear();
}

/// `(seq, room, exit_index)` of the last exit the game reported (`AP_IPC_ROOT.last_exit`,
/// IPC v20+). None when the ROM predates v20, where those bytes aren't defined.
fn read_last_exit(mem: &mut Backend, root_addr: usize) -> Option<(u32, u32, u32)> {
    let version_bytes = mem.read_bytes(root_addr + offsets::VERSION, 2).ok()?;
    let version = u16::from_le_bytes([version_bytes[0], version_bytes[1]]);
    if version < 20 {
        return None;
    }
    let raw = mem.read_bytes(root_addr + offsets::LAST_EXIT, 12).ok()?;
    if raw.len() < 12 {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]);
    Some((word(0), word(4), word(8)))
}

/// `(seq, caller, dest_stage, dest_entrance, arg6, arg7)` of the last `triggerEntrance` call
/// (`AP_IPC_ROOT.last_entrance`, IPC v21+). None when the ROM predates v21.
fn read_last_entrance(mem: &mut Backend, root_addr: usize) -> Option<(u32, u64, String, u32, u32, u32)> {
    let version_bytes = mem.read_bytes(root_addr + offsets::VERSION, 2).ok()?;
    if u16::from_le_bytes([version_bytes[0], version_bytes[1]]) < 21 {
        return None;
    }
    let raw = mem.read_bytes(root_addr + offsets::LAST_ENTRANCE, 32).ok()?;
    if raw.len() < 32 {
        return None;
    }
    let u32_at = |i: usize| u32::from_le_bytes([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]);
    let seq = u32_at(0);
    let caller = u64::from_le_bytes(raw[4..12].try_into().ok()?);
    let name_bytes: Vec<u8> = raw[12..20].iter().copied().take_while(|&b| b != 0).collect();
    let stage = String::from_utf8_lossy(&name_bytes).into_owned();
    Some((seq, caller, stage, u32_at(20), u32_at(24), u32_at(28)))
}

/// Spawn name for an arrival: the randomizer's connection string when the spawn is named, otherwise
/// a stable "unnamed:stage:room:entrance" ID. None when the room is needed to name it and isn't known yet.
fn name_arrival(slot: &SlotData, stage: &str, room: Option<i64>, entrance: i64) -> Option<String> {
    if let Some(room) = room {
        if let Some(name) = slot.entrance_spawn_lookup.get(&format!("{stage}:{room}:{entrance}")) {
            return Some(name.clone());
        }
    }
    // Fall back to stage + entrance, but only when exactly one spawn in the stage has that entrance.
    let entrance_text = entrance.to_string();
    let mut matches: Vec<&String> = slot
        .entrance_spawn_lookup
        .iter()
        .filter(|(key, _)| {
            let mut parts = key.split(':');
            parts.next() == Some(stage) && parts.nth(1) == Some(entrance_text.as_str())
        })
        .map(|(_, conn)| conn)
        .collect();
    matches.sort();
    matches.dedup();
    if let [only] = matches.as_slice() {
        return Some(only.to_string());
    }
    room.map(|room| format!("unnamed:{stage}:{room}:{entrance}"))
}

/// Stable ID for an arrival whose room never showed up. Used only after the wait times out.
fn unnamed_arrival_without_room(stage: &str, entrance: i64) -> String {
    format!("unnamed:{stage}:unknown-room:{entrance}")
}

/// Name for the exit a transition used. Uses the game's exit record when it has one, then the room's
/// only exit, and otherwise a stable ID from the departure stage and the calling code address.
fn name_exit(
    slot: &SlotData,
    dep_stage: &str,
    record: Option<(i64, u32)>,
    prev_room: Option<i64>,
    caller: u64,
) -> String {
    if let Some((room, index)) = record {
        let key = format!("{dep_stage}:{room}:{index}");
        return slot
            .entrance_exit_lookup
            .get(&key)
            .cloned()
            .unwrap_or_else(|| format!("unnamed:{key}"));
    }
    if let Some(room) = prev_room {
        let prefix = format!("{dep_stage}:{room}:");
        let mut candidates: Vec<&String> = slot
            .entrance_exit_lookup
            .iter()
            .filter(|(key, _)| key.starts_with(&prefix))
            .map(|(_, conn)| conn)
            .collect();
        candidates.sort();
        candidates.dedup();
        if let [only] = candidates.as_slice() {
            return only.to_string();
        }
    }
    format!("unnamed:{dep_stage}:call:0x{caller:x}")
}

/// Sends one exit -> arrival pair to DataStorage, once per connection, and logs it. Pairs with an
/// "unnamed:" side are marked as unnamed in the log.
fn record_pair(
    client: &mut Client<SlotData>,
    discovered: &mut HashSet<(String, String)>,
    exit: &str,
    arrival: &str,
) {
    if !discovered.insert((exit.to_string(), arrival.to_string())) {
        return;
    }
    let flag = if exit.starts_with("unnamed:") || arrival.starts_with("unnamed:") {
        " (unnamed)"
    } else {
        ""
    };
    match record_entrance_discovery(client, exit, arrival) {
        Ok(()) => vlog!("[Tracker] Entrance discovered{flag}: exit \"{exit}\"  =>  arrival \"{arrival}\""),
        Err(e) => vlog!("[Tracker] entrance discovery push failed: {e}"),
    }
}

/// Works out which exit and arrival a stage/room change corresponds to, using the
/// vanilla topology in slot_data. Returns Err with a reason when the pair can't be
/// identified: the arrival isn't a known spawn, or the departure room has more than
/// one possible exit (the game doesn't report which exit was used).
#[allow(dead_code)]
fn resolve_transition(
    slot: &SlotData,
    prev_stage: &str,
    prev_room: i64,
    stage: &str,
    room: i64,
    entrance: i64,
    exit_record: Option<(u32, u32)>,
) -> Result<(String, String), String> {
    let arrival_key = format!("{stage}:{room}:{entrance}");
    let arrival = match slot.entrance_spawn_lookup.get(&arrival_key) {
        Some(conn) => conn,
        None => {
            // Some arrivals report a room the table doesn't list for that spawn. Fall back to
            // stage + entrance, but only when exactly one spawn in the stage has that entrance.
            let entrance_text = entrance.to_string();
            let mut matches: Vec<&String> = slot
                .entrance_spawn_lookup
                .iter()
                .filter(|(key, _)| {
                    let mut parts = key.split(':');
                    parts.next() == Some(stage) && parts.nth(1) == Some(entrance_text.as_str())
                })
                .map(|(_, conn)| conn)
                .collect();
            matches.sort();
            matches.dedup();
            match matches.as_slice() {
                [only] => *only,
                _ => return Err(format!("no known spawn at {arrival_key}")),
            }
        }
    };

    if let Some((exit_room, index)) = exit_record {
        // The game's own record of the exit: the room and index triggerExit was called with.
        let key = format!("{prev_stage}:{exit_room}:{index}");
        let exit = slot
            .entrance_exit_lookup
            .get(&key)
            .ok_or_else(|| format!("no known exit {key}"))?;
        return Ok((exit.clone(), arrival.clone()));
    }

    let exit_prefix = format!("{prev_stage}:{prev_room}:");
    let mut candidates: Vec<&String> = slot
        .entrance_exit_lookup
        .iter()
        .filter(|(key, _)| key.starts_with(&exit_prefix))
        .map(|(_, conn)| conn)
        .collect();
    candidates.sort();
    candidates.dedup();

    match candidates.as_slice() {
        [] => Err(format!("no known exit in {prev_stage} room {prev_room}")),
        [exit] => Ok((exit.to_string(), arrival.clone())),
        many => Err(format!(
            "{prev_stage} room {prev_room} has {} possible exits; the game doesn't report which one was used",
            many.len()
        )),
    }
}

/// Merges one discovered exit -> arrival pair (sshd-rando connection strings)
/// into this seed + slot's discoveries object in DataStorage. Uses an `update`
/// operation so previously discovered pairs are kept.
fn record_entrance_discovery(
    client: &mut Client<SlotData>,
    exit: &str,
    arrival: &str,
) -> Result<(), Error> {
    let seed = client.seed_name().to_string();
    let slot = client.this_player().name().to_string();
    let key = format!("sshd_rs_{seed}_{slot}_entrance_discoveries");
    let mut update = HashMap::new();
    update.insert(exit.to_string(), serde_json::Value::String(arrival.to_string()));
    client.change(
        key,
        serde_json::json!({}),
        [archipelago_rs::DataStorageOperation::Update(update)],
        false,
    )
}

/// Ends the current Archipelago connection, if any. Shared by the GUI's
/// Disconnect button and a typed `/disconnect` command. Leaves `sync`/
/// `reported_locations` as-is — they get a full reset in
/// `start_connection` on the next `Connect` regardless.
fn do_disconnect(connection: &mut Option<Connection<SlotData>>, ap_connected: &mut bool, output: &EventSink) {
    if connection.take().is_some() {
        log!(output, "Disconnected.");
        send(output, WorkerEvent::Status("Not connected".to_string()));
        send(output, WorkerEvent::Disconnected);
    }
    *ap_connected = false;
}

/// Handles one line typed into the command bar. `/`-prefixed text is a
/// local command; anything else (including `!`-prefixed server
/// commands) is sent to the Archipelago server as a chat message via
/// `Client::say` — the server, not this client, interprets `!hint` and
/// friends.
///
/// Returns a follow-up `WorkerInput` for the caller's drain loop to
/// apply through the exact same `Connect`/`Disconnect` handling a
/// button press gets, rather than duplicating (and risking drifting
/// from) that logic here.
fn handle_basic_command(
    text: &str,
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    output: &EventSink,
) -> Option<WorkerInput> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed == "/help" {
        log!(output, "Local commands: /connect <server> <slot> [password], /disconnect, /help.");
        log!(output, "Anything else is sent to the server as chat — including \"!\" server commands like !hint.");
        return None;
    }

    if trimmed == "/disconnect" {
        return Some(WorkerInput::Disconnect);
    }

    if let Some(rest) = trimmed.strip_prefix("/connect") {
        let mut parts = rest.split_whitespace();
        let (Some(server), Some(slot)) = (parts.next(), parts.next()) else {
            log!(output, "Usage: /connect <server> <slot> [password]");
            return None;
        };
        let password = parts.next().map(str::to_string);
        return Some(WorkerInput::Connect { server: server.to_string(), slot: slot.to_string(), password });
    }

    if trimmed.starts_with('/') {
        log!(output, "Unknown command: {trimmed}. Try /help.");
        return None;
    }

    if !ap_connected {
        log!(output, "Not connected to a server — nothing to send \"{trimmed}\" to.");
        return None;
    }
    match connection.as_mut().and_then(|c| c.client_mut()) {
        Some(client) => {
            if let Err(e) = client.say(trimmed.to_string()) {
                log!(output, "Failed to send message: {e}");
            }
        },
        None => log!(output, "Not connected to a server — nothing to send \"{trimmed}\" to."),
    }
    None
}

// ═══════════════════════════════════════════════════════════════════════════
// Command bar: the SSHD-specific commands from `SSHDClientCommandProcessor`
// in SSHDClient.py (plus the handful of inherited CommonClient ones that
// only need data this client already has).
// ═══════════════════════════════════════════════════════════════════════════

const FLAG_TYPES: &[(&str, u8)] = &[
    ("storyflag", ap_ipc::FLAG_TYPE_STORYFLAG),
    ("sceneflag", ap_ipc::FLAG_TYPE_SCENEFLAG),
    ("itemflag", ap_ipc::FLAG_TYPE_ITEMFLAG),
    ("dungeonflag", ap_ipc::FLAG_TYPE_DUNGEONFLAG),
];

const FLAG_OPS: &[(&str, u8)] = &[
    ("get", ap_ipc::FLAG_OP_GET),
    ("set", ap_ipc::FLAG_OP_SET),
    ("unset", ap_ipc::FLAG_OP_UNSET),
];

/// Max lines `/received`, `/missing`, `/checked` print before summarizing
/// (the GUI log only keeps the last 500 lines anyway).
const LIST_LINE_CAP: usize = 200;

/// Full command dispatcher. `/`-prefixed text whose first word is one of
/// the commands below is handled here; everything else (`/connect`,
/// `/disconnect`, unknown `/` commands, and plain/`!` chat) falls through
/// to `handle_basic_command`.
fn handle_command(
    text: &str,
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    emulator: &mut Option<(Backend, usize)>,
    sync: &mut SyncState,
    reported_locations: &HashSet<i64>,
    output: &EventSink,
) -> Option<WorkerInput> {
    let trimmed = text.trim();
    let Some(body) = trimmed.strip_prefix('/') else {
        return handle_basic_command(text, connection, ap_connected, output);
    };
    let mut tokens = body.split_whitespace();
    let name = tokens.next().unwrap_or("").to_lowercase();
    let args: Vec<&str> = tokens.collect();

    match name.as_str() {
        "help" => cmd_help(output),
        "sshd" => cmd_sshd(connection, ap_connected, emulator, reported_locations, output),
        "rescan" => {
            log!(output, "Starting rescan...");
            return Some(WorkerInput::RescanEmulator);
        },
        "flush_item_datastorage" => cmd_flush_item_datastorage(&args, connection, ap_connected, sync, output),
        "set_delivery_index" => cmd_set_delivery_index(&args, connection, ap_connected, sync, output),
        "accept_checks" => {
            if sync.held_checks.is_empty() {
                log!(output, "No held-back location checks.");
            } else {
                log!(output, "Sending {} held-back location check(s)...", sync.held_checks.len());
                sync.accept_held = true;
            }
        },
        "cheats" => cmd_cheats(emulator, output),
        "cheat" => cmd_cheat(&args, emulator, output),
        "hints" => cmd_hints(sync, output),
        "deathlink" => cmd_toggle_tag("DeathLink", connection, ap_connected, sync, output),
        "breathlink" => cmd_toggle_tag("BreathLink", connection, ap_connected, sync, output),
        "spawn_actor" => cmd_spawn_actor(&args, emulator, output),
        "spawn_demise" => cmd_spawn_demise(emulator, output),
        "flag" => cmd_flag(&args, emulator, output),
        "warp" => cmd_warp(&args, emulator, sync, output),
        "tp" => cmd_tp(&args, emulator, output),
        "stage_info" => cmd_stage_info(emulator, output),
        "player_info" => cmd_player_info(emulator, output),
        "datastorage" => cmd_datastorage(&args, connection, ap_connected, sync, output),
        "go_mode" => cmd_go_mode(connection, ap_connected, emulator, reported_locations, output),
        "received" => cmd_received(connection, ap_connected, output),
        "missing" => cmd_location_list(false, connection, ap_connected, output),
        "checked" => cmd_location_list(true, connection, ap_connected, output),
        "players" => cmd_players(connection, ap_connected, output),
        "kill" => cmd_kill(&args, connection, ap_connected, emulator, sync, output),
        _ => return handle_basic_command(text, connection, ap_connected, output),
    }
    None
}

fn cmd_help(output: &EventSink) {
    log!(output, "=== Commands ===");
    for line in [
        "/connect <server> <slot> [password], /disconnect — manage the server connection",
        "/sshd — client status (emulator, server, checks)",
        "/rescan — re-scan for the emulator and AP_IPC_ROOT",
        "/accept_checks — send location checks that were held back as an implausibly large burst",
        "/flush_item_datastorage confirm — re-give every item you've ever received (local and remote)",
        "/set_delivery_index <n> — declare items 0..n already in your save (re-give n onward); no arg shows status",
        "/cheats — show cheat status;  /cheat <name> — toggle;  /cheat hovercraft <velocity>;  /cheat speed <multiplier|off>",
        "/hints — hints seen this session",
        "/deathlink, /breathlink — toggle those tags",
        "/spawn_actor <ACTORID name|id> [param1] [oarc], /spawn_demise — spawn an actor",
        "/flag <storyflag|sceneflag|itemflag|dungeonflag> <get|set|unset> <id|all> [value_or_scene]",
        "/warp start  |  /warp <stage name or id> [layer] [room] [entrance] [night] [trial]  (or key=value, e.g. night=1 room=2)",
        "/tp <x> <y> <z> — teleport Link to a world position in the current stage (no stage load)",
        "/stage_info — current stage, layer, room, entrance, night, trial, fade frames (and the pending next-stage values)",
        "/player_info — Link's stamina, position, angles, speed, velocity, current action and button flags",
        "/datastorage <list|entrance|key suffix|sshd_* key> — read this slot's DataStorage values (e.g. /datastorage list)",
        "/go_mode — victory requirements and whether you have them",
        "/received, /missing, /checked, /players — multiworld info",
        "/kill — kill your own Link (sends DeathLink if on);  /kill <SlotName> — kill another SSHD player (host must allow it in host.yaml)",
    ] {
        log!(output, "  {line}");
    }
    log!(output, "Anything else is sent to the server as chat — including \"!\" commands like !hint.");
}

/// Returns the attached emulator's memory and `AP_IPC_ROOT` address, or
/// logs a hint and returns `None` if there isn't one yet.
fn require_emulator<'a>(
    emulator: &'a mut Option<(Backend, usize)>,
    output: &EventSink,
) -> Option<(&'a mut Backend, usize)> {
    match emulator.as_mut() {
        Some((mem, root_addr)) => Some((mem, *root_addr)),
        None => {
            log!(output, "Not attached to the emulator yet. Start the game with the mod loaded (or try /rescan).");
            None
        },
    }
}

/// Python-style `int(text, 0)`: optional sign, then `0x`/`0o`/`0b` prefixes
/// or plain decimal.
fn parse_int_auto(text: &str) -> Option<i64> {
    let t = text.trim();
    let (neg, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(o) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        i64::from_str_radix(o, 8).ok()?
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()?
    } else {
        t.parse::<i64>().ok()?
    };
    Some(if neg { -v } else { v })
}

fn cmd_sshd(
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    emulator: &mut Option<(Backend, usize)>,
    reported_locations: &HashSet<i64>,
    output: &EventSink,
) {
    match emulator.as_mut() {
        Some((mem, root_addr)) => {
            let root_addr = *root_addr;
            log!(output, "Emulator: attached (AP_IPC_ROOT at {root_addr:#x})");
            match crate::read_check_stats(mem, root_addr) {
                Ok((checked, total)) => log!(output, "In-game check stats: {checked}/{total}"),
                Err(e) => log!(output, "In-game check stats: unreadable ({e})"),
            }
        },
        None => log!(output, "Emulator: not attached (still searching)"),
    }
    let slot = connection
        .as_ref()
        .and_then(|c| c.client())
        .map(|client| client.this_player().alias().to_string());
    match (ap_connected, slot) {
        (true, Some(slot)) => log!(output, "Archipelago: connected as {slot}"),
        (true, None) => log!(output, "Archipelago: connected"),
        (false, _) => log!(output, "Archipelago: not connected"),
    }
    log!(output, "Locations reported to the server this session: {}", reported_locations.len());
}

fn cmd_flush_item_datastorage(
    args: &[&str],
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    sync: &mut SyncState,
    output: &EventSink,
) {
    if !ap_connected {
        log!(output, "Not connected/authenticated to an Archipelago server yet.");
        return;
    }
    // This client keeps its delivery index in memory only (there is no
    // DataStorage key to flush), so "flush" means: reset the index to 0 and
    // ask the server to resend everything (local finds and other players'
    // items alike). archipelago_rs clears and refills its received list on
    // that reply, so nothing is delivered twice. Start-inventory items
    // (location -2) are still skipped since they're already in the save.
    // Requires an explicit `confirm` since it re-gives every item.
    if args.first().map(|a| a.to_lowercase()).as_deref() != Some("confirm") {
        log!(output, "This re-requests every item you've ever received (local and remote) and re-delivers ALL of them.");
        log!(output, "That can duplicate progressive items already in your save. If you really want that, run: /flush_item_datastorage confirm");
        return;
    }
    let Some(client) = connection.as_mut().and_then(|c| c.client_mut()) else {
        log!(output, "Not connected/authenticated to an Archipelago server yet.");
        return;
    };
    log!(output, "[FlushDataStorage] Resetting delivery index (was {}) and requesting a full item re-sync...", sync.delivery.safe_index());
    let value = sync.delivery.set_index(0);
    if let Err(e) = sync.delivery.persist(client, value) {
        log!(output, "[FlushDataStorage] Failed to save the reset delivery index: {e}");
    }
    match client.sync() {
        Ok(()) => log!(output, "[FlushDataStorage] Re-sync requested; items will be re-queued shortly."),
        Err(e) => log!(output, "[FlushDataStorage] Failed to request re-sync: {e}"),
    }
}

/// `/set_delivery_index [n]`: with no argument, shows item-delivery status.
/// With `n`, declares that received items 0..n are already in your save and
/// everything from item n on should be (re)delivered. Use it to correct the
/// position if the client was restarted while the game kept running.
fn cmd_set_delivery_index(
    args: &[&str],
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    sync: &mut SyncState,
    output: &EventSink,
) {
    if !ap_connected {
        log!(output, "Not connected/authenticated to an Archipelago server yet.");
        return;
    }
    let Some(client) = connection.as_mut().and_then(|c| c.client_mut()) else {
        log!(output, "Not connected/authenticated to an Archipelago server yet.");
        return;
    };
    let total = client.received_items().len();
    let Some(arg) = args.first() else {
        log!(
            output,
            "Delivery: {} of {total} received item(s) safe in your save; next to deliver is #{}; {} in the game's buffer{}.",
            sync.delivery.safe_index(),
            sync.delivery.next_index(),
            sync.delivery.in_flight_count(),
            if sync.delivery.is_ready() { "" } else { " (still loading stored index)" }
        );
        log!(output, "Usage: /set_delivery_index <n> — items 0..n are already in your save; n onward get delivered.");
        return;
    };
    let Some(n) = parse_int_auto(arg).filter(|n| *n >= 0 && (*n as usize) <= total) else {
        log!(output, "WARNING: '{arg}' must be a number between 0 and {total}.");
        return;
    };
    let value = sync.delivery.set_index(n as usize);
    match sync.delivery.persist(client, value) {
        Ok(()) => log!(output, "[Delivery] Delivery index set to {value}; items from #{value} on will be delivered."),
        Err(e) => log!(output, "[Delivery] Failed to save delivery index: {e}"),
    }
}

fn cmd_cheats(emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    let flags = match cheat_sync::read_cheat_flags(mem, root_addr) {
        Ok(f) => f,
        Err(e) => {
            log!(output, "Couldn't read cheat flags: {e}");
            return;
        },
    };
    log!(output, "=== Cheat Status ===");
    for &name in cheat_sync::TOGGLEABLE_CHEAT_NAMES {
        let on = cheat_sync::get_cheat_field(&flags, name).unwrap_or(0) != 0;
        log!(output, "  {:<20} {}", name, if on { "ON" } else { "off" });
    }
    // Copy packed fields to locals before formatting (taking a reference
    // to a packed field is not allowed).
    let speed_bits = flags.speed_multiplier_bits;
    let hover_bits = flags.hover_vel_y_bits;
    let speed = f32::from_bits(speed_bits);
    let normal = if speed == 1.0 || speed == 0.0 { " (normal)" } else { "" };
    log!(output, "  {:<20} {:.1}x{}", "speed", speed, normal);
    log!(output, "  {:<20} {:.4}", "hovercraft velocity", f32::from_bits(hover_bits));
    log!(
        output,
        "Use /cheat <name> to toggle, or /cheat speed <multiplier>. Names: {}, speed",
        cheat_sync::TOGGLEABLE_CHEAT_NAMES.join(", ")
    );
}

fn cmd_cheat(args: &[&str], emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let all_names: Vec<&str> = cheat_sync::TOGGLEABLE_CHEAT_NAMES.to_vec();
    let name = args.first().map(|a| a.to_lowercase()).unwrap_or_default();
    if name.is_empty() {
        log!(output, "Usage: /cheat <name>  — toggle a cheat on/off");
        log!(output, "       /cheat hovercraft <velocity>  — set sustain velocity (1.85 = stable hover)");
        log!(output, "       /cheat speed <multiplier|off>  - set movement speed (1.0 = normal, e.g. /cheat speed 2.5)");
        log!(output, "Available: {}, speed", all_names.join(", "));
        return;
    }

    // /cheat speed <multiplier>: not a boolean toggle, so it's handled
    // separately from TOGGLEABLE_CHEAT_NAMES (which /cheats also lists).
    if name == "speed" {
        cmd_cheat_speed(args.get(1).copied(), emulator, output);
        return;
    }

    if !cheat_sync::TOGGLEABLE_CHEAT_NAMES.contains(&name.as_str()) {
        log!(output, "WARNING: Unknown cheat '{name}'. Available: {}, speed", all_names.join(", "));
        return;
    }
    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };

    // /cheat hovercraft <value> — set sustain velocity without toggling.
    if name == "hovercraft" {
        if let Some(value) = args.get(1) {
            match value.parse::<f32>() {
                Ok(velocity) => match cheat_sync::set_hovercraft_velocity(mem, root_addr, velocity) {
                    Ok(()) => log!(output, "Hovercraft sustain velocity set to {velocity} (0.0 = no drift)"),
                    Err(e) => log!(output, "Failed to set hovercraft velocity: {e}"),
                },
                Err(_) => log!(output, "WARNING: Invalid velocity '{value}'. Usage: /cheat hovercraft <float>"),
            }
            return;
        }
    }

    let current = match cheat_sync::read_cheat_flags(mem, root_addr) {
        Ok(flags) => cheat_sync::get_cheat_field(&flags, &name).unwrap_or(0),
        Err(e) => {
            log!(output, "Couldn't read cheat flags: {e}");
            return;
        },
    };
    let new_value = if current != 0 { 0 } else { 1 };
    match cheat_sync::toggle_cheat_field(mem, root_addr, &name, new_value) {
        Ok(Some(v)) => log!(output, "Cheat '{name}' is now {}", if v != 0 { "ON" } else { "OFF" }),
        Ok(None) => log!(output, "WARNING: Unknown cheat '{name}'."),
        Err(e) => log!(output, "Failed to toggle cheat '{name}': {e}"),
    }
}

/// `/cheat speed [multiplier|off]`: with no argument, shows the current
/// multiplier; otherwise sets it live (1.0 / `off` = normal). Only the
/// multiplier's own 4 bytes are written, see `cheat_sync::set_speed_multiplier`.
fn cmd_cheat_speed(arg: Option<&str>, emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let Some(arg) = arg else {
        let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
        match cheat_sync::read_cheat_flags(mem, root_addr) {
            Ok(flags) => {
                let bits = flags.speed_multiplier_bits; // copy out of the packed struct
                let speed = f32::from_bits(bits);
                let normal = if speed == 1.0 || speed == 0.0 { " (normal)" } else { "" };
                log!(output, "Speed multiplier is {speed:.1}x{normal}.");
            },
            Err(e) => log!(output, "Couldn't read cheat flags: {e}"),
        }
        log!(output, "Usage: /cheat speed <multiplier|off>  (1.0 = normal, e.g. /cheat speed 2.5)");
        return;
    };

    let multiplier = match cheat_sync::parse_speed_multiplier(arg) {
        Ok(m) => m,
        Err(msg) => {
            log!(output, "WARNING: {msg}");
            return;
        },
    };
    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    match cheat_sync::set_speed_multiplier(mem, root_addr, multiplier) {
        Ok(()) => {
            if multiplier == 1.0 {
                log!(output, "Speed multiplier reset to normal (1.0x).");
            } else {
                log!(output, "Speed multiplier set to {multiplier:.1}x.");
                if multiplier > cheat_sync::SPEED_COLLISION_WARN_ABOVE {
                    log!(
                        output,
                        "WARNING: Above {:.1}x can cause collision issues.",
                        cheat_sync::SPEED_COLLISION_WARN_ABOVE
                    );
                }
            }
        },
        Err(e) => log!(output, "Failed to set speed multiplier: {e}"),
    }
}

/// Records a `[Hint]` print, replacing an earlier entry for the same hint
/// (the server re-sends it with a changed "(found)" status).
fn record_hint(hints: &mut Vec<(String, String)>, text: String) {
    let key = text
        .trim_end()
        .trim_end_matches("(not found)")
        .trim_end_matches("(found)")
        .trim_end()
        .to_string();
    match hints.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = text,
        None => hints.push((key, text)),
    }
}

fn cmd_hints(sync: &SyncState, output: &EventSink) {
    if sync.hints.is_empty() {
        log!(output, "No hints received yet.");
        return;
    }
    log!(output, "=== Hints ({}) ===", sync.hints.len());
    for (_, text) in &sync.hints {
        log!(output, "{text}");
    }
}

/// `/deathlink` and `/breathlink`: toggles the tag and resends the full
/// tag set. While a tag is on, the main loop sends a link when Link's
/// health/stamina hits 0 and applies incoming links in game (see `links.rs`).
fn cmd_toggle_tag(
    tag: &str,
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    sync: &mut SyncState,
    output: &EventSink,
) {
    let Some(client) = connection.as_mut().and_then(|c| c.client_mut()).filter(|_| ap_connected) else {
        log!(output, "Not connected to a server yet.");
        return;
    };
    let enabled = !sync.active_tags.contains(tag);
    let mut tags = sync.active_tags.clone();
    if enabled {
        tags.insert(tag.to_string());
    } else {
        tags.remove(tag);
    }
    match client.update_connection(None, Some(tags.iter().map(|t| t.as_str()))) {
        Ok(()) => {
            sync.active_tags = tags;
            log!(output, "{tag} is now {}", if enabled { "ON" } else { "OFF" });
        },
        Err(e) => log!(output, "Failed to update tags: {e}"),
    }
}

fn cmd_spawn_actor(args: &[&str], emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let Some(&actor_token) = args.first() else {
        log!(output, "Usage: /spawn_actor <ACTORID name|id> [param1] [oarc]");
        log!(output, "Example: /spawn_actor B_LASTBOSS 0xFFFFFFC0 BLasBos");
        return;
    };
    let actor_map = actorid::load_actorid_map();
    let Some(actor_id) = actorid::resolve_actor_id(&actor_map, actor_token) else {
        if actor_map.is_empty() {
            log!(output, "WARNING: Unknown ACTORID '{actor_token}', and actor.rs couldn't be found for name lookups — use a numeric id.");
        } else {
            log!(output, "WARNING: Unknown ACTORID '{actor_token}'. Use a valid ACTORID enum name or numeric id.");
        }
        return;
    };
    spawn_actor_resolved(actor_id, &actor_map, args, emulator, output);
}

/// Compatibility alias for `/spawn_actor B_LASTBOSS 0xFFFFFFC0 BLasBos`.
fn cmd_spawn_demise(emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    /// `B_LASTBOSS`'s value in rust-additions' `actor.rs` at the time this
    /// was written; only used if `actor.rs` can't be found at runtime.
    const B_LASTBOSS_FALLBACK: u16 = 0x14D;
    let actor_map = actorid::load_actorid_map();
    let actor_id = actorid::resolve_actor_id(&actor_map, "B_LASTBOSS").unwrap_or(B_LASTBOSS_FALLBACK);
    let args = ["B_LASTBOSS", "0xFFFFFFC0", "BLasBos"];
    spawn_actor_resolved(actor_id, &actor_map, &args, emulator, output);
}

fn spawn_actor_resolved(
    actor_id: u16,
    actor_map: &HashMap<String, u16>,
    args: &[&str],
    emulator: &mut Option<(Backend, usize)>,
    output: &EventSink,
) {
    let mut param1: u32 = 0xFFFF_FFFF;
    let mut oarc = args.get(2).map(|s| s.to_string()).unwrap_or_default();
    if let Some(p1) = args.get(1) {
        match parse_int_auto(p1) {
            Some(v) => param1 = (v & 0xFFFF_FFFF) as u32,
            None => {
                // If param1 is omitted, allow /spawn_actor <id> <oarc>.
                if oarc.is_empty() {
                    oarc = p1.to_string();
                } else {
                    log!(output, "WARNING: Invalid param1 '{p1}'. Use decimal or 0x-prefixed hex.");
                    return;
                }
            },
        }
    }
    let mut oarc = oarc.trim().to_string();
    if oarc.is_empty() {
        let boss = actorid::resolve_actor_id(actor_map, "B_LASTBOSS").unwrap_or(0x14D);
        if actor_id == boss {
            oarc = "BLasBos".to_string();
        }
    }

    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    match ipc_requests::spawn_request(mem, root_addr, actor_id, param1, 0xFFFF_FFFF, &oarc) {
        Ok(()) => {
            let oarc_text = if oarc.is_empty() { String::new() } else { format!(", OARC '{oarc}'") };
            log!(output, "Spawn request sent: actor={actor_id:#06x}, param1={param1:#010x}{oarc_text}.");
        },
        Err(e) => log!(output, "WARNING: Could not send spawn request: {e}"),
    }
}

fn cmd_flag(args: &[&str], emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let type_names: Vec<&str> = FLAG_TYPES.iter().map(|(n, _)| *n).collect();
    let op_names: Vec<&str> = FLAG_OPS.iter().map(|(n, _)| *n).collect();

    let flag_type = args.first().map(|a| a.to_lowercase()).unwrap_or_default();
    let operation = args.get(1).map(|a| a.to_lowercase()).unwrap_or_default();
    let flag_id_str = args.get(2).copied().unwrap_or("");
    let extra_str = args.get(3).copied().unwrap_or("");

    if flag_type.is_empty() || operation.is_empty() || flag_id_str.is_empty() {
        log!(output, "Usage: /flag <storyflag|sceneflag|itemflag|dungeonflag> <get|set|unset> <id|all> [value_or_scene]");
        log!(output, "  storyflag/itemflag: optional 4th arg is a VALUE (for counter flags, e.g. /flag itemflag set 0x1ED 99)");
        log!(output, "  sceneflag/dungeonflag: optional 4th arg is a SCENE INDEX (default: current scene)");
        log!(output, "Types: {}", type_names.join(", "));
        log!(output, "Ops:   {}", op_names.join(", "));
        return;
    }
    let Some(&(_, type_code)) = FLAG_TYPES.iter().find(|(n, _)| *n == flag_type) else {
        log!(output, "WARNING: Unknown flag type '{flag_type}'. Available: {}", type_names.join(", "));
        return;
    };
    let Some(&(_, op_code)) = FLAG_OPS.iter().find(|(n, _)| *n == operation) else {
        log!(output, "WARNING: Unknown operation '{operation}'. Available: {}", op_names.join(", "));
        return;
    };

    // --- "all" keyword ---
    if flag_id_str.eq_ignore_ascii_case("all") {
        let mut value: i64 = if operation == "set" { 1 } else { 0 };
        if !extra_str.is_empty() {
            match parse_int_auto(extra_str) {
                Some(v) => value = v,
                None => {
                    log!(output, "WARNING: Invalid value '{extra_str}'. Use decimal or 0x-prefixed hex.");
                    return;
                },
            }
        }
        let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
        set_all_flags(mem, root_addr, &flag_type, type_code, op_code, value as u16, output);
        return;
    }

    // --- Single flag ---
    let Some(flag_id) = parse_int_auto(flag_id_str) else {
        log!(output, "WARNING: Invalid flag id '{flag_id_str}'. Use decimal or 0x-prefixed hex.");
        return;
    };
    let mut value: i64 = if operation == "set" { 1 } else { 0 };
    let mut scene_index: u16 = ap_ipc::SCENE_INDEX_CURRENT;
    if !extra_str.is_empty() {
        let Some(extra) = parse_int_auto(extra_str) else {
            log!(output, "WARNING: Invalid value/scene '{extra_str}'. Use decimal or 0x-prefixed hex.");
            return;
        };
        if flag_type == "storyflag" || flag_type == "itemflag" {
            value = extra;
        } else {
            scene_index = extra as u16;
        }
    }

    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    match ipc_requests::flag_request(mem, root_addr, type_code, op_code, flag_id as u16, value as u16, scene_index) {
        Ok(result) => {
            let scene_text = if scene_index == ap_ipc::SCENE_INDEX_CURRENT {
                String::new()
            } else {
                format!(" (scene {scene_index})")
            };
            let verb = match operation.as_str() {
                "get" => "=",
                "set" => "set ->",
                _ => "unset ->",
            };
            log!(output, "{flag_type} {flag_id} ({flag_id:#X}){scene_text} {verb} {result}");
        },
        Err(e) => log!(
            output,
            "WARNING: Flag request failed or timed out ({e}). Ensure the emulator is connected and the game \
             is running with the mod loaded."
        ),
    }
}

/// `/flag <type> <op> all [value]`: one request per flag (storyflags
/// 0..2048, itemflags 0..1024, scene/dungeon flags 26 scenes x 128).
/// Blocks this worker thread for the duration (each request takes about a
/// game frame), so server events pause until it finishes. Setting flags
/// indiscriminately can break game progression.
fn set_all_flags(
    mem: &mut Backend,
    root_addr: usize,
    flag_type_name: &str,
    type_code: u8,
    op_code: u8,
    value: u16,
    output: &EventSink,
) {
    let plan: Vec<(u16, u16)> = match flag_type_name {
        "storyflag" => (0..2048u16).map(|id| (id, ap_ipc::SCENE_INDEX_CURRENT)).collect(),
        "itemflag" => (0..1024u16).map(|id| (id, ap_ipc::SCENE_INDEX_CURRENT)).collect(),
        "sceneflag" | "dungeonflag" => {
            (0..26u16).flat_map(|scene| (0..128u16).map(move |id| (id, scene))).collect()
        },
        other => {
            log!(output, "WARNING: Unsupported flag type for 'all': {other}");
            return;
        },
    };
    log!(
        output,
        "Running {} {flag_type_name} requests (value {value}). This blocks the client for a bit \
         and can break game progression...",
        plan.len()
    );
    for (i, (flag_id, scene)) in plan.iter().enumerate() {
        if let Err(e) = ipc_requests::flag_request(mem, root_addr, type_code, op_code, *flag_id, value, *scene) {
            log!(output, "WARNING: Stopped at {flag_type_name} {flag_id} (scene {scene}): {e}");
            return;
        }
        if i % 500 == 499 {
            vlog!("  {flag_type_name} progress: {}/{}", i + 1, plan.len());
        }
    }
    log!(output, "Finished processing all {flag_type_name}s (value {value}).");
}

/// Optional `/warp` destination settings. `None` = not specified.
#[derive(Default)]
struct WarpOpts {
    layer:    Option<u8>,
    room:     Option<u8>,
    entrance: Option<u8>,
    night:    Option<bool>,
    trial:    Option<bool>,
}

/// Positional order of the optional `/warp` arguments after the stage.
const WARP_POSITIONAL: [&str; 5] = ["layer", "room", "entrance", "night", "trial"];

fn warp_u8(name: &str, text: &str) -> Result<u8, String> {
    let n = parse_int_auto(text)
        .ok_or_else(|| format!("Invalid {name} '{text}'. Use decimal or 0x-prefixed hex."))?;
    u8::try_from(n).map_err(|_| format!("{name} {n} out of range (0-255)."))
}

fn warp_bool(name: &str, text: &str) -> Result<bool, String> {
    match text.to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "night" | "trial" => Ok(true),
        "0" | "false" | "no" | "off" | "day" | "none" => Ok(false),
        _ => Err(format!("Invalid {name} '{text}'. Use 0 or 1.")),
    }
}

fn apply_warp_option(opts: &mut WarpOpts, key: &str, text: &str) -> Result<(), String> {
    match key.to_lowercase().as_str() {
        "layer" => opts.layer = Some(warp_u8("layer", text)?),
        "room" => opts.room = Some(warp_u8("room", text)?),
        "entrance" | "entr" => opts.entrance = Some(warp_u8("entrance", text)?),
        "night" => opts.night = Some(warp_bool("night", text)?),
        "trial" => opts.trial = Some(warp_bool("trial", text)?),
        other => {
            return Err(format!(
                "Unknown warp option '{other}'. Options: layer, room, entrance, night, trial."
            ))
        },
    }
    Ok(())
}

/// Splits `/warp` arguments (everything after the command) into the stage
/// text and its optional settings. Settings can be positional trailing
/// numbers in the order `layer room entrance night trial` (`-` skips one),
/// and/or named `key=value` tokens anywhere (e.g. `night=1 room=2`).
fn parse_warp_args(args: &[&str]) -> Result<(String, WarpOpts), String> {
    let mut opts = WarpOpts::default();
    let mut rest: Vec<&str> = Vec::new();
    for &tok in args {
        match tok.split_once('=') {
            Some((key, value)) => apply_warp_option(&mut opts, key, value)?,
            None => rest.push(tok),
        }
    }

    // Stage names can be multiple words ("Lanayru Mining Facility"), so only
    // trailing numeric (or `-`) tokens count as positional settings; the stage
    // itself always keeps at least one token.
    let mut positional: Vec<&str> = Vec::new();
    while rest.len() > 1 && positional.len() < WARP_POSITIONAL.len() {
        let last = rest[rest.len() - 1];
        if last == "-" || parse_int_auto(last).is_some() {
            positional.push(rest.pop().unwrap());
        } else {
            break;
        }
    }
    positional.reverse();
    for (key, tok) in WARP_POSITIONAL.iter().zip(positional) {
        if tok != "-" {
            apply_warp_option(&mut opts, key, tok)?;
        }
    }

    Ok((rest.join(" "), opts))
}

fn cmd_warp(args: &[&str], emulator: &mut Option<(Backend, usize)>, sync: &mut SyncState, output: &EventSink) {
    if args.is_empty() {
        log!(output, "Usage: /warp start");
        log!(output, "       /warp <stage name or stage id> [layer] [room] [entrance] [night] [trial]");
        log!(output, "  All settings after the stage are optional and default to 0 (day, no trial unless the stage is a Silent Realm).");
        log!(output, "  Use '-' to skip one positionally, or name them: /warp F000 night=1 room=2 entrance=3");
        log!(output, "  night and trial take 0 or 1. Example: /warp F000 0 0 3 1  (layer 0, room 0, entrance 3, night)");
        return;
    }

    let (mode, stage_code, opts, target_desc);
    if args[0].eq_ignore_ascii_case("start") {
        if args.len() > 1 {
            log!(output, "WARNING: /warp start doesn't take any other arguments, ignoring them");
        }
        mode = ap_ipc::WARP_MODE_START;
        stage_code = "";
        opts = WarpOpts { layer: Some(0xFF), ..WarpOpts::default() };
        target_desc = "start".to_string();
    } else {
        let (target, parsed) = match parse_warp_args(args) {
            Ok(v) => v,
            Err(msg) => {
                log!(output, "WARNING: {msg}");
                return;
            },
        };
        let Some(code) = stages::resolve_stage_code(&target) else {
            log!(
                output,
                "WARNING: Unknown stage '{target}'. Use a stage id (e.g. F000) or a name from the in-game map \
                 (e.g. Skyloft, Lanayru Mining Facility)."
            );
            return;
        };

        let mut parts: Vec<String> = Vec::new();
        if let Some(v) = parsed.layer {
            parts.push(format!("layer {v}"));
        }
        if let Some(v) = parsed.room {
            parts.push(format!("room {v}"));
        }
        if let Some(v) = parsed.entrance {
            parts.push(format!("entrance {v}"));
        }
        if let Some(v) = parsed.night {
            parts.push(if v { "night" } else { "day" }.to_string());
        }
        if let Some(v) = parsed.trial {
            parts.push(if v { "trial" } else { "no trial" }.to_string());
        }
        target_desc = if parts.is_empty() { code.to_string() } else { format!("{code} ({})", parts.join(", ")) };

        mode = ap_ipc::WARP_MODE_STAGE;
        stage_code = code;
        opts = parsed;
    }

    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    match ipc_requests::warp_request_ex(
        mem,
        root_addr,
        mode,
        stage_code,
        opts.layer.unwrap_or(0),
        opts.room.unwrap_or(0),
        opts.entrance.unwrap_or(0),
        opts.night,
        opts.trial,
    ) {
        Ok(0) => {
            sync.warp_suppress_until = Some(Instant::now() + WARP_SUPPRESS_TRANSITIONS);
            log!(output, "Warping to {target_desc}...");
        },
        Ok(_) => log!(output, "WARNING: Warp request was rejected by the game (invalid state or destination)."),
        Err(e) => log!(
            output,
            "WARNING: Warp request failed or timed out ({e}). Ensure the emulator is connected and the game \
             is running with the mod loaded."
        ),
    }
}

/// Largest absolute coordinate `/tp` accepts. Real stage coordinates stay far
/// below this; the cap only exists to catch typos (an extra few zeros) before
/// they fling Link out of the world.
const TP_MAX_ABS_COORD: f32 = 1_000_000.0;

/// Parses `/tp` arguments: exactly three finite numbers (x y z). A trailing
/// comma on a token is tolerated (`/tp 1, 2, 3`). Returns a user-facing error
/// message on bad input.
fn parse_tp_args(args: &[&str]) -> Result<(f32, f32, f32), String> {
    if args.len() != 3 {
        return Err(format!("Expected 3 coordinates (x y z), got {}.", args.len()));
    }
    let mut coords = [0.0f32; 3];
    for ((slot, name), tok) in coords.iter_mut().zip(["x", "y", "z"]).zip(args) {
        let value: f32 = tok
            .trim_end_matches(',')
            .parse()
            .map_err(|_| format!("Invalid {name} '{tok}'. Use a number like 1234.5 or -80."))?;
        if !value.is_finite() || value.abs() > TP_MAX_ABS_COORD {
            return Err(format!("{name} must be a finite number within +/-{TP_MAX_ABS_COORD:.0}."));
        }
        *slot = value;
    }
    Ok((coords[0], coords[1], coords[2]))
}

/// `/tp <x> <y> <z>`: moves Link to that world position in the CURRENT stage.
/// This is a position write only -- it does not load a stage (use `/warp` for
/// that), so coordinates are only meaningful for the stage you're standing in.
fn cmd_tp(args: &[&str], emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    if args.is_empty() {
        log!(output, "Usage: /tp <x> <y> <z>");
        log!(output, "  Moves Link to that world position in the current stage. Example: /tp 1250.5 300 -4000");
        log!(output, "  This doesn't change stages; use /warp for that.");
        return;
    }
    let (x, y, z) = match parse_tp_args(args) {
        Ok(v) => v,
        Err(msg) => {
            log!(output, "WARNING: {msg} Usage: /tp <x> <y> <z>");
            return;
        },
    };

    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    match ipc_requests::teleport_request(mem, root_addr, x, y, z) {
        Ok(ap_ipc::TELEPORT_RESPONSE_OK) => log!(output, "Teleported to ({x}, {y}, {z})."),
        Ok(ap_ipc::TELEPORT_RESPONSE_NO_PLAYER) => log!(
            output,
            "WARNING: Teleport rejected: there's no player right now (title screen or loading?)."
        ),
        Ok(ap_ipc::TELEPORT_RESPONSE_BAD_COORDS) => {
            log!(output, "WARNING: Teleport rejected: the game says a coordinate wasn't a finite number.")
        },
        Ok(other) => log!(output, "WARNING: Teleport request returned unexpected response code {other}."),
        Err(e) => log!(
            output,
            "WARNING: Teleport request failed or timed out ({e}). Ensure the emulator is connected and the game \
             is running with the mod loaded (IPC v{AP_IPC_SUPPORTED_VERSION})."
        ),
    }
}

/// Reads a null-terminated ASCII field (stage names/suffixes) into a String.
fn c_str(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// `/datastorage <key|suffix|entrance>`: reads DataStorage values from the server and prints
/// them. A plain name is taken as a suffix of this seed + slot's `sshd_rs_` keys, `sshd_*` is
/// used as the full key, and `entrance` reads both entrance keys (start spawn and discoveries).
fn cmd_datastorage(
    args: &[&str],
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    sync: &mut SyncState,
    output: &EventSink,
) {
    let Some(client) = connection.as_mut().and_then(|c| c.client_mut()).filter(|_| ap_connected) else {
        log!(output, "Not connected/authenticated to an Archipelago server yet.");
        return;
    };
    if args.is_empty() {
        log!(output, "Usage: /datastorage <list|entrance|key suffix|sshd_* key>. A plain name is a suffix of this slot's keys (e.g. entrance_discoveries).");
        return;
    }
    let seed = client.seed_name().to_string();
    let slot = client.this_player().name().to_string();
    let prefix = format!("sshd_rs_{seed}_{slot}_");
    let mut keys: Vec<String> = Vec::new();
    for arg in args {
        let arg: &str = arg;
        if arg == "list" {
            keys.extend(DATASTORAGE_SUFFIXES.iter().map(|suffix| format!("{prefix}{suffix}")));
        } else if arg == "entrance" {
            keys.push(format!("{prefix}entrance_start_spawn"));
            keys.push(format!("{prefix}entrance_discoveries"));
        } else if arg.starts_with("sshd_") {
            keys.push(arg.to_string());
        } else {
            keys.push(format!("{prefix}{arg}"));
        }
    }
    if args.contains(&"list") {
        log!(output, "DataStorage keys for seed {seed}, slot {slot}:");
    } else {
        log!(output, "Reading {} DataStorage key(s)...", keys.len());
    }
    let reply = client.get(keys.clone());
    sync.pending_gets.push(PendingDatastoreGet { keys, reply, asked_at: Instant::now() });
}

/// Prints any `/datastorage` replies that have arrived, and gives up on reads that have waited
/// longer than `DATASTORAGE_GET_TIMEOUT`.
fn poll_datastorage_replies(pending: &mut Vec<PendingDatastoreGet>, output: &EventSink) {
    pending.retain_mut(|p| match p.reply.try_recv() {
        Ok(Ok(values)) => {
            let single = p.keys.len() == 1;
            for key in &p.keys {
                match values.get(key) {
                    Some(value) if !value.is_null() => {
                        if single {
                            match serde_json::to_string_pretty(value) {
                                Ok(text) => log!(output, "{}:\n{}", key, text),
                                Err(e) => log!(output, "{}: could not format value: {e}", key),
                            }
                        } else {
                            let text = value.to_string();
                            let shown: String = text.chars().take(DATASTORAGE_LINE_CAP).collect();
                            if shown.len() < text.len() {
                                log!(output, "{}: {}...", key, shown);
                            } else {
                                log!(output, "{}: {}", key, shown);
                            }
                        }
                    },
                    _ => log!(output, "{}: (not set)", key),
                }
            }
            false
        },
        Ok(Err(e)) => {
            log!(output, "{}: server error: {e}", p.keys.join(", "));
            false
        },
        Err(_) if p.asked_at.elapsed() > DATASTORAGE_GET_TIMEOUT => {
            log!(output, "{}: no reply from the server", p.keys.join(", "));
            false
        },
        Err(_) => true,
    });
}

/// `/stage_info`: prints the game's current stage-loading state (from
/// `AP_IPC_ROOT.stage_info`, refreshed every frame by the game from the
/// CURRENT_*/NEXT_* globals and STAGE_MGR), plus the pending next-stage values.
fn cmd_stage_info(emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    let raw = match mem.read_bytes(
        root_addr + offsets::STAGE_INFO,
        std::mem::size_of::<ap_ipc::ApStageInfo>(),
    ) {
        Ok(raw) => raw,
        Err(e) => {
            log!(output, "WARNING: Couldn't read stage info ({e}). Is the game running the matching mod version (IPC v{AP_IPC_SUPPORTED_VERSION})?");
            return;
        },
    };
    let info: ap_ipc::ApStageInfo = ap_ipc::bytes::read(&raw);

    // Copy packed fields to locals before formatting (no references into
    // packed structs).
    let (stage_name, stage_suffix) = (info.stage_name, info.stage_suffix);
    let (fade_frames, room, layer, entrance) = (info.fade_frames, info.room, info.layer, info.entrance);
    let (night, trial, unk) = (info.night, info.trial, info.unk);
    let (layer_copy, respawn_type) = (info.layer_copy, info.respawn_type);
    let (next_stage_name, next_stage_suffix) = (info.next_stage_name, info.next_stage_suffix);
    let (next_fade_frames, next_room, next_layer) = (info.next_fade_frames, info.next_room, info.next_layer);
    let (next_entrance, next_night, next_trial, next_unk) =
        (info.next_entrance, info.next_night, info.next_trial, info.next_unk);
    let (stage_mgr_valid, in_trigger) = (info.stage_mgr_valid, info.in_actually_trigger_entrance);

    let name = c_str(&stage_name);
    if name.is_empty() {
        log!(output, "No stage loaded yet.");
        return;
    }
    let suffix = c_str(&stage_suffix);
    let yes_no = |v: u8| if v != 0 { "Yes" } else { "No" };

    log!(output, "=== Stage Info ===");
    log!(output, "  Stage:        {name}");
    if !suffix.is_empty() {
        log!(output, "  Suffix:       {suffix}");
    }
    log!(output, "  Layer:        {layer}");
    log!(output, "  Room:         {room}");
    log!(output, "  Entrance:     {entrance}");
    log!(output, "  Night:        {} ({night})", yes_no(night));
    log!(output, "  Trial:        {} ({trial})", yes_no(trial));
    log!(output, "  Fade Frames:  {fade_frames}");
    log!(output, "  Layer (copy): {layer_copy}");
    log!(output, "  Respawn Type: {respawn_type}");
    log!(output, "  Unknown:      {unk}");

    let next_name = c_str(&next_stage_name);
    if !next_name.is_empty() {
        let next_suffix = c_str(&next_stage_suffix);
        let next_suffix = if next_suffix.is_empty() { String::new() } else { format!(" (suffix {next_suffix})") };
        log!(output, "--- Next / last requested transition ---");
        log!(
            output,
            "  {next_name}{next_suffix}: layer {next_layer}, room {next_room}, entrance {next_entrance}, \
             night {}, trial {}, fade frames {next_fade_frames}, unknown {next_unk}",
            yes_no(next_night),
            yes_no(next_trial)
        );
    }
    log!(
        output,
        "  Stage manager: {}, entrance trigger in progress: {}",
        if stage_mgr_valid != 0 { "present" } else { "null" },
        yes_no(in_trigger)
    );
}

/// `/player_info`: prints the player actor's live state (from
/// `AP_IPC_ROOT.player_info`, refreshed every frame by the game) plus stamina
/// (from `player_vitals`, which already accounts for per-stage offsets).
/// This is a snapshot of the moment the command runs, not a live readout.
fn cmd_player_info(emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    let raw = match mem.read_bytes(
        root_addr + offsets::PLAYER_INFO,
        std::mem::size_of::<ap_ipc::ApPlayerInfo>(),
    ) {
        Ok(raw) => raw,
        Err(e) => {
            log!(output, "WARNING: Couldn't read player info ({e}). Is the game running the matching mod version (IPC v{AP_IPC_SUPPORTED_VERSION})?");
            return;
        },
    };
    let info: ap_ipc::ApPlayerInfo = ap_ipc::bytes::read(&raw);

    // Copy packed fields to locals before formatting (no references into
    // packed structs).
    let valid = info.valid;
    if valid == 0 {
        log!(output, "No player right now (title screen or loading?).");
        return;
    }
    let (rot_x, rot_y, rot_z) = (info.rot_x, info.rot_y, info.rot_z);
    let (pos_x, pos_y, pos_z) = (info.pos_x, info.pos_y, info.pos_z);
    let (vel_x, vel_y, vel_z) = (info.vel_x, info.vel_y, info.vel_z);
    let (forward_speed, move_speed) = (info.forward_speed, info.move_speed);
    let action = info.current_action;
    let (held, pressed, current_pressed) =
        (info.held_buttons, info.triggered_buttons, info.current_pressed_button_flags);

    // Stamina lives in player_vitals (already resolved for F103/B301 by the game).
    let stamina = mem
        .read_bytes(
            root_addr + offsets::PLAYER_VITALS,
            std::mem::size_of::<ap_ipc::ApPlayerVitals>(),
        )
        .map(|raw| {
            let vitals: ap_ipc::ApPlayerVitals = ap_ipc::bytes::read(&raw);
            vitals.stamina
        });

    // Raw u16 angle (0x10000 = a full turn) -> degrees.
    let deg = |raw: u16| raw as f32 * 360.0 / 65536.0;
    let action_text = match crate::player_actions::action_name(action) {
        Some(name) => format!("{name} ({action:#X})"),
        None => format!("unknown ({action:#X})"),
    };

    log!(output, "=== Player Info ===");
    match stamina {
        Ok(s) => log!(output, "  Stamina:         {s}"),
        Err(e) => log!(output, "  Stamina:         unreadable ({e})"),
    }
    log!(output, "  Pos X:           {pos_x:.3}");
    log!(output, "  Pos Y:           {pos_y:.3}");
    log!(output, "  Pos Z:           {pos_z:.3}");
    log!(output, "  Angle X:         {rot_x:#06X} ({:.2} deg)", deg(rot_x));
    log!(output, "  Angle Y:         {rot_y:#06X} ({:.2} deg)", deg(rot_y));
    log!(output, "  Angle Z:         {rot_z:#06X} ({:.2} deg)", deg(rot_z));
    log!(output, "  Forward Speed:   {forward_speed:.3}");
    log!(output, "  Move Speed:      {move_speed:.3}  (the value that actually drives walking/running)");
    log!(output, "  Velocity X:      {vel_x:.3}");
    log!(output, "  Velocity Y:      {vel_y:.3}");
    log!(output, "  Velocity Z:      {vel_z:.3}");
    log!(output, "  Current Action:  {action_text}");
    log!(output, "  Buttons Held:    {held:#06X} ({held:016b})");
    log!(output, "  Buttons Pressed: {pressed:#06X} ({pressed:016b})");
    log!(output, "  Current Pressed: {current_pressed:#06X} ({current_pressed:016b})");
}

fn cmd_go_mode(
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    emulator: &mut Option<(Backend, usize)>,
    reported_locations: &HashSet<i64>,
    output: &EventSink,
) {
    let Some(client) = connection.as_ref().and_then(|c| c.client()).filter(|_| ap_connected) else {
        log!(output, "Go Mode: no item requirements could be determined yet (connect to a slot first).");
        return;
    };

    // Owned item counts from everything the server has sent us...
    let mut owned: HashMap<String, i64> = HashMap::new();
    let mut seen: HashSet<(i64, i64, i64)> = HashSet::new(); // (location, sender slot, item id)
    for received in client.received_items() {
        *owned.entry(received.item().name().to_string()).or_insert(0) += 1;
        seen.insert((received.location().id(), received.sender().slot() as i64, received.item().id()));
    }

    // ...plus items of ours sitting in locations checked locally that the
    // server hasn't echoed back yet (slot_data's location_to_item_map).
    let own_slot = client.this_player().slot() as i64;
    let mut checked: HashSet<i64> = reported_locations.clone();
    checked.extend(client.checked_locations().map(|l| l.id()));
    let mut local_added = 0;
    for (&location, entry) in &client.slot_data().location_to_item_map {
        if entry.player != own_slot || !checked.contains(&location) {
            continue;
        }
        let code = if entry.item_id >= items::AP_CODE_BASE { entry.item_id } else { items::AP_CODE_BASE + entry.item_id };
        if seen.contains(&(location, own_slot, code)) {
            continue; // already counted from the server's list
        }
        if let Some(name) = items::go_mode_item_name(code) {
            *owned.entry(name.to_string()).or_insert(0) += 1;
            local_added += 1;
        }
    }
    if local_added > 0 {
        vlog!("[Go Mode] Counted {local_added} item(s) from locally checked locations not yet echoed by the server.");
    }

    // Boss-kill storyflags are read through the game (flag_request GET), so
    // this needs the emulator; without it dungeon bosses just count as not
    // defeated.
    let mut emulator_missing_logged = false;
    let mut boss_flag_set = |flag_id: u16| -> bool {
        match emulator.as_mut() {
            Some((mem, root_addr)) => ipc_requests::flag_request(
                mem,
                *root_addr,
                ap_ipc::FLAG_TYPE_STORYFLAG,
                ap_ipc::FLAG_OP_GET,
                flag_id,
                0,
                ap_ipc::SCENE_INDEX_CURRENT,
            )
            .map(|v| v != 0)
            .unwrap_or(false),
            None => {
                if !emulator_missing_logged {
                    emulator_missing_logged = true;
                    log!(output, "(Emulator not attached: dungeon boss progress can't be read.)");
                }
                false
            },
        }
    };

    let (requirements, notes) = go_mode::requirements(client.slot_data(), &owned, &mut boss_flag_set);
    if requirements.is_empty() {
        log!(output, "Go Mode: no item requirements could be determined yet (connect to a slot first).");
        return;
    }
    log!(output, "=== Go Mode Requirements ===");
    // Red: have nothing (0/X with X > 0). Yellow: some. Green: everything
    // (have >= need, which includes 0/0).
    for req in &requirements {
        let color = if req.met() {
            colors::SpanColor::Green
        } else if req.have <= 0 {
            colors::SpanColor::Red
        } else {
            colors::SpanColor::Yellow
        };
        let mark = if req.met() { "[x]" } else { "[ ]" };
        if req.parts.is_empty() {
            let line = format!("  {mark} {}: {}/{}", req.label, req.have, req.need);
            send(output, WorkerEvent::Print(vec![LogSpan::new(line, color)]));
        } else {
            // Named list (dungeon bosses): color each entry on its own --
            // completed green, not completed light yellow -- while the
            // surrounding text keeps the requirement's overall color.
            let title = req.label.split(" (").next().unwrap_or(&req.label);
            let mut spans = vec![LogSpan::new(format!("  {mark} {title} ("), color)];
            for (i, (name, done)) in req.parts.iter().enumerate() {
                if i > 0 {
                    spans.push(LogSpan::new(", ", color));
                }
                let part_color = if *done { colors::SpanColor::Green } else { colors::SpanColor::Yellow };
                spans.push(LogSpan::new(name.clone(), part_color));
            }
            spans.push(LogSpan::new(format!("): {}/{}", req.have, req.need), color));
            send(output, WorkerEvent::Print(spans));
        }
    }
    for note in notes {
        log!(output, "[Go Mode] {note}");
    }
}

fn cmd_received(connection: &mut Option<Connection<SlotData>>, ap_connected: bool, output: &EventSink) {
    let Some(client) = connection.as_ref().and_then(|c| c.client()).filter(|_| ap_connected) else {
        log!(output, "Not connected to a server yet.");
        return;
    };
    let items = client.received_items();
    if items.is_empty() {
        log!(output, "No items received yet.");
        return;
    }
    log!(output, "Received items ({}):", items.len());
    let skipped = items.len().saturating_sub(LIST_LINE_CAP);
    for received in items.iter().skip(skipped) {
        log!(output, "  {}. {} (from {})", received.index() + 1, received.item(), received.sender());
    }
    if skipped > 0 {
        log!(output, "  ...and {skipped} earlier item(s) not shown.");
    }
}

fn cmd_location_list(
    checked: bool,
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    output: &EventSink,
) {
    let Some(client) = connection.as_ref().and_then(|c| c.client()).filter(|_| ap_connected) else {
        log!(output, "Not connected to a server yet.");
        return;
    };
    let mut names: Vec<String> = if checked {
        client.checked_locations().map(|l| l.to_string()).collect()
    } else {
        client.unchecked_locations().map(|l| l.to_string()).collect()
    };
    names.sort();
    let label = if checked { "Checked" } else { "Missing" };
    if names.is_empty() {
        log!(output, "No {} locations.", label.to_lowercase());
        return;
    }
    log!(output, "{label} locations ({}):", names.len());
    for name in names.iter().take(LIST_LINE_CAP) {
        log!(output, "  {name}");
    }
    if names.len() > LIST_LINE_CAP {
        log!(output, "  ...and {} more not shown.", names.len() - LIST_LINE_CAP);
    }
}

/// `/kill` with no name: asks the game to kill our Link. The link monitor then
/// reports the resulting death (sent as DeathLink if that's on).
fn kill_own_link(emulator: &mut Option<(Backend, usize)>, output: &EventSink) {
    let Some((mem, root_addr)) = require_emulator(emulator, output) else { return };
    match links::request_kill(mem, root_addr) {
        Ok(()) => log!(output, "/kill: Link is being killed."),
        Err(e) => log!(output, "WARNING: /kill failed: {e}"),
    }
}

/// `/kill <SlotName>`: asks another Skyward Sword HD player's client to kill their
/// Link. Needs the host to allow it (`sshd_options.allow_kill_other_players`).
/// The target's client checks its own seed setting before acting.
fn cmd_kill(
    args: &[&str],
    connection: &mut Option<Connection<SlotData>>,
    ap_connected: bool,
    emulator: &mut Option<(Backend, usize)>,
    sync: &SyncState,
    output: &EventSink,
) {
    let Some(&target) = args.first() else {
        kill_own_link(emulator, output);
        return;
    };
    if !sync.kill_others_allowed {
        log!(
            output,
            "/kill {target} is disabled for this seed: the host hasn't enabled Allow Kill Other Players (host.yaml: sshd_options.allow_kill_other_players)."
        );
        return;
    }
    let Some(client) = connection.as_mut().and_then(|c| c.client_mut()).filter(|_| ap_connected) else {
        log!(output, "Not connected to a server yet.");
        return;
    };
    let my_alias = client.this_player().alias().to_string();
    if target.eq_ignore_ascii_case(&my_alias) {
        kill_own_link(emulator, output);
        return;
    }
    let found = client
        .players()
        .find(|p| p.alias().eq_ignore_ascii_case(target) || p.name().eq_ignore_ascii_case(target))
        .map(|p| (p.alias().to_string(), p.game().to_string()));
    let Some((target_alias, target_game)) = found else {
        log!(output, "No player named '{target}' in this multiworld. Try /players.");
        return;
    };
    if target_game != "Skyward Sword HD" {
        log!(output, "{target_alias} isn't playing Skyward Sword HD, so /kill can't reach them.");
        return;
    }
    // Broadcast with the target named in the data; only that player acts on it.
    let data = serde_json::json!({ "source": my_alias, "target": target_alias });
    match client.bounce(data, BounceOptions::new().tags([KILL_TAG])) {
        Ok(()) => log!(output, "Sent /kill to {target_alias}."),
        Err(e) => log!(output, "[Kill] failed to send: {e}"),
    }
}

fn cmd_players(connection: &mut Option<Connection<SlotData>>, ap_connected: bool, output: &EventSink) {
    let Some(client) = connection.as_ref().and_then(|c| c.client()).filter(|_| ap_connected) else {
        log!(output, "Not connected to a server yet.");
        return;
    };
    let mut players: Vec<_> = client.players().filter(|p| p.slot() != 0).collect();
    players.sort_by_key(|p| (p.team(), p.slot()));
    log!(output, "Players ({}):", players.len());
    for p in players {
        log!(output, "  {} {} ({}) — {}", p.slot(), p.alias(), p.name(), p.game());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tp_args_cases() {
        assert_eq!(parse_tp_args(&["1", "2.5", "-3"]), Ok((1.0, 2.5, -3.0)));
        assert_eq!(parse_tp_args(&["1,", "2,", "3"]), Ok((1.0, 2.0, 3.0)));
        assert_eq!(parse_tp_args(&["-0.5", "1e3", "0"]), Ok((-0.5, 1000.0, 0.0)));
        // wrong argument count
        assert!(parse_tp_args(&[]).is_err());
        assert!(parse_tp_args(&["1", "2"]).is_err());
        assert!(parse_tp_args(&["1", "2", "3", "4"]).is_err());
        // not numbers / not finite / absurdly large
        assert!(parse_tp_args(&["1", "two", "3"]).is_err());
        assert!(parse_tp_args(&["1,5", "2", "3"]).is_err());
        assert!(parse_tp_args(&["nan", "0", "0"]).is_err());
        assert!(parse_tp_args(&["0", "inf", "0"]).is_err());
        assert!(parse_tp_args(&["0", "0", "1e9"]).is_err());
    }
}
