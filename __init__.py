"""
Skyward Sword HD (SSHD) Archipelago World

This is an Archipelago integration for The Legend of Zelda: Skyward Sword HD
running on a supported Switch emulator (Ryujinx, yuzu, suyu, sudachi, eden).

Based on the original Skyward Sword (Wii/Dolphin) integration.
"""

import os
import sys
import logging
import zipfile
import json
import tempfile
import shutil
import atexit
import threading
import subprocess
from Options import OptionError
from base64 import b64encode
from copy import deepcopy
from dataclasses import fields
from pathlib import Path
from typing import Any, ClassVar, Tuple

# Add current directory to path for bundled modules
_current_dir = os.path.dirname(os.path.abspath(__file__))
if _current_dir not in sys.path:
    sys.path.insert(0, _current_dir)

from BaseClasses import Region, Location, Item, Tutorial, ItemClassification as IC, LocationProgressType
from worlds.AutoWorld import WebWorld, World
from worlds.Files import APPlayerContainer
from worlds.LauncherComponents import (
    Component,
    SuffixIdentifier,
    Type,
    components,
    launch_subprocess,
    icon_paths,
)

from .Items import ITEM_TABLE

# Locations whose in-game item carrier can only hold item ids 0-255, so the Bird
# Statue unlock items (ids 300-325) must not be placed there. The Lumpy Pumpkin
# chandelier reads its item id with a byte load in asm and has no spare
# instruction slot to widen it (see stagepatchhandler.py patch_chandelier_item).
EXTENDED_ITEM_ID_UNSUPPORTED_LOCATIONS = {"Lumpy Pumpkin - Item on Chandelier"}
from .Locations import LOCATION_TABLE
from .SSHD_Options import SSHDOptions, sshd_option_groups
from .Rules import set_rules, set_completion_condition
from .rando.ArcPatcher import patch_archipelago_logo, patch_archipelago_item_oarc, patch_key_item_oarcs
from .SSHDRWrapper import generate_sshd_rando_mod, extract_location_item_mapping, extract_custom_flag_mapping, AP_BLUE_CHEST_PLACEHOLDER


def _host_setting_enabled(section: str, key: str) -> bool:
    """Read a server-owner toggle from host.yaml. Missing or unreadable means off."""
    try:
        from Utils import get_options
        return bool((get_options().get(section) or {}).get(key, False))
    except Exception:
        return False

try:
    from platform_utils import get_default_sshd_extract_path, get_os_name
except ImportError:
    def get_os_name():
        import sys
        if sys.platform == "win32":
            return "windows"
        elif sys.platform == "linux":
            return "linux"
        else:
            return sys.platform
    def get_default_sshd_extract_path():
        from pathlib import Path
        return Path.home() / ".local" / "share" / "Archipelago" / "sshd_extract"
# Mock args to enable nogui mode before any sshd-rando imports
class NoGuiArgs:
    nogui = True
    debug = False

# Create mock module for util.arguments with get_program_args function
import types
util_arguments_mock = types.ModuleType('util.arguments')
util_arguments_mock.args = NoGuiArgs()
util_arguments_mock.get_program_args = lambda: NoGuiArgs()
sys.modules['util.arguments'] = util_arguments_mock

# Add sshd-rando-backend to path for patch generation
SSHD_RANDO_PATH = Path(__file__).parent / "sshd-rando-backend"
SSHD_RANDO_TEMP_DIR = None  # Will hold temp directory if extracted from zip

# Check if we're running from a zip file (.apworld)
if hasattr(sys.modules[__name__], '__loader__') and hasattr(sys.modules[__name__].__loader__, 'archive'):
    # Running from .apworld zip - need to extract to temp directory
    # because sshd-rando-backend uses file I/O operations that don't work on zip contents
    # and C-extension packages (.pyd/.so) cannot be imported from inside a zip.
    apworld_path = Path(sys.modules[__name__].__loader__.archive)
    
    # Create temp directory for extraction
    SSHD_RANDO_TEMP_DIR = tempfile.mkdtemp(prefix="sshd_rando_")
    temp_backend_path = Path(SSHD_RANDO_TEMP_DIR) / "sshd-rando-backend"
    temp_deps_path = Path(SSHD_RANDO_TEMP_DIR) / "_bundled_deps"
    
    # Extract sshd-rando-backend AND _bundled_deps from the zip
    _EXTRACT_PREFIXES = ('sshd/sshd-rando-backend/', 'sshd/_bundled_deps/', 'sshd/_bundled_bin/')
    with zipfile.ZipFile(apworld_path, 'r') as zip_file:
        for file_info in zip_file.filelist:
            if not any(file_info.filename.startswith(p) for p in _EXTRACT_PREFIXES):
                continue
            # Remove 'sshd/' prefix to get relative path
            relative_path = file_info.filename[5:]  # Remove 'sshd/'
            # Skip bare directory entries
            if relative_path.rstrip('/') in ('sshd-rando-backend', '_bundled_deps', '_bundled_bin'):
                continue
            
            target_path = Path(SSHD_RANDO_TEMP_DIR) / relative_path
            
            # Create parent directories
            target_path.parent.mkdir(parents=True, exist_ok=True)
            
            # Extract the file
            if not file_info.is_dir():
                with zip_file.open(file_info.filename) as source:
                    with open(target_path, 'wb') as target:
                        target.write(source.read())
                # Preserve the executable bit for bundled Rust client
                # binaries on POSIX — zipfile.extract() doesn't restore
                # permission bits on its own, and without +x a Linux/macOS
                # binary would fail to launch even though it's present.
                if relative_path.startswith('_bundled_bin/') and sys.platform != "win32":
                    try:
                        current_mode = os.stat(target_path).st_mode
                        os.chmod(target_path, current_mode | 0o111)
                    except OSError:
                        pass
    
    # Add sshd-rando-backend at highest priority.
    sys.path.insert(0, str(temp_backend_path))

    # Add bundled deps right after the backend.  The _bundled_deps directory
    # contains .pyd files for multiple Python versions (cp311, cp312, cp313)
    # so the correct one is picked by importlib regardless of host version.
    if temp_deps_path.exists():
        sys.path.insert(1, str(temp_deps_path))
        # On Windows 3.8+, explicitly register the DLL search directory so
        # that any native extension (.pyd) and its transitive DLL deps can
        # be loaded from the temp extraction path.
        if sys.platform == "win32" and hasattr(os, "add_dll_directory"):
            try:
                os.add_dll_directory(str(temp_deps_path))
            except OSError:
                pass

    # Flush Python's import-finder caches so the freshly extracted
    # directories are recognised immediately.
    import importlib
    importlib.invalidate_caches()

    SSHD_RANDO_AVAILABLE = True
    RUST_CLIENT_BIN_DIR = Path(SSHD_RANDO_TEMP_DIR) / "_bundled_bin"
    
    # Register cleanup function to delete temp directory on exit
    def cleanup_temp_dir():
        if SSHD_RANDO_TEMP_DIR and Path(SSHD_RANDO_TEMP_DIR).exists():
            shutil.rmtree(SSHD_RANDO_TEMP_DIR, ignore_errors=True)
    atexit.register(cleanup_temp_dir)
    
elif SSHD_RANDO_PATH.exists():
    # Running from filesystem (dev mode) — look for a locally-built Rust
    # client under sshd-ap-client/dist/ (see build_ap_client.py) rather
    # than anything extracted from a zip.
    sys.path.insert(0, str(SSHD_RANDO_PATH))
    SSHD_RANDO_AVAILABLE = True
    RUST_CLIENT_BIN_DIR = Path(__file__).parent / "sshd-ap-client" / "dist"
else:
    SSHD_RANDO_AVAILABLE = False
    RUST_CLIENT_BIN_DIR = None

# Version information
AP_VERSION = [0, 6, 5]
WORLD_VERSION = [0, 7, 2]  # Starting at [BETA] 0.7.0 for SSHD
RANDO_VERSION = [0, 1, 0]


def _safe_wait_for_enter(prompt: str) -> None:
    """Best-effort pause for interactive terminals; no-op when stdin is unavailable."""
    stdin_obj = getattr(sys, "stdin", None)
    if stdin_obj is None:
        return
    try:
        if hasattr(stdin_obj, "isatty") and not stdin_obj.isatty():
            return
    except Exception:
        return
    try:
        input(prompt)
    except (EOFError, RuntimeError):
        return


def _run_client_process(*args: str) -> None:
    """Run the SSHD client entrypoint in an isolated process."""
    import asyncio
    import colorama
    from . import SSHDClient as client_module

    # In launcher-spawned child processes on Windows, there is often no
    # attached console. Allocate one so users get a dedicated debug window.
    if sys.platform == "win32":
        try:
            import ctypes
            kernel32 = ctypes.windll.kernel32
            if kernel32.GetConsoleWindow() == 0 and kernel32.AllocConsole() != 0:
                sys.stdin = open("CONIN$", "r", encoding="utf-8", errors="replace")
                sys.stdout = open("CONOUT$", "w", encoding="utf-8", buffering=1, errors="replace")
                sys.stderr = open("CONOUT$", "w", encoding="utf-8", buffering=1, errors="replace")
        except Exception:
            pass

    logging.basicConfig(
        format="[%(name)s]: %(message)s",
        level=logging.DEBUG,
        force=True,
    )

    class DebugToTerminalOnly(logging.Filter):
        def filter(self, record):
            if record.levelno == logging.DEBUG:
                record.skip_gui = True
            return True

    root_logger = logging.getLogger()
    root_logger.setLevel(logging.DEBUG)
    for handler in root_logger.handlers:
        handler.setLevel(logging.DEBUG)
    root_logger.addFilter(DebugToTerminalOnly())

    colorama.just_fix_windows_console()
    client_module._enable_terminal_log_capture("sshd_client")

    client_args = list(args) if args else []

    # Launcher patch-only mode: if launched with an .apsshd file, install the
    # bundled romfs/exefs payload and exit without opening the client UI.
    patch_file = next((arg for arg in client_args if isinstance(arg, str) and arg.lower().endswith(".apsshd")), None)
    if patch_file:
        print("[SSHD Launcher] Patch install mode (.apsshd provided)")
        success, _ = client_module.install_patch(patch_file)
        if not success:
            print("[SSHD Launcher] Patch install failed")
        return

    asyncio.run(client_module.main(client_args or None))


def run_client(*args: str) -> None:
    """
    Launch the SSHD client through the Archipelago runtime.
    """
    print(f"Running SSHD Client with args: {args}")
    try:
        # Force a dedicated process boundary so the launcher's Kivy app
        # and the SSHD client's Kivy app never share lifecycle/state.
        # The child process allocates its own console window and enables
        # DEBUG logging, so full runtime diagnostics stay visible.
        launch_subprocess(_run_client_process, name="SSHDClient", args=tuple(args))
    except Exception:
        _run_client_process(*args)


# Register the client launcher
components.append(
    Component(
        "Skyward Sword HD Client",
        func=run_client,
        component_type=Type.CLIENT,
        file_identifier=SuffixIdentifier(".apsshd"),
        icon="Skyward Sword HD"
    )
)
icon_paths["Skyward Sword HD"] = "ap:worlds.sshd/assets/icon.png"


def _rust_platform_tag() -> str:
    """Matches the tag convention build_ap_client.py uses when staging a
    binary, so this always looks in the right dist/<tag>/ subdirectory."""
    import platform as _platform
    system = _platform.system().lower()
    machine = _platform.machine().lower()
    if system == "windows":
        return "win_amd64"
    if system == "linux":
        return "manylinux2014_x86_64"
    if system == "darwin":
        return "macosx_11_0_arm64" if machine in ("arm64", "aarch64") else "macosx_10_9_x86_64"
    return f"{system}_{machine}"


def _find_rust_client_binary():
    """Locates the bundled Rust client binary for the current platform, if
    one was built and bundled (see build_ap_client.py / build_apworld.py).
    Returns None if not available — callers should fall back to the Python
    client in that case."""
    if RUST_CLIENT_BIN_DIR is None or not RUST_CLIENT_BIN_DIR.exists():
        return None
    binary_name = "ap-client.exe" if sys.platform == "win32" else "ap-client"
    candidate = RUST_CLIENT_BIN_DIR / _rust_platform_tag() / binary_name
    return candidate if candidate.exists() else None


def _run_rust_client_process(*args: str) -> None:
    """Launches the bundled Rust client binary as a subprocess, translating
    Archipelago's standard client args into what it expects.

    NOTE: on Linux/macOS, a launcher-spawned process typically has no
    visible terminal, so the Rust client's interactive "Enter slot name:"
    prompt (when no slot name is supplied) won't be visible. This works
    cleanly on Windows (a console is auto-allocated for a console-subsystem
    child process) but is a known gap elsewhere until this launches with an
    explicit terminal emulator per-platform, or the Rust client grows a way
    to take the slot name as a flag from a generated connection file.
    """
    client_args = list(args) if args else []

    # Patch-only mode (.apsshd) isn't something the Rust client does yet —
    # fall back to the Python installer for that specific case.
    patch_file = next((a for a in client_args if isinstance(a, str) and a.lower().endswith(".apsshd")), None)
    if patch_file:
        print("[SSHD Launcher] .apsshd patch install isn't implemented in the Rust client yet;")
        print("[SSHD Launcher] falling back to the Python client for patch installation.")
        _run_client_process(*args)
        return

    binary = _find_rust_client_binary()
    if binary is None:
        print("[SSHD Launcher] No Rust client binary bundled for this platform;")
        print("[SSHD Launcher] falling back to the Python client.")
        _run_client_process(*args)
        return

    # Archipelago typically passes a bare "server:port" positional arg (from
    # a .archipelago connection file or the launcher's "Connect" dialog).
    # Translate that into the Rust client's --connect flag; slot
    # name/password aren't provided this way today, so the Rust client
    # prompts for the slot name interactively in its own console window.
    connect_arg = next((a for a in client_args if isinstance(a, str) and not a.lower().endswith(".apsshd")), None)
    cmd = [str(binary)]
    if connect_arg:
        cmd += ["--connect", connect_arg]

    print(f"[SSHD Launcher] Launching Rust client: {' '.join(cmd)}")
    try:
        popen_kwargs = {}
        if sys.platform == "win32":
            # Guarantee a dedicated console window rather than relying on
            # Windows' default console-allocation heuristics.
            popen_kwargs["creationflags"] = subprocess.CREATE_NEW_CONSOLE
        subprocess.Popen(cmd, **popen_kwargs)
    except OSError as e:
        print(f"[SSHD Launcher] Failed to launch Rust client ({e}); falling back to the Python client.")
        _run_client_process(*args)


def run_rust_client(*args: str) -> None:
    """
    Launch the experimental Rust SSHD client, if one was bundled for this
    platform. See sshd-ap-client/README.md for what it does and doesn't
    support yet — this is NOT a full replacement for the Python client (no
    UI, missing several location-check mechanisms, hints, shop logic).
    """
    print(f"Running SSHD Rust Client (experimental) with args: {args}")
    try:
        launch_subprocess(_run_rust_client_process, name="SSHDRustClient", args=tuple(args))
    except Exception:
        _run_rust_client_process(*args)


# Register the experimental Rust client launcher as a SEPARATE entry so the
# existing, more feature-complete Python client stays the default. Falls
# back to the Python client automatically if no Rust binary was bundled for
# this platform (see _run_rust_client_process).
components.append(
    Component(
        "Skyward Sword HD Client (Rust, experimental)",
        func=run_rust_client,
        component_type=Type.CLIENT,
        file_identifier=SuffixIdentifier(".apsshd"),
        icon="Skyward Sword HD"
    )
)


class SSHDWeb(WebWorld):
    """
    Web interface for SSHD Archipelago.
    """
    tutorials = [Tutorial(
        "Skyward Sword HD Setup Guide",
        "A guide to setting up SSHD for Archipelago.",
        "English",
        "setup_en.md",
        "setup/en",
        ["Wesley-Playz"]
    )]
    theme = "ice"
    rich_text_options_doc = True
    option_groups = sshd_option_groups


class SSHDContainer(APPlayerContainer):
    """
    Container file for SSHD patches (.apsshd files).
    """
    game: str = "Skyward Sword HD"
    patch_file_ending: str = ".apsshd"

    def __init__(self, *args: Any, **kwargs: Any) -> None:
        if "data" in kwargs:
            self.data = kwargs["data"]
            del kwargs["data"]
        super().__init__(*args, **kwargs)

    def write_contents(self, opened_zipfile: zipfile.ZipFile) -> None:
        """Write patch data to the container file."""
        super().write_contents(opened_zipfile)
        # Store randomization data
        opened_zipfile.writestr("data", b64encode(bytes(json.dumps(self.data), "utf-8")))


# Progressive stage items — these exist in ITEM_TABLE for internal tier
# resolution (client maps "Progressive Bow" → "Iron Bow" → "Sacred Bow") but
# must NOT appear in item_name_to_id.  Exposing them would let /send bypass
# progressive logic (e.g. "/send Player1 Bow" fuzzy-matching "Iron Bow"
# instead of "Progressive Bow").
PROGRESSIVE_STAGE_ITEMS: set[str] = {
    # Sword stages (Progressive Sword covers all of these)
    "Goddess Sword", "Goddess Longsword", "Goddess White Sword",
    "Master Sword", "True Master Sword",
    # Bow stages (Progressive Bow covers these)
    "Iron Bow", "Sacred Bow",
    # Beetle stages (Progressive Beetle covers these)
    "Hook Beetle", "Quick Beetle", "Tough Beetle",
    # Slingshot stages (Progressive Slingshot covers these)
    "Scattershot",
    # Mitts stages (Progressive Mitts covers these)
    "Mogma Mitts",
    # Bug Net stages (Progressive Bug Net covers these)
    "Big Bug Net",
    # Wallet stages (Progressive Wallet covers these)
    "Big Wallet", "Giant Wallet", "Tycoon Wallet",
    # Pouch stages (Progressive Pouch covers these)
    "Pouch Expansion",
    # Loftwing stages (Progressive Loftwing covers these: Loftwing -> Spiral Charge)
    "Spiral Charge",
}


class SSHDWorld(World):
    """
    The Legend of Zelda: Skyward Sword HD
    
    An epic adventure where Link must rescue Zelda and stop the Demon King Ghirahim.
    Travel between the Surface and Sky, explore dungeons, and collect items across
    a vast interconnected world.
    """

    # Lock to serialize sshd-rando patch generation across players.
    # generate_output runs in parallel threads, but sshd-rando uses module-level
    # global state (text_table, etc.) that is not thread-safe.
    _sshd_patch_lock: ClassVar[threading.Lock] = threading.Lock()

    game: ClassVar[str] = "Skyward Sword HD"
    web = SSHDWeb()
    
    options_dataclass = SSHDOptions
    options: SSHDOptions
    
    topology_present: bool = True
    required_client_version: tuple[int, int, int] = (0, 5, 1)
    explicit_indirect_conditions: bool = False
    
    # Hint blacklist - locations that should not be hinted
    hint_blacklist: ClassVar[set[str]] = {
        # Tutorial locations that are too obvious
        "Skyloft - Sword Practice",
        "Skyloft - Knight Academy - First Chest",
    }
    
    # Non-local items: bugs and materials that should stay in SSHD only
    # These items can be found in random SSHD locations but won't be sent to other games
    non_local_items: ClassVar[set[str]] = {
        # Bugs (IDs 141-152)
        "Faron Grasshopper",
        "Woodland Rhino Beetle",
        "Deku Hornet",
        "Skyloft Mantis",
        "Volcanic Ladybug",
        "Blessed Butterfly",
        "Lanayru Ant",
        "Sand Cicada",
        "Gerudo Dragonfly",
        "Eldin Roller",
        "Sky Stag Beetle",
        "Starry Firefly",
        # Materials (IDs 161-176)
        "Hornet Larvae",
        "Bird Feather",
        "Tumbleweed",
        "Lizard Tail",
        "Eldin Ore",
        "Ancient Flower",
        "Amber Relic",
        "Dusk Relic",
        "Jelly Blob",
        "Monster Claw",
        "Monster Horn",
        "Ornamental Skull",
        "Evil Crystal",
        "Blue Bird Feather",
        "Golden Skull",
        "Goddess Plume",
    }
    
    # Item and location tables
    # Excludes progressive stage items (Iron Bow, Sacred Bow, etc.) so /send
    # can only target the progressive versions (Progressive Bow, etc.).
    item_name_to_id: ClassVar[dict[str, int]] = {
        name: data.code
        for name, data in ITEM_TABLE.items()
        if data.code is not None and name not in PROGRESSIVE_STAGE_ITEMS
    }
    
    location_name_to_id: ClassVar[dict[str, int]] = {
        name: data.code
        for name, data in LOCATION_TABLE.items()
        if data.code is not None
    }
    
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.created_regions: list[str] = []

    # Per-dungeon "require" toggles: AP option name for each dungeon.
    _REQUIRE_DUNGEON_OPTIONS: ClassVar[dict] = {
        "Skyview Temple": "require_skyview_temple",
        "Earth Temple": "require_earth_temple",
        "Lanayru Mining Facility": "require_lanayru_mining_facility",
        "Ancient Cistern": "require_ancient_cistern",
        "Sandship": "require_sandship",
        "Fire Sanctuary": "require_fire_sanctuary",
        "Sky Keep": "require_sky_keep",
    }

    def _user_chosen_dungeons(self) -> list[str]:
        """Dungeons the player explicitly chose to be required (empty = not used)."""
        return [
            dungeon
            for dungeon, option_name in self._REQUIRE_DUNGEON_OPTIONS.items()
            if getattr(self.options, option_name).value
        ]

    def _effective_required_dungeon_count(self) -> int:
        """Chosen dungeons override Required Dungeon Count when any are set."""
        chosen = self._user_chosen_dungeons()
        return len(chosen) if chosen else self.options.required_dungeon_count.value

    def _effective_include_sky_keep(self) -> bool:
        """Chosen dungeons override Include Sky Keep as a Dungeon when any are set."""
        chosen = self._user_chosen_dungeons()
        if chosen:
            return "Sky Keep" in chosen
        return bool(self.options.dungeons_include_sky_keep.value)
    
    def get_resolved_setting(self, setting_name: str, default: str = None) -> str:
        """
        Get a resolved setting value from sshd-rando.
        If the setting was "random", this returns what sshd-rando actually chose.
        """
        if hasattr(self, '_sshd_resolved_settings') and setting_name in self._sshd_resolved_settings:
            return self._sshd_resolved_settings[setting_name]
        return default

    # ── Config.yaml key → (AP option field, mapping_type, value_map) ─────
    # mapping_type: "toggle" | "toggle_custom" | "choice" | "range"
    _CONFIG_TO_AP_OPTION: ClassVar[dict] = {
        # Core Logic
        "logic_rules": ("logic_rules", "choice", {"all_locations_reachable": 0, "beatable_only": 1}),
        "item_pool": ("item_pool", "choice", {"minimal": 0, "standard": 1, "extra": 2, "plentiful": 3}),
        # Completion
        "required_dungeons": ("required_dungeon_count", "range", None),
        "triforce_required": ("triforce_required", "toggle", None),
        "triforce_shuffle": ("triforce_shuffle", "choice", {"vanilla": 0, "sky_keep": 1, "anywhere": 2}),
        "got_sword_requirement": ("gate_of_time_sword_requirement", "choice", {
            "goddess_sword": 0, "goddess_longsword": 1, "goddess_white_sword": 2,
            "master_sword": 3, "true_master_sword": 4,
        }),
        "got_dungeon_requirement": ("gate_of_time_dungeon_requirements", "choice", {"required": 0, "unrequired": 1}),
        "imp_2_skip": ("imp2_skip", "toggle", None),
        "skip_horde": ("skip_horde", "toggle", None),
        "skip_g3": ("skip_ghirahim3", "toggle", None),
        # Shuffles
        "gratitude_crystal_shuffle": ("gratitude_crystal_shuffle", "toggle", None),
        "stamina_fruit_shuffle": ("stamina_fruit_shuffle", "toggle", None),
        "pot_shuffle": ("pot_shuffle", "toggle", None),
        "pumpkin_shuffle": ("pumpkin_shuffle", "toggle", None),
        "barrel_shuffle": ("barrel_shuffle", "toggle", None),
        "tree_shuffle": ("tree_shuffle", "toggle", None),
        "sign_shuffle": ("sign_shuffle", "toggle", None),
        "grass_shuffle": ("grass_shuffle", "choice", {"off": 0, "bundles": 1, "blades": 2}),
        "npc_closet_shuffle": ("npc_closet_shuffle", "toggle_custom", {"randomized": 1, "vanilla": 0}),
        "hidden_item_shuffle": ("hidden_item_shuffle", "toggle", None),
        "rupee_shuffle": ("rupee_shuffle", "choice", {"vanilla": 0, "beginner": 1, "intermediate": 2, "advanced": 3}),
        "goddess_chest_shuffle": ("goddess_chest_shuffle", "toggle", None),
        "goddess_chest_unlock": ("goddess_chest_unlock", "choice", {"locked_until_struck": 0, "unlocked_after_goddess_sword": 1, "unlocked_from_start": 2}),
        "decouple_goddess_cubes_and_chests": ("decouple_goddess_cubes_and_chests", "toggle", None),
        "trial_treasure_shuffle": ("trial_treasure_shuffle", "range", None),
        "tadtone_shuffle": ("tadtone_shuffle", "toggle", None),
        "gossip_stone_treasure_shuffle": ("gossip_stone_treasure_shuffle", "toggle", None),
        # Keys & Maps
        "small_keys": ("small_key_shuffle", "choice", {"vanilla": 0, "own_region": 1, "overworld": 2, "anywhere": 3, "removed": 4}),
        "key_rings_in_pool": ("key_rings_in_pool", "toggle", None),
        "skeleton_key_in_pool": ("skeleton_key_in_pool", "toggle", None),
        "boss_keys": ("boss_key_shuffle", "choice", {"vanilla": 0, "own_dungeon": 1, "any_dungeon": 2, "own_region": 3, "overworld": 4, "anywhere": 5, "removed": 6}),
        "map_mode": ("map_shuffle", "choice", {"vanilla": 0, "own_dungeon_restricted": 1, "own_dungeon_unrestricted": 2, "any_dungeon": 3, "own_region": 4, "overworld": 5, "anywhere": 6}),
        # Entrances
        "randomize_entrances": ("randomize_entrances", "toggle", None),
        "randomize_dungeon_entrances": ("randomize_dungeons", "toggle", None),
        "randomize_trial_gate_entrances": ("randomize_trials", "toggle", None),
        "randomize_door_entrances": ("randomize_door_entrances", "toggle", None),
        "randomize_skykeep_layout": ("decouple_skykeep_layout", "toggle", None),
        "randomize_gate_of_time": ("randomize_gate_of_time", "toggle", None),
        "randomize_interior_entrances": ("randomize_interior_entrances", "toggle", None),
        "randomize_overworld_entrances": ("randomize_overworld_entrances", "toggle", None),
        "decouple_entrances": ("decouple_entrances", "toggle", None),
        "decouple_double_doors": ("decouple_double_doors", "toggle", None),
        # Music
        "randomize_music": ("music_randomization", "choice", {"vanilla": 0, "shuffle_music": 1, "shuffle_music_limit_vanilla": 2}),
        "cutoff_game_over_music": ("cutoff_game_over_music", "toggle", None),
        "archipelago_item_model": ("archipelago_item_model", "choice", {"letter": 0, "archipelago_logo": 1, "unofficial_archipelago_logo": 2}),
        # Advanced Randomization
        "enable_back_in_time": ("enable_back_in_time", "toggle", None),
        "underground_rupee_shuffle": ("underground_rupee_shuffle", "toggle", None),
        "beedle_shop_shuffle": ("beedle_shop_shuffle", "choice", {"vanilla": 0, "junk_only": 1, "randomized": 2}),
        "random_bottle_contents": ("random_bottle_contents", "toggle", None),
        "randomize_shop_prices": ("randomize_shop_prices", "toggle", None),
        "ammo_availability": ("ammo_availability", "choice", {"scarce": 0, "vanilla": 1, "useful": 2, "plentiful": 3}),
        "boss_key_puzzles": ("boss_key_puzzles", "choice", {"correct_orientation": 0, "vanilla_orientation": 1, "random_orientation": 2}),
        "minigame_difficulty": ("minigame_difficulty", "choice", {"guaranteed_win": 0, "easy": 1, "vanilla": 2, "hard": 3}),
        "trap_mode": ("trap_mode", "choice", {"no_traps": 0, "trapish": 1, "trapsome": 2, "traps_o_plenty": 3, "traptacular": 4}),
        "trappable_items": ("trappable_items", "choice", {"major_items": 0, "non_major_items": 1, "any_items": 2}),
        # Trap Types
        "burn_traps": ("burn_traps", "toggle", None),
        "curse_traps": ("curse_traps", "toggle", None),
        "noise_traps": ("noise_traps", "toggle", None),
        "groose_traps": ("groose_traps", "toggle", None),
        "health_traps": ("health_traps", "toggle", None),
        "teleport_traps": ("teleport_traps", "toggle", None),
        "teleport_trap_duration": ("teleport_trap_duration", "range", None),
        # Advanced Options
        "full_wallet_upgrades": ("full_wallet_upgrades", "toggle", None),
        "chest_type_matches_contents": ("chest_type_matches_contents", "choice", {"off": 0, "only_dungeon_items": 1, "all_contents": 2}),
        "small_keys_in_fancy_chests": ("small_keys_in_fancy_chests", "toggle", None),
        "random_trial_object_positions": ("random_trial_object_positions", "choice", {"none": 0, "simple": 1, "advanced": 2, "full": 3}),
        "upgraded_skyward_strike": ("upgraded_skyward_strike", "toggle", None),
        "faster_air_meter_depletion": ("faster_air_meter_depletion", "toggle", None),
        "unlock_all_groosenator_destinations": ("unlock_all_groosenator_destinations", "toggle", None),
        "allow_flying_at_night": ("allow_flying_at_night", "toggle", None),
        "randomize_loftwing": ("randomize_loftwing", "choice", {"on": 0, "off": 1, "random": 2}),
        "bird_statues_give_items": ("bird_statues_give_items", "toggle", None),
        "bird_statues_need_unlock": ("bird_statues_need_unlock", "toggle", None),
        "start_with_region_bird_statues": ("start_with_region_bird_statues", "toggle", None),
        "natural_night_connections": ("natural_night_connections", "toggle", None),
        "dungeons_include_sky_keep": ("dungeons_include_sky_keep", "toggle", None),
        "require_skyview_temple": ("require_skyview_temple", "toggle", None),
        "require_earth_temple": ("require_earth_temple", "toggle", None),
        "require_lanayru_mining_facility": ("require_lanayru_mining_facility", "toggle", None),
        "require_ancient_cistern": ("require_ancient_cistern", "toggle", None),
        "require_sandship": ("require_sandship", "toggle", None),
        "require_fire_sanctuary": ("require_fire_sanctuary", "toggle", None),
        "require_sky_keep": ("require_sky_keep", "toggle", None),
        "empty_unrequired_dungeons": ("empty_unrequired_dungeons", "toggle", None),
        "lanayru_caves_keys": ("lanayru_caves_keys", "choice", {"vanilla": 0, "overworld": 1, "anywhere": 2, "removed": 3}),
        # QoL - Open Locations (some use "open" instead of "on")
        "open_lake_floria": ("open_lake_floria", "choice", {"vanilla": 0, "yerbal": 1, "open": 2}),
        "open_thunderhead": ("open_thunderhead", "toggle", None),
        "open_earth_temple": ("open_earth_temple", "choice", {"open": 0, "shuffle_eldin": 1, "shuffle_anywhere": 2}),
        "open_lmf": ("open_lmf", "choice", {"nodes": 0, "main_node": 1, "open": 2}),
        "open_batreaux_shed": ("open_batreaux_shed", "toggle", None),
        "skip_skykeep_door_cutscene": ("skip_skykeep_door_cutscene", "toggle", None),
        "skip_harp_playing": ("skip_harp_playing", "toggle", None),
        "skip_misc_cutscenes": ("skip_misc_cutscenes", "toggle", None),
        # Shortcuts
        "shortcut_ios_bridge_complete": ("shortcut_ios_bridge_complete", "toggle", None),
        "shortcut_spiral_log_to_btt": ("shortcut_spiral_log_to_btt", "toggle", None),
        "shortcut_logs_near_machi": ("shortcut_logs_near_machi", "toggle", None),
        "shortcut_faron_log_to_floria": ("shortcut_faron_log_to_floria", "toggle", None),
        "shortcut_deep_woods_log_before_tightrope": ("shortcut_deep_woods_log_before_tightrope", "toggle", None),
        "shortcut_deep_woods_log_before_temple": ("shortcut_deep_woods_log_before_temple", "toggle", None),
        "shortcut_eldin_entrance_boulder": ("shortcut_eldin_entrance_boulder", "toggle", None),
        "shortcut_eldin_ascent_boulder": ("shortcut_eldin_ascent_boulder", "toggle", None),
        "shortcut_vs_flames": ("shortcut_vs_flames", "toggle", None),
        "shortcut_lanayru_bars": ("shortcut_lanayru_bars", "toggle", None),
        "shortcut_west_wall_minecart": ("shortcut_west_wall_minecart", "toggle", None),
        "shortcut_sand_oasis_minecart": ("shortcut_sand_oasis_minecart", "toggle", None),
        "shortcut_minecart_before_caves": ("shortcut_minecart_before_caves", "toggle", None),
        "shortcut_skyview_boards": ("shortcut_skyview_boards", "toggle", None),
        "shortcut_skyview_bars": ("shortcut_skyview_bars", "toggle", None),
        "shortcut_earth_temple_bridge": ("shortcut_earth_temple_bridge", "toggle", None),
        "shortcut_lmf_wind_gates": ("shortcut_lmf_wind_gates", "toggle", None),
        "shortcut_lmf_boxes": ("shortcut_lmf_boxes", "toggle", None),
        "shortcut_lmf_bars_to_west_side": ("shortcut_lmf_bars_to_west_side", "toggle", None),
        "shortcut_ac_bridge": ("shortcut_ac_bridge", "toggle", None),
        "shortcut_ac_water_vents": ("shortcut_ac_water_vents", "toggle", None),
        "shortcut_sandship_windows": ("shortcut_sandship_windows", "toggle", None),
        "shortcut_sandship_brig_bars": ("shortcut_sandship_brig_bars", "toggle", None),
        "shortcut_fs_outside_bars": ("shortcut_fs_outside_bars", "toggle", None),
        "shortcut_fs_lava_flow": ("shortcut_fs_lava_flow", "toggle", None),
        "shortcut_sky_keep_svt_room_bars": ("shortcut_sky_keep_svt_room_bars", "toggle", None),
        "shortcut_sky_keep_fs_room_lower_bars": ("shortcut_sky_keep_fs_room_lower_bars", "toggle", None),
        "shortcut_sky_keep_fs_room_upper_bars": ("shortcut_sky_keep_fs_room_upper_bars", "toggle", None),
        # Logic Tricks
        "logic_early_lake_floria": ("logic_early_lake_floria", "toggle", None),
        "logic_beedles_island_cage_chest_dive": ("logic_beedles_island_cage_chest_dive", "toggle", None),
        "logic_volcanic_island_dive": ("logic_volcanic_island_dive", "toggle", None),
        "logic_east_island_dive": ("logic_east_island_dive", "toggle", None),
        "logic_advanced_lizalfos_combat": ("logic_advanced_lizalfos_combat", "toggle", None),
        "logic_long_ranged_skyward_strikes": ("logic_long_ranged_skyward_strikes", "toggle", None),
        "logic_gravestone_jump": ("logic_gravestone_jump", "toggle", None),
        "logic_waterfall_cave_jump": ("logic_waterfall_cave_jump", "toggle", None),
        "logic_bird_nest_item_from_beedles_shop": ("logic_bird_nest_item_from_beedles_shop", "toggle", None),
        "logic_beedles_shop_with_bombs": ("logic_beedles_shop_with_bombs", "toggle", None),
        "logic_stuttersprint": ("logic_stuttersprint", "toggle", None),
        "logic_precise_beetle": ("logic_precise_beetle", "toggle", None),
        "logic_bomb_throws": ("logic_bomb_throws", "toggle", None),
        "logic_precise_falls": ("logic_precise_falls", "toggle", None),
        "logic_faron_woods_with_groosenator": ("logic_faron_woods_with_groosenator", "toggle", None),
        "logic_itemless_first_timeshift_stone": ("logic_itemless_first_timeshift_stone", "toggle", None),
        "logic_stamina_potion_through_sink_sand": ("logic_stamina_potion_through_sink_sand", "toggle", None),
        "logic_brakeslide": ("logic_brakeslide", "toggle", None),
        "logic_lanayru_mine_quick_bomb": ("logic_lanayru_mine_quick_bomb", "toggle", None),
        "logic_tot_skip_brakeslide": ("logic_tot_skip_brakeslide", "toggle", None),
        "logic_tot_slingshot": ("logic_tot_slingshot", "toggle", None),
        "logic_fire_node_without_hook_beetle": ("logic_fire_node_without_hook_beetle", "toggle", None),
        "logic_cactus_bomb_whip": ("logic_cactus_bomb_whip", "toggle", None),
        "logic_skippers_fast_clawshots": ("logic_skippers_fast_clawshots", "toggle", None),
        "logic_skyview_spider_roll": ("logic_skyview_spider_roll", "toggle", None),
        "logic_skyview_coiled_rupee_jump": ("logic_skyview_coiled_rupee_jump", "toggle", None),
        "logic_skyview_precise_slingshot": ("logic_skyview_precise_slingshot", "toggle", None),
        "logic_et_keese_skyward_strike": ("logic_et_keese_skyward_strike", "toggle", None),
        "logic_et_slope_stuttersprint": ("logic_et_slope_stuttersprint", "toggle", None),
        "logic_et_bombless_scaldera": ("logic_et_bombless_scaldera", "toggle", None),
        "logic_lmf_whip_switch": ("logic_lmf_whip_switch", "toggle", None),
        "logic_lmf_ceiling_precise_slingshot": ("logic_lmf_ceiling_precise_slingshot", "toggle", None),
        "logic_lmf_whip_armos_room_timeshift_stone": ("logic_lmf_whip_armos_room_timeshift_stone", "toggle", None),
        "logic_lmf_minecart_jump": ("logic_lmf_minecart_jump", "toggle", None),
        "logic_lmf_bellowsless_moldarach": ("logic_lmf_bellowsless_moldarach", "toggle", None),
        "logic_ac_lever_jump_trick": ("logic_ac_lever_jump_trick", "toggle", None),
        "logic_ac_chest_after_whip_hooks_jump": ("logic_ac_chest_after_whip_hooks_jump", "toggle", None),
        "logic_sandship_jump_to_stern": ("logic_sandship_jump_to_stern", "toggle", None),
        "logic_sandship_itemless_spume": ("logic_sandship_itemless_spume", "toggle", None),
        "logic_sandship_no_combination_hint": ("logic_sandship_no_combination_hint", "toggle", None),
        "logic_fs_pillar_jump": ("logic_fs_pillar_jump", "toggle", None),
        "logic_fs_practice_sword_ghirahim_2": ("logic_fs_practice_sword_ghirahim_2", "toggle", None),
        "logic_present_bow_switches": ("logic_present_bow_switches", "toggle", None),
        "logic_skykeep_vineclip": ("logic_skykeep_vineclip", "toggle", None),
        # Starting Inventory
        "starting_hearts": ("starting_hearts", "range", None),
        "start_with_all_bugs": ("start_with_all_bugs", "toggle", None),
        "start_with_all_treasures": ("start_with_all_treasures", "toggle", None),
        "random_starting_tablet_count": ("starting_tablets", "range", None),
        "starting_sword": ("starting_sword", "choice", {
            "no_sword": 0, "practice_sword": 1, "goddess_sword": 2, "goddess_longsword": 3,
            "goddess_white_sword": 4, "master_sword": 5, "true_master_sword": 6,
        }),
        "random_starting_statues": ("random_starting_statues", "toggle", None),
        "random_starting_spawn": ("random_starting_spawn", "choice", {"vanilla": 0, "anywhere": 1}),
        "limit_starting_spawn": ("limit_starting_spawn", "toggle", None),
        "random_starting_item_count": ("random_starting_item_count", "range", None),
        "peatrice_conversations": ("peatrice_conversations", "range", None),
        # Cosmetics
        "tunic_swap": ("tunic_swap", "toggle", None),
        "lightning_skyward_strike": ("lightning_skyward_strike", "toggle", None),
        "starry_skies": ("starry_skies", "toggle", None),
        "remove_enemy_music": ("remove_enemy_music", "toggle", None),
        "text_shuffle": ("text_shuffle", "choice", {"off": 0, "baby": 1, "crazy": 2, "extreme": 3, "european_extreme": 4, "psychopath": 5}),
        # Difficulty
        "damage_multiplier": ("damage_multiplier", "choice", {"half": 0, "1": 1, "normal": 1, "2": 2, "double": 2, "4": 3, "quadruple": 3, "ohko": 4}),
        "no_spoiler_log": ("no_spoiler_log", "toggle", None),
        "empty_unreachable_locations": ("empty_unreachable_locations", "toggle", None),
        "add_junk_items": ("add_junk_items", "toggle", None),
        "junk_item_rate": ("junk_item_rate", "range", None),
    }

    def _sync_ap_options_from_resolved(self, resolved_settings: dict,
                                       config_settings: dict = None) -> None:
        """
        Update self.options.* fields so Archipelago subsystems (pre_fill,
        spoiler log, fill_slot_data, etc.) see the correct values.

        When *config_settings* is provided (config.yaml mode) ONLY settings
        the user explicitly put in their config.yaml are synced.  This avoids
        overwriting AP-YAML values with sshd-rando defaults for settings the
        user never configured in config.yaml.

        For sshd-rando settings present in config.yaml, the *resolved* value
        is preferred (so ``random`` resolutions are concrete).  AP-specific
        settings that sshd-rando does not know about (e.g. ``triforce_shuffle``)
        are read directly from config.yaml.

        When *config_settings* is ``None`` (AP-YAML-only mode) every setting
        found in *resolved_settings* is synced (backward-compatible path used
        for ``random`` resolution of AP-YAML options).
        """
        synced = 0
        # Keys the user explicitly provided in their config.yaml.
        # If None we are in AP-YAML-only mode — treat all resolved keys as explicit.
        explicit_keys: set | None = set(config_settings.keys()) if config_settings else None

        for config_key, (ap_field, mapping_type, value_map) in self._CONFIG_TO_AP_OPTION.items():
            # Determine the raw value to sync.
            raw = None
            if config_key in resolved_settings:
                # sshd-rando resolved this setting (handles 'random' → concrete).
                # Only use it if the user asked for it OR we are in AP-YAML mode.
                if explicit_keys is None or config_key in explicit_keys:
                    raw = resolved_settings[config_key]
            # Fallback: AP-specific settings in config.yaml that sshd-rando
            # doesn't know about (e.g. triforce_shuffle, triforce_required).
            if raw is None and config_settings and config_key in config_settings:
                raw = config_settings[config_key]

            if raw is None:
                continue

            option_obj = getattr(self.options, ap_field, None)
            if option_obj is None:
                continue

            try:
                if mapping_type == "toggle":
                    raw_s = str(raw).lower()
                    # Accept "on", "open", "true", "1", "yes" as truthy
                    option_obj.value = 1 if raw_s in ("on", "open", "true", "1", "yes") else 0

                elif mapping_type == "toggle_custom":
                    option_obj.value = value_map.get(str(raw).lower(), 0)

                elif mapping_type == "choice":
                    raw_s = str(raw).lower()
                    if raw_s in value_map:
                        option_obj.value = value_map[raw_s]
                    else:
                        try:
                            int_val = int(raw)
                            if int_val in value_map.values():
                                option_obj.value = int_val
                        except (ValueError, TypeError):
                            continue

                elif mapping_type == "range":
                    option_obj.value = int(raw)

                synced += 1
            except Exception as e:
                print(f"[__init__.py] Warning: Could not sync AP option '{ap_field}' from config '{config_key}={raw}': {e}")

        print(f"[__init__.py] Synced {synced} AP options from resolved sshd-rando settings")

    @staticmethod
    def _normalize_resolved_setting_value(value):
        """Normalize setting values to stable string tokens used by logic checks."""
        if value is None:
            return None
        if isinstance(value, bool):
            return "on" if value else "off"
        if isinstance(value, (int, float)):
            return str(value)
        raw = str(value).strip()
        low = raw.lower()
        if low in ("true", "yes"):
            return "on"
        if low in ("false", "no"):
            return "off"
        return low

    def _extract_resolved_settings_from_world(self, world) -> dict[str, str]:
        """Read resolved sshd-rando settings from the generated world safely."""
        resolved: dict[str, str] = {}
        setting_map = getattr(world, "setting_map", None)
        settings_obj = getattr(setting_map, "settings", None)
        if not settings_obj:
            return resolved

        for setting_name, setting_obj in settings_obj.items():
            raw_value = getattr(setting_obj, "value", setting_obj)
            normalized = self._normalize_resolved_setting_value(raw_value)
            if normalized is not None:
                resolved[setting_name] = normalized
        return resolved

    def _build_resolved_settings_fallback(self, ap_settings: dict) -> dict[str, str]:
        """Build fallback resolved settings from all scalar AP settings."""
        fallback: dict[str, str] = {}
        for key, value in ap_settings.items():
            if isinstance(value, (dict, list, tuple, set)):
                continue
            normalized = self._normalize_resolved_setting_value(value)
            if normalized is not None:
                fallback[key] = normalized
        return fallback

    def _effective_small_key_mode(self) -> str:
        """Resolve small-key behavior from Small Keys + Key Rings + Skeleton Key options."""
        if (
            self.options.key_rings_in_pool.value
            and self.options.skeleton_key_in_pool.value
            and self.options.small_key_shuffle.current_key in ("own_region", "overworld", "anywhere", "removed")
        ):
            return "all_keys"
        if self.options.skeleton_key_in_pool.value:
            return "skeleton_key"
        if self.options.key_rings_in_pool.value:
            return "key_rings"
        return self.options.small_key_shuffle.current_key
    
    def create_regions(self) -> None:
        """
        Create all regions for the world using full sshd-rando logic.
        
        Uses the logic_converter to parse sshd-rando's world YAML files and
        create ~373 regions, ~825 entrances, ~137 events, and per-location rules.
        Falls back to basic Regions.py if the converter fails.
        """
        try:
            from .logic_converter import build_full_logic
            
            # First, create a temporary basic region structure so locations exist
            # The logic converter will move them to fine-grained regions
            self._create_initial_locations()
            
            # Determine the correct backend directory path:
            # When running from .apworld zip, the files are extracted to a temp dir.
            # When running from filesystem (dev), use the local sshd-rando-backend dir.
            from pathlib import Path
            backend_dir = None
            if SSHD_RANDO_TEMP_DIR:
                candidate = Path(SSHD_RANDO_TEMP_DIR) / "sshd-rando-backend"
                if candidate.exists() and (candidate / "data").exists():
                    backend_dir = candidate
            if not backend_dir:
                # Check SSHDRWrapper's resolved path (it scans sys.path + filesystem)
                from .SSHDRWrapper import SSHD_RANDO_PATH as _wrapper_rando_path
                if _wrapper_rando_path and _wrapper_rando_path.exists() and (_wrapper_rando_path / "data").exists():
                    backend_dir = _wrapper_rando_path
            if not backend_dir and SSHD_RANDO_PATH and SSHD_RANDO_PATH.exists():
                backend_dir = SSHD_RANDO_PATH
            
            # Build full logic from sshd-rando YAMLs
            print(f"[__init__.py] Building full logic from sshd-rando world data...")
            if backend_dir:
                print(f"[__init__.py] Using backend data from: {backend_dir}")
            self._logic_converter = build_full_logic(self, backend_dir=backend_dir)
            print(f"[__init__.py] Full logic built successfully")
            self._using_full_logic = True
            
            # Apply entrance randomization from the sshd-rando world object.
            # The logic converter built vanilla topology from YAML files;
            # now we remap shuffled entrances to match the actual randomized
            # connections determined by sshd-rando's entrance shuffle.
            self._apply_entrance_randomization()
            
        except Exception as e:
            print(f"[__init__.py] WARNING: Full logic conversion failed: {e}")
            import traceback
            traceback.print_exc()
            print(f"[__init__.py] Falling back to basic region structure...")
            self._using_full_logic = False
            self._create_basic_regions()
            # Still apply entrance randomization even with fallback regions
            self._apply_entrance_randomization()
    
    def _create_initial_locations(self) -> None:
        """
        Create initial location objects without regions.
        The logic_converter will create proper regions and place locations into them.
        Locations not covered by sshd-rando YAMLs get a fallback region.
        """
        # We don't create regions here — the logic_converter creates them.
        # But we DO need to pre-create all Location objects so the converter
        # can find them and move them to the right region.
        
        # The logic converter creates regions first, then places locations.
        # It needs locations to already exist in the multiworld.
        # So we'll create them in a temporary "Unassigned" region,
        # then the converter will move them.
        
        # Actually, the converter handles everything: it creates regions,
        # then creates locations within those regions based on the YAML data.
        # But we need all LOCATION_TABLE locations to exist. The converter's
        # _build_location_rules will handle locations defined in YAMLs.
        # For locations NOT in any YAML (shouldn't happen, but safety), we need
        # a fallback.
        
        # Let the converter create regions first (in build_full_logic -> convert -> _build_regions).
        # Then the converter adds locations to the correct fine-grained regions.
        # We just need to ensure all locations from LOCATION_TABLE are created.
        pass
    
    def _apply_entrance_randomization(self) -> None:
        """
        Remap AP entrances to match sshd-rando's shuffled entrance connections.
        
        The logic converter builds the vanilla region graph from static YAML files.
        If entrance randomization is enabled, sshd-rando has already shuffled
        entrances in the World object (cached in _sshd_world_cache). This method
        reads those shuffled connections and updates the AP entrance graph so that
        Archipelago's logic matches the actual in-game entrance layout.
        """
        sshd_world = getattr(self, '_sshd_world_cache', None)
        if not sshd_world:
            print("[__init__.py] No sshd-rando world cache available — skipping entrance rando overlay")
            return
        
        if not hasattr(sshd_world, 'areas'):
            print("[__init__.py] sshd-rando world has no areas — skipping entrance rando overlay")
            return

        # Collect all shuffled entrances from the sshd-rando world
        shuffled_entrances = []
        for area in sshd_world.areas.values():
            for entrance in area.exits:
                if entrance.shuffled:
                    shuffled_entrances.append(entrance)
        
        if not shuffled_entrances:
            return
        
        print(f"[__init__.py] Applying {len(shuffled_entrances)} shuffled entrance(s) to AP logic")
        
        # Build a lookup of AP entrances by name for efficient matching.
        # AP entrance names follow the pattern "SourceArea -> DestArea" using
        # the *original* (pre-shuffle) area names, matching sshd-rando's
        # entrance.original_name format.
        ap_entrances_by_name: dict = {}
        for region in self.multiworld.regions:
            if region.player != self.player:
                continue
            for exit_ in region.exits:
                ap_entrances_by_name[exit_.name] = exit_
        
        # Build a lookup of AP regions by name
        ap_regions: dict = {}
        for region in self.multiworld.regions:
            if region.player != self.player:
                continue
            ap_regions[region.name] = region
        
        remapped = 0
        unmatched_entrances = []
        for sshd_entrance in shuffled_entrances:
            original_name = sshd_entrance.original_name  # "ParentArea -> OriginalDest"
            new_dest_name = sshd_entrance.connected_area.name  # New shuffled destination
            
            ap_entrance = ap_entrances_by_name.get(original_name)
            if not ap_entrance:
                # Previously skipped silently. A shuffled entrance we cannot find in
                # the AP graph means AP's logic and the in-game layout disagree.
                unmatched_entrances.append(sshd_entrance)
                continue
            
            new_dest_region = ap_regions.get(new_dest_name)
            if not new_dest_region:
                # Destination region might not exist yet — create it
                from BaseClasses import Region
                new_dest_region = Region(new_dest_name, self.player, self.multiworld)
                self.multiworld.regions.append(new_dest_region)
                ap_regions[new_dest_name] = new_dest_region
                print(f"[__init__.py]   Created new region for shuffled dest: {new_dest_name}")
            
            old_dest = ap_entrance.connected_region
            if old_dest and old_dest.name == new_dest_name:
                continue  # Already pointing to the right place
            
            # Disconnect from old destination
            if old_dest and ap_entrance in old_dest.entrances:
                old_dest.entrances.remove(ap_entrance)
            
            # Connect to new destination
            ap_entrance.connected_region = new_dest_region
            new_dest_region.entrances.append(ap_entrance)
            
            old_name = old_dest.name if old_dest else "None"
            print(f"[__init__.py]   Remapped: {original_name} => {new_dest_name} (was {old_name})")
            remapped += 1
        
        print(f"[__init__.py] Entrance rando: remapped {remapped}/{len(shuffled_entrances)} entrances")

        if unmatched_entrances:
            names = ", ".join(e.original_name for e in unmatched_entrances)
            msg = (f"[__init__.py] ERROR: {len(unmatched_entrances)} shuffled entrance(s) not found in "
                   f"AP logic, so AP and the in-game layout disagree: {names}")
            logging.error(msg)
            print(msg)
            self._unmatched_shuffled_entrances = [e.original_name for e in unmatched_entrances]

        # Log the starting statue/spawn so a bad start can be traced from the log alone.
        start_entrances = [
            e for e in shuffled_entrances
            if (e.type or "").endswith(" Region Entrance") or e.type == "Spawn"
        ]
        for e in start_entrances:
            dest = e.connected_area.name if e.connected_area else "None"
            print(f"[__init__.py] Start point: {e.original_name} -> {dest}")
    
    def _get_excluded_item_types(self) -> set:
        """
        Determine which location types should be excluded based on shuffle
        settings. When a shuffle is off, both the items from those locations
        AND the locations themselves are excluded from the AP world. This
        prevents Archipelago's fill algorithm from placing random items at
        locations that should remain vanilla in-game.
        """
        # Use resolved sshd-rando settings if available, else fall back to AP options
        s = getattr(self, '_sshd_resolved_settings', {})
        excluded: set = set()

        # Simple on/off toggles
        _TOGGLE_MAP = {
            "Tadtones":              "tadtone_shuffle",
            "Gratitude Crystals":    "gratitude_crystal_shuffle",
            "Stamina Fruits":        "stamina_fruit_shuffle",
            "Hidden Items":          "hidden_item_shuffle",
            "Pots":                  "pot_shuffle",
            "Pumpkins":              "pumpkin_shuffle",
            "Barrels":               "barrel_shuffle",
            "Trees":                 "tree_shuffle",
            "Signs":                 "sign_shuffle",
            "Bird Statues":          "bird_statues_give_items",
            "Goddess Chests":        "goddess_chest_shuffle",
            "Gossip Stone Treasures": "gossip_stone_treasure_shuffle",
            "Underground Rupees":    "underground_rupee_shuffle",
        }
        for loc_type, setting_key in _TOGGLE_MAP.items():
            if s:
                val = s.get(setting_key, "off")
                if val not in ("on", "randomized"):
                    excluded.add(loc_type)
            else:
                opt = getattr(self.options, setting_key, None)
                if opt is not None and not opt.value:
                    excluded.add(loc_type)

        # Grass shuffle is a 3-way setting: off / bundles (one location per patch,
        # type "Grass") / blades (one location per blade, type "Grass Blade").
        if s:
            grass_mode = s.get("grass_shuffle", "off")
        else:
            grass_mode = {0: "off", 1: "bundles", 2: "blades"}.get(self.options.grass_shuffle.value, "off")
        if grass_mode != "bundles":
            excluded.add("Grass")
        if grass_mode != "blades":
            excluded.add("Grass Blade")

        # NPC Closet shuffle
        if s:
            if s.get("npc_closet_shuffle", "vanilla") == "vanilla":
                excluded.add("Closets")
        else:
            if not self.options.npc_closet_shuffle.value:
                excluded.add("Closets")

        # Rupee shuffle (tiered)
        if s:
            rupee_val = s.get("rupee_shuffle", "vanilla")
        else:
            rupee_map = {0: "vanilla", 1: "beginner", 2: "intermediate", 3: "advanced"}
            rupee_val = rupee_map.get(self.options.rupee_shuffle.value, "vanilla")

        if rupee_val == "vanilla":
            excluded.update(["Beginner Rupees", "Intermediate Rupees", "Advanced Rupees"])
        elif rupee_val == "beginner":
            excluded.update(["Intermediate Rupees", "Advanced Rupees"])
        elif rupee_val == "intermediate":
            excluded.add("Advanced Rupees")

        # Beedle's Airshop: "vanilla" means exclude entirely
        if s:
            if s.get("beedle_shop_shuffle", "vanilla") == "vanilla":
                excluded.add("Beedle's Airshop")
        else:
            if not self.options.beedle_shop_shuffle.value:  # 0 = vanilla
                excluded.add("Beedle's Airshop")

        # Goddess Cubes are dummy logic items (oarc: null) used internally by
        # sshd-rando to link cube-strike locations to sky Goddess Chests.
        # They have no in-game model and are only real AP locations when goddess
        # cubes are decoupled from goddess chests.
        if not self._goddess_cubes_decoupled():
            excluded.add("Goddess Cube")

        # "Game Beatable" is the victory pseudo-location.  It must NOT
        # exist as a real AP location (with an int address) because:
        #   1. The sshd-rando patcher has no actor to patch for this event.
        #   2. Placing a fill item there crashes the game during the
        #      end-game cutscene.
        # Victory is handled via the "Victory - Game Beatable" event (address=None)
        # and the client detects the goal via stage transitions / story flags.
        excluded.add("Game Beatable")

        return excluded

    def _goddess_cubes_decoupled(self) -> bool:
        """Whether goddess cubes are decoupled from goddess chests (cubes are item locations)."""
        s = getattr(self, '_sshd_resolved_settings', {})
        if s:
            return s.get("decouple_goddess_cubes_and_chests", "off") == "on"
        return bool(self.options.decouple_goddess_cubes_and_chests.value)

    def _create_basic_regions(self) -> None:
        """Fallback: create basic regions from Regions.py (old behavior)."""
        from .Regions import REGION_CONNECTIONS
        
        # Create all unique regions from location table
        unique_regions = set(["Menu"])  # Always need menu
        for loc in LOCATION_TABLE.values():
            unique_regions.add(loc.region)
        
        # Create region objects
        regions_dict = {}
        for region_name in unique_regions:
            region = Region(region_name, self.player, self.multiworld)
            self.multiworld.regions.append(region)
            regions_dict[region_name] = region
        
        # Add locations to their respective regions
        # When a shuffle setting is off, the corresponding locations stay
        # vanilla in-game and must not be AP locations. If they existed as
        # AP locations without their vanilla items in the pool, Archipelago's
        # fill algorithm would place random items there.
        # This mirrors sshd-rando-backend's get_disabled_shuffle_locations().
        excluded_types = self._get_excluded_item_types()
        
        # Dusk Relic per-location exclusion based on trial_treasure_shuffle
        s = getattr(self, '_sshd_resolved_settings', {})
        if s:
            trial_treasure_val = s.get("trial_treasure_shuffle", "0")
        else:
            trial_treasure_val = str(self.options.trial_treasure_shuffle.value)
        trial_treasure_is_random = trial_treasure_val == "random"
        try:
            trial_treasure_num = int(trial_treasure_val) if not trial_treasure_is_random else 999
        except (ValueError, TypeError):
            trial_treasure_num = 0
        
        # Individually excluded locations from config.yaml remain AP locations,
        # but they are later marked EXCLUDED so only filler/trap items can land there.
        manually_excluded = getattr(self, '_sshd_excluded_locations', set())
        
        for name, data in LOCATION_TABLE.items():
            if data.code is not None:
                # Skip locations whose types are in the excluded set
                if any(t in excluded_types for t in data.types):
                    continue

                # Dusk Relic per-location check: exclude relics above the setting number
                if "Dusk Relic" in data.types and not trial_treasure_is_random:
                    try:
                        relic_num = int(name.split(" ")[-1])
                    except (ValueError, IndexError):
                        relic_num = 0
                    if relic_num > trial_treasure_num:
                        continue
                region = regions_dict.get(data.region)
                if region:
                    location = Location(
                        self.player,
                        name,
                        data.code,
                        region
                    )
                    if name in EXTENDED_ITEM_ID_UNSUPPORTED_LOCATIONS:
                        # This location's item carrier can't hold item ids >= 256
                        # (the Bird Statue unlock items), so never put one here.
                        location.item_rule = lambda item, player=self.player: not (
                            item.player == player and item.name.endswith(" Statue Unlock")
                        )
                    region.locations.append(location)

        # Create a proper event-only location for Game Beatable
        # IMPORTANT: Don't place event at the real Defeat Demise location (address=2773238)
        # because AP requires locations with int addresses to have items with int codes.
        try:
            from BaseClasses import Item as APItem, ItemClassification
            
            # Place the victory event in the region that matches the goal.
            goal_value = self.options.goal.value
            if goal_value == 0:  # defeat_demise
                target_region = regions_dict.get("Temple of Hylia") or regions_dict.get("Hylia's Realm")
            elif goal_value == 1:  # defeat_ghirahim3
                target_region = regions_dict.get("Hylia's Realm") or regions_dict.get("Temple of Hylia")
            else:  # defeat_horde (2)
                target_region = regions_dict.get("Hylia's Realm") or regions_dict.get("Temple of Hylia")
            
            if target_region:
                event_location = Location(
                    self.player,
                    "Victory - Game Beatable",
                    None,  # Event: no address
                    target_region
                )
                event_location.locked = True
                event_location.progress_type = LocationProgressType.DEFAULT
                
                event_item = APItem("Game Beatable", ItemClassification.progression, None, self.player)
                event_location.place_locked_item(event_item)
                target_region.locations.append(event_location)
            else:
                print("[__init__.py] Warning: Could not find victory region for Game Beatable event")
        except Exception as e:
            print(f"[__init__.py] Warning: Could not create victory event: {e}")
        
        # Connect regions based on REGION_CONNECTIONS
        for source_name, connections in REGION_CONNECTIONS.items():
            if source_name in regions_dict:
                source_region = regions_dict[source_name]
                for dest_name, rule_name in connections:
                    if dest_name in regions_dict:
                        source_region.connect(regions_dict[dest_name], f"{source_name} -> {dest_name}")
    
    def generate_early(self) -> None:
        """
        Called before create_items to set up world-specific data.
        We generate the sshd-rando world here to determine starting items.
        """
        try:
            # Collect Archipelago settings
            from .SSHDRWrapper import generate_sshd_rando_mod
            import tempfile
            from pathlib import Path
            
            # Generate sshd-rando world to determine starting items
            # Use a temp directory since this is just for analysis
            temp_dir = Path(tempfile.mkdtemp(prefix="sshd_early_"))
            ap_settings = self._collect_archipelago_settings()
            # Cache immediately so both except paths (outer and inner) can use
            # it to populate resolved settings even when generation fails.
            self._ap_settings_cache = ap_settings
            # Seed is driven by the Archipelago generation seed, not YAML.
            # Include player id so multiple SSHD players in one multiworld
            # get stable but distinct sshd-rando seeds.
            seed = f"AP{self.multiworld.seed}P{self.player}"
            
            print("[__init__.py] Generating sshd-rando world to determine starting items...")
            world, _ = generate_sshd_rando_mod(
                ap_settings, temp_dir, seed=seed, apply_patches=False
            )
            
            # Store the ACTUAL seed that sshd-rando used.
            # generate_output() must use the same seed so that any
            # randomly-chosen starting items (e.g. random_starting_tablet_count) are
            # identical between the two generate_sshd_rando_mod calls — otherwise the
            # ROM gets one tablet baked in while AP precollects a different one.
            self._sshdr_resolved_seed = world.config.seed
            
            # Extract the starting items from the generated world.
            starting_item_dict = {
                item.name: count for item, count in world.starting_item_pool.items()
            }
            
            self._sshd_starting_items = starting_item_dict
            self._sshd_world_cache = world  # Cache for later use in generate_output
            
            # Store individually excluded locations from config.yaml so the AP
            # world can later mark them EXCLUDED. These remain AP locations,
            # but only filler/trap items can be placed there.
            excluded_locs = ap_settings.get('excluded_locations', [])
            if isinstance(excluded_locs, list):
                self._sshd_excluded_locations = set(excluded_locs)
            else:
                self._sshd_excluded_locations = set()
            if self._sshd_excluded_locations:
                print(f"[__init__.py] Individually excluded locations ({len(self._sshd_excluded_locations)}): filler/trap only")
            
            if starting_item_dict:
                print(f"[__init__.py] Starting items from sshd-rando:")
                for item_name, count in starting_item_dict.items():
                    print(f"  {item_name} x{count}")
            
            # Extract the COMPLETE item pool from the sshd-rando world.
            # After generate(), all items have been placed into locations.
            # By scanning locations + starting_item_pool, we get the exact pool that
            # sshd-rando built — respecting ALL config.yaml settings: item_pool size,
            # trap_mode, key removal, shuffle-dependent items, etc.
            try:
                from collections import Counter
                sshd_item_pool = Counter()  # item_name -> count
                
                # ── Compute excluded location types from sshd-rando settings ──
                # When a shuffle is off, those locations stay vanilla in-game
                # and must not contribute items to Archipelago's randomized pool.
                excluded_loc_types: set[str] = set()
                trial_treasure_num_early = 0
                trial_treasure_is_random_early = False
                if hasattr(world, 'setting_map') and world.setting_map:
                    sm = world.setting_map.settings
                    _toggle_map = {
                        "Tadtones":              "tadtone_shuffle",
                        "Gratitude Crystals":    "gratitude_crystal_shuffle",
                        "Stamina Fruits":        "stamina_fruit_shuffle",
                        "Hidden Items":          "hidden_item_shuffle",
                        "Pots":                  "pot_shuffle",
                        "Pumpkins":              "pumpkin_shuffle",
                        "Barrels":               "barrel_shuffle",
                        "Trees":                 "tree_shuffle",
                        "Signs":                 "sign_shuffle",
                        "Bird Statues":          "bird_statues_give_items",
                        "Goddess Chests":        "goddess_chest_shuffle",
                        "Gossip Stone Treasures": "gossip_stone_treasure_shuffle",
                        "Underground Rupees":    "underground_rupee_shuffle",
                    }
                    for loc_type, skey in _toggle_map.items():
                        if skey in sm and sm[skey].value not in ("on", "randomized"):
                            excluded_loc_types.add(loc_type)
                    # Grass: off / bundles ("Grass" type) / blades ("Grass Blade" type)
                    _grass_mode = sm["grass_shuffle"].value if "grass_shuffle" in sm else "off"
                    if _grass_mode != "bundles":
                        excluded_loc_types.add("Grass")
                    if _grass_mode != "blades":
                        excluded_loc_types.add("Grass Blade")
                    if "npc_closet_shuffle" in sm and sm["npc_closet_shuffle"].value == "vanilla":
                        excluded_loc_types.add("Closets")
                    if "beedle_shop_shuffle" in sm and sm["beedle_shop_shuffle"].value == "vanilla":
                        excluded_loc_types.add("Beedle's Airshop")
                    rupee_setting = sm.get("rupee_shuffle", None)
                    rupee_str = rupee_setting.value if rupee_setting else "vanilla"
                    if rupee_str == "vanilla":
                        excluded_loc_types.update(["Beginner Rupees", "Intermediate Rupees", "Advanced Rupees"])
                    elif rupee_str == "beginner":
                        excluded_loc_types.update(["Intermediate Rupees", "Advanced Rupees"])
                    elif rupee_str == "intermediate":
                        excluded_loc_types.add("Advanced Rupees")
                    # Dusk Relic: trial_treasure_shuffle
                    tt_setting = sm.get("trial_treasure_shuffle", None)
                    tt_str = tt_setting.value if tt_setting else "0"
                    trial_treasure_is_random_early = tt_str == "random"
                    try:
                        trial_treasure_num_early = int(tt_str) if not trial_treasure_is_random_early else 999
                    except (ValueError, TypeError):
                        trial_treasure_num_early = 0

                # Goddess Cubes are dummy logic items (oarc: null) unless decoupled,
                # in which case they are real locations holding randomized items
                _cube_setting = (
                    world.setting_map.settings.get("decouple_goddess_cubes_and_chests")
                    if hasattr(world, 'setting_map') and world.setting_map
                    else None
                )
                if _cube_setting is None or _cube_setting.value != "on":
                    excluded_loc_types.add("Goddess Cube")
                
                if excluded_loc_types:
                    print(f"[__init__.py] Excluding location types from item pool: {sorted(excluded_loc_types)}")
                
                # Build the set of items to skip at type-excluded locations.
                # Only shuffle-specific items are skipped (tadtones, gratitude
                # crystals, stamina fruits).  Standard-pool items like Heart
                # Piece/Container, keys, and progressive items are kept so the
                # AP pool reflects the full counts.
                _type_specific_skip_items: set[str] = set()
                if "Tadtones" in excluded_loc_types:
                    _type_specific_skip_items.add("Group of Tadtones")
                if "Gratitude Crystals" in excluded_loc_types:
                    _type_specific_skip_items.update(["Gratitude Crystal", "Gratitude Crystal Pack"])
                if "Stamina Fruits" in excluded_loc_types:
                    _type_specific_skip_items.add("Stamina Fruit")
                # Goddess Cube items are always dummy logic items — skip them
                # to avoid pool bloat (they're also filtered by SKIP_GODDESS_CUBES
                # in create_items, but skipping here prevents excess trimming).
                _type_specific_skip_items.update(
                    name for name in ITEM_TABLE if "Goddess Cube" in name
                )
                if _type_specific_skip_items:
                    print(f"[__init__.py] Skipping items when rebuilding the pool (shuffle-specific items for excluded location types, plus dummy Goddess Cube logic items; cube locations are NOT excluded by this): {sorted(_type_specific_skip_items)}")
                
                # Individually excluded locations from config.yaml remain in the
                # AP world as EXCLUDED locations, so their items still belong in
                # the reconstructed pool.
                individually_excluded = getattr(self, '_sshd_excluded_locations', set())
                
                # Scan all filled locations to reconstruct the placed item pool
                locations_excluded = 0
                
                # sshd-rando uses generic "Small Key" and "Map" names for all
                # dungeon keys/maps, but Archipelago requires dungeon-specific
                # names (e.g. "Skyview Temple Small Key", "Skyview Temple Map").
                # Build a mapping from location region → dungeon prefix.
                from .Locations import LOCATION_TABLE as _LOC_TABLE
                _REGION_TO_DUNGEON = {
                    "Skyview Temple": "Skyview Temple",
                    "Skyview Spring": "Skyview Temple",
                    "Earth Temple": "Earth Temple",
                    "Earth Spring": "Earth Temple",
                    "Lanayru Mining Facility": "Lanayru Mining Facility",
                    "Ancient Cistern": "Ancient Cistern",
                    "Sandship": "Sandship",
                    "Fire Sanctuary": "Fire Sanctuary",
                    "Sky Keep": "Sky Keep",
                    "Lanayru Caves": "Lanayru Caves",
                }
                _generic_key_converted = 0
                _generic_map_converted = 0
                
                if hasattr(world, 'location_table'):
                    _items_from_excluded = []
                    
                    for loc_name, location in world.location_table.items():
                        if hasattr(location, 'types') and "Hint Location" in location.types:
                            continue  # Skip gossip stones — no meaningful items
                        
                        # Determine if this location is excluded from AP
                        is_excluded = False
                        if loc_name in individually_excluded:
                            is_excluded = True
                            locations_excluded += 1
                        elif excluded_loc_types and hasattr(location, 'types'):
                            if any(t in excluded_loc_types for t in location.types):
                                is_excluded = True
                                locations_excluded += 1
                        elif hasattr(location, 'types') and "Dusk Relic" in location.types and not trial_treasure_is_random_early:
                            try:
                                relic_num = int(loc_name.split(" ")[-1])
                            except (ValueError, IndexError):
                                relic_num = 0
                            if relic_num > trial_treasure_num_early:
                                is_excluded = True
                                locations_excluded += 1
                        
                        # Determine extraction strategy based on exclusion reason:
                        # - Type-excluded locations (shuffle off) → vanilla items stay
                        #   in-game; skip ONLY the shuffle-specific items (tadtones,
                        #   gratitude crystals, stamina fruits) to avoid bloat.  Keep
                        #   standard-pool items (Heart Piece, Heart Container, keys, etc.)
                        #   so the AP pool has the correct counts for those items.
                        # - Individually excluded locations → backend generation
                        #   already treats these as non-progress, so keep their
                        #   filler/trap items in the pool.
                        # - Non-excluded locations → always extract.
                        is_type_excluded = False
                        if not is_excluded:
                            pass  # Normal location — always extract
                        elif loc_name in individually_excluded:
                            pass  # Individually excluded — extract their non-progress items
                        else:
                            is_type_excluded = True  # Type-excluded — selective skip
                        
                        if hasattr(location, 'current_item') and location.current_item:
                            item_name = location.current_item.name
                            
                            # For type-excluded locations, only skip items that are the
                            # "shuffle-specific" vanilla items for that location type.
                            # Standard-pool items (HPs, HCs, progressive items, etc.)
                            # must stay in the AP pool so the player can obtain them all
                            # through Archipelago.  Any resulting excess is handled by
                            # the trimming logic in create_items() which drops filler
                            # items first.
                            if is_type_excluded and item_name in _type_specific_skip_items:
                                continue
                            
                            # Convert generic "Small Key" / "Map" to dungeon-specific AP names
                            if item_name in ("Small Key", "Map"):
                                ap_loc = _LOC_TABLE.get(loc_name)
                                dungeon = _REGION_TO_DUNGEON.get(ap_loc.region) if ap_loc else None
                                if dungeon:
                                    if item_name == "Small Key":
                                        item_name = f"{dungeon} Small Key"
                                        _generic_key_converted += 1
                                    else:
                                        item_name = f"{dungeon} Map"
                                        _generic_map_converted += 1
                                else:
                                    # Fallback: parse area from location name prefix
                                    area_prefix = loc_name.split(" - ")[0] if " - " in loc_name else ""
                                    fallback_dungeon = _REGION_TO_DUNGEON.get(area_prefix)
                                    if fallback_dungeon:
                                        if item_name == "Small Key":
                                            item_name = f"{fallback_dungeon} Small Key"
                                            _generic_key_converted += 1
                                        else:
                                            item_name = f"{fallback_dungeon} Map"
                                            _generic_map_converted += 1
                            
                            sshd_item_pool[item_name] += 1
                            if is_excluded:
                                _items_from_excluded.append((loc_name, item_name))
                
                if _generic_key_converted > 0 or _generic_map_converted > 0:
                    print(f"[__init__.py] Converted generic items: {_generic_key_converted} Small Keys, {_generic_map_converted} Maps -> dungeon-specific names")
                
                if locations_excluded > 0:
                    print(f"[__init__.py] Excluded {locations_excluded} locations (type-excluded items skipped, individually-excluded items kept)")
                
                if _items_from_excluded:
                    print(f"[__init__.py] Recovered {len(_items_from_excluded)} items from excluded locations into pool")
                
                # Also count starting items (they were removed from pool during generation)
                sshd_starting_pool = Counter()
                if hasattr(world, 'starting_item_pool'):
                    for item, count in world.starting_item_pool.items():
                        sshd_starting_pool[item.name] += count
                
                # Debug: log the tablet-related setting value from the generated world
                if hasattr(world, 'setting_map') and world.setting_map:
                    _sm = world.setting_map.settings
                    _tc = _sm.get('random_starting_tablet_count')
                    if _tc:
                        print(f"[__init__.py] DEBUG: world random_starting_tablet_count = {_tc.value!r}")
                
                # Debug: log each starting item
                if sshd_starting_pool:
                    print(f"[__init__.py] Starting pool breakdown:")
                    for item_name, count in sorted(sshd_starting_pool.items()):
                        print(f"  {item_name} x{count}")
                
                # The Archipelago item pool = location items - starting items
                # (starting items are precollected, not in the randomized pool)
                self._sshd_full_item_pool = dict(sshd_item_pool)
                self._sshd_starting_pool = dict(sshd_starting_pool)
                
                print(f"[__init__.py] Extracted sshd-rando item pool: {sum(sshd_item_pool.values())} items across locations")
                print(f"[__init__.py] Starting pool: {sum(sshd_starting_pool.values())} items")
                
                # Log trap counts
                trap_names = {"Health Trap", "Groose Trap", "Noise Trap", "Curse Trap", "Burn Trap", "Teleport Trap"}
                trap_count = sum(count for name, count in sshd_item_pool.items() if name in trap_names)
                if trap_count > 0:
                    print(f"[__init__.py] Traps in pool: {trap_count}")
                    for name in trap_names:
                        if sshd_item_pool[name] > 0:
                            print(f"  {name} x{sshd_item_pool[name]}")
                else:
                    print(f"[__init__.py] No traps in pool (trap_mode may be no_traps)")
                    
            except Exception as e:
                print(f"[__init__.py] Warning: Could not extract sshd-rando item pool: {e}")
                import traceback
                traceback.print_exc()
                self._sshd_full_item_pool = {}
                self._sshd_starting_pool = {}
            
            # Extract hash from ap_settings and store in multiworld
            sshd_hash = ap_settings.get('_sshd_hash', None)
            if sshd_hash:
                self.multiworld.spoiler.hashes[self.player] = sshd_hash
                print(f"[__init__.py] Set multiworld hash: {sshd_hash}")
            
            # IMPORTANT: Extract resolved settings from sshd-rando
            # If any settings were "random", sshd-rando has now resolved them to concrete values
            # We need to update our Archipelago options so the Rules know the actual values
            try:
                resolved_settings = self._extract_resolved_settings_from_world(world)

                # Fallback: if backend setting-map extraction fails or is partial,
                # merge known setting keys from the exact settings payload we sent.
                # This preserves AP-YAML behavior (especially shuffle toggles).
                fallback_settings = self._build_resolved_settings_fallback(ap_settings)
                if fallback_settings:
                    missing_before = len([k for k in fallback_settings if k not in resolved_settings])
                    resolved_settings.update({k: v for k, v in fallback_settings.items() if k not in resolved_settings})
                    if missing_before:
                        print(f"[__init__.py] Filled {missing_before} missing resolved settings from AP settings fallback")
                
                if resolved_settings:
                    print(f"[__init__.py] Resolved settings from sshd-rando (random values expanded):")
                    # Show only the settings that might have been random
                    potentially_random = ['small_keys_in_fancy_chests', 'item_hints_on_gossip_stones', 
                                        'health_traps']
                    for name in potentially_random:
                        if name in resolved_settings:
                            print(f"  {name} = {resolved_settings[name]}")
                
                # Store resolved settings for use in Rules (if needed in future)
                self._sshd_resolved_settings = resolved_settings
                
                # Sync AP options to match resolved settings so the spoiler log
                # and fill_slot_data display the real config.yaml values.
                # Pass the original ap_settings (config.yaml input) so that only
                # settings the user explicitly set are synced — avoids overwriting
                # AP-YAML values with sshd-rando defaults.
                self._sync_ap_options_from_resolved(resolved_settings,
                                                    config_settings=ap_settings)
                
            except Exception as e:
                print(f"[__init__.py] Warning: Could not extract resolved settings: {e}")
                import traceback
                traceback.print_exc()
                self._sshd_resolved_settings = {}
            
            # Clean up temp directory
            from shutil import rmtree
            if temp_dir.exists():
                rmtree(temp_dir, ignore_errors=True)
                
        except Exception as e:
            print(f"[__init__.py] Warning: Could not determine starting items: {e}")
            import traceback
            traceback.print_exc()
            self._sshd_starting_items = {}
            self._sshd_resolved_settings = {}
            self._sshd_full_item_pool = {}
            self._sshd_starting_pool = {}
            self._sshd_excluded_locations = set()

        # Always ensure critical settings are populated from AP options as fallback.
        # If sshd-rando extraction succeeded, these are already set and won't be overwritten.
        # If it failed, this prevents the logic converter from treating all
        # setting comparisons as False (which makes regions like Temple of Hylia unreachable).
        self._ensure_critical_resolved_settings()
        self._apply_key_lock_overrides()
    
    def _apply_key_lock_overrides(self):
        """
        Keep key-lock logic in sync with what the patcher does in game.

        "Removed" normally means the small key locks start opened. With Key Rings
        and/or the Skeleton Key in the pool, those items are what open the doors,
        so the doors stay locked. The sshd-rando backend applies this when it sets
        the starting door flags; this mirrors it for the Archipelago logic, which
        otherwise treats `small_keys == removed` as "no key needed" and could place
        a Key Ring or the Skeleton Key behind a door it thinks is already open.
        """
        s = getattr(self, '_sshd_resolved_settings', None)
        if s is None:
            return
        if not (self.options.key_rings_in_pool.value or self.options.skeleton_key_in_pool.value):
            return
        for setting_name in ("small_keys", "lanayru_caves_keys"):
            if s.get(setting_name) == "removed":
                # Not "removed" and not "vanilla": doors stay locked, but keys are
                # still not pinned to their vanilla locations.
                s[setting_name] = "removed_locked"
                print(f"[__init__.py] {setting_name}: 'removed' with Key Rings/Skeleton Key "
                      f"enabled -> doors stay locked")

    def _ensure_critical_resolved_settings(self):
        """
        Populate _sshd_resolved_settings with fallback values derived from
        Archipelago options for any critical settings that are missing.

        The logic converter's _resolve_setting_comparison returns ALWAYS_FALSE
        for unknown settings, which can make the Gate of Time Sword Requirement
        macro (and similar) evaluate to False on every branch, blocking access
        to Temple of Hylia and making the game unbeatable.
        """
        if not hasattr(self, '_sshd_resolved_settings'):
            self._sshd_resolved_settings = {}

        s = self._sshd_resolved_settings

        # got_sword_requirement — used by Gate of Time Sword Requirement macro
        if 'got_sword_requirement' not in s:
            got_sword_map = {
                0: "goddess_sword", 1: "goddess_longsword",
                2: "goddess_white_sword", 3: "master_sword",
                4: "true_master_sword",
            }
            s['got_sword_requirement'] = got_sword_map.get(
                self.options.gate_of_time_sword_requirement.value, 'true_master_sword')
            print(f"[__init__.py] Fallback: got_sword_requirement = {s['got_sword_requirement']}")

        # required_dungeons — the real required-dungeon count, independent of the
        # dungeon goal requirement (which has its own dungeon_goal_count).
        if 'required_dungeons' not in s:
            s['required_dungeons'] = str(self._effective_required_dungeon_count())
            print(f"[__init__.py] Fallback: required_dungeons = {s['required_dungeons']}")

        # dungeon_goal_count — used by the victory access rule for boss key count
        if 'dungeon_goal_count' not in s:
            s['dungeon_goal_count'] = str(self.options.dungeon_goal_count.value)

        # boss_keys — used by victory access rule to decide if boss keys are needed
        if 'boss_keys' not in s:
            key_mode_map = {
                0: "vanilla", 1: "own_dungeon", 2: "any_dungeon",
                3: "own_region", 4: "overworld", 5: "anywhere", 6: "removed",
                # 7 (key_rings) and 8 (skeleton_key) keep doors locked → own_dungeon for sshd-rando
            }
            s['boss_keys'] = key_mode_map.get(
                self.options.boss_key_shuffle.value, 'own_dungeon')
            print(f"[__init__.py] Fallback: boss_keys = {s['boss_keys']}")

        # Open world settings used by logic macros
        if 'open_thunderhead' not in s:
            s['open_thunderhead'] = "on" if self.options.open_thunderhead.value else "off"
        if 'open_lake_floria' not in s:
            floria_map = {0: "vanilla", 1: "yerbal", 2: "open"}
            s['open_lake_floria'] = floria_map.get(
                self.options.open_lake_floria.value, 'vanilla')
        if 'open_earth_temple' not in s:
            et_map = {0: "open", 1: "shuffle_eldin", 2: "shuffle_anywhere"}
            s['open_earth_temple'] = et_map.get(
                self.options.open_earth_temple.value, 'open')
        if 'open_lmf' not in s:
            s['open_lmf'] = "on" if self.options.open_lmf.value else "off"

        # Fill ALL remaining shuffle/toggle settings from the cached AP settings.
        # This ensures that when sshd-rando world generation fails entirely (outer
        # except) or when resolved-settings extraction fails (inner except), the
        # logic_converter still sees the correct on/off values for every shuffle
        # toggle — preventing mass location exclusion due to missing keys.
        ap_cache = getattr(self, '_ap_settings_cache', None)
        if ap_cache:
            ap_fallback = self._build_resolved_settings_fallback(ap_cache)
            missing = [k for k in ap_fallback if k not in s]
            for k in missing:
                s[k] = ap_fallback[k]
            if missing:
                print(f"[__init__.py] Filled {len(missing)} shuffle settings from AP options fallback")

    def create_item(self, name: str) -> Item:
        """Create an item by name."""
        data = ITEM_TABLE[name]
        return Item(name, data.classification, data.code, self.player)

    def _apply_fallback_traps(self, item_pool: list[Item]) -> None:
        """
        Apply trap replacement to the hardcoded fallback pool.

        This mirrors sshd-rando trap behavior for fallback generation by
        replacing a fraction of filler items based on trap_mode and enabled
        trap toggles.
        """
        mode_value = self.options.trap_mode.value
        if mode_value == 0:
            return

        enabled_traps: list[str] = []
        if self.options.burn_traps.value:
            enabled_traps.append("Burn Trap")
        if self.options.curse_traps.value:
            enabled_traps.append("Curse Trap")
        if self.options.noise_traps.value:
            enabled_traps.append("Noise Trap")
        if self.options.groose_traps.value:
            enabled_traps.append("Groose Trap")
        if self.options.health_traps.value:
            enabled_traps.append("Health Trap")
        if self.options.teleport_traps.value:
            enabled_traps.append("Teleport Trap")

        if not enabled_traps:
            return

        filler_indexes = [
            index for index, pool_item in enumerate(item_pool)
            if pool_item.classification == IC.filler
        ]
        if not filler_indexes:
            return

        if mode_value == 1:      # trapish
            num_traps = len(filler_indexes) // 10
        elif mode_value == 2:    # trapsome
            num_traps = len(filler_indexes) // 4
        elif mode_value == 3:    # traps_o_plenty
            num_traps = len(filler_indexes) // 2
        elif mode_value == 4:    # traptacular
            num_traps = len(filler_indexes)
        else:
            num_traps = 0

        if num_traps <= 0:
            return

        self.random.shuffle(filler_indexes)
        for replace_index in filler_indexes[:num_traps]:
            trap_name = self.random.choice(enabled_traps)
            item_pool[replace_index] = self.create_item(trap_name)

        print(f"[__init__.py] Fallback trap injection: replaced {num_traps} filler items with traps")
    
    def create_items(self) -> None:
        """
        Create all items for the world.
        
        Uses the sshd-rando world's actual item pool (extracted in generate_early)
        as the source of truth. This ensures ALL config.yaml settings are respected:
        trap_mode, item_pool size, key removal, shuffle-dependent items, etc.
        
        Falls back to a hardcoded STANDARD pool if sshd-rando extraction failed.
        """
        
        # Count total locations (excluding events)
        total_locations = len([
            loc for loc in self.multiworld.get_locations(self.player)
            if loc.address is not None and not getattr(loc, "event", False)
        ])
        
        # Items that are stage names for progressive chains — must NEVER be in the AP pool.
        # sshd-rando uses these internally but the Archipelago pool uses only progressive names.
        # Uses the module-level set (also used to filter item_name_to_id).
        
        # Map sshd-rando stage names back to their progressive item name.
        # When sshd-rando places e.g. "Goddess Longsword" at a location, that's
        # actually a "Progressive Sword" for Archipelago's purposes.
        STAGE_TO_PROGRESSIVE = {
            "Practice Sword": "Progressive Sword",
            "Goddess Sword": "Progressive Sword",
            "Goddess Longsword": "Progressive Sword",
            "Goddess White Sword": "Progressive Sword",
            "Master Sword": "Progressive Sword",
            "True Master Sword": "Progressive Sword",
            "Bow": "Progressive Bow",
            "Iron Bow": "Progressive Bow",
            "Sacred Bow": "Progressive Bow",
            "Beetle": "Progressive Beetle",
            "Hook Beetle": "Progressive Beetle",
            "Quick Beetle": "Progressive Beetle",
            "Tough Beetle": "Progressive Beetle",
            "Slingshot": "Progressive Slingshot",
            "Scattershot": "Progressive Slingshot",
            "Digging Mitts": "Progressive Mitts",
            "Mogma Mitts": "Progressive Mitts",
            "Bug Net": "Progressive Bug Net",
            "Big Bug Net": "Progressive Bug Net",
            "Medium Wallet": "Progressive Wallet",
            "Big Wallet": "Progressive Wallet",
            "Giant Wallet": "Progressive Wallet",
            "Tycoon Wallet": "Progressive Wallet",
            "Adventure Pouch": "Progressive Pouch",
            "Pouch Expansion": "Progressive Pouch",
            "Loftwing": "Progressive Loftwing",
            "Spiral Charge": "Progressive Loftwing",
        }
        
        # Items to skip entirely (not part of the randomized pool)
        SKIP_ITEMS = {
            "Game Beatable",      # Victory event, placed separately
            "Archipelago Item",   # Cross-world placeholder, not in our pool
        }
        # If sailcloth is not being randomized, skip it from the pool (will be precollected below)
        if not self.options.randomize_sailcloth.value:
            SKIP_ITEMS.add("Sailcloth")

        # Goddess Cube items are dummy logic items with no in-game model (oarc: null).
        # They exist in sshd-rando to link cube-strike locations → sky Goddess Chests
        # but must never appear as real items in the AP pool.
        SKIP_GODDESS_CUBES = {name for name in ITEM_TABLE if "Goddess Cube" in name}
        
        # --- SAILCLOTH STARTING ITEM (when not randomized) ---
        # When randomize_sailcloth is off, grant it unconditionally as a precollected item.
        if not self.options.randomize_sailcloth.value:
            self.multiworld.push_precollected(self.create_item("Sailcloth"))
            print(f"[__init__.py] Sailcloth granted as forced starting item (randomize_sailcloth=off)")
        
        # --- PRECOLLECT STARTING ITEMS ---
        # sshd-rando's starting_item_pool (extracted in generate_early) contains items
        # the player begins with. These are SEPARATE from the fill pool — items at
        # locations do NOT include starting items (they were removed before fill).
        # We must precollect them so Archipelago's logic knows they're available.
        starting_items = getattr(self, '_sshd_starting_pool', {})
        
        if starting_items:
            print(f"[__init__.py] Granting {sum(starting_items.values())} starting items as precollected:")
            for raw_name, count in starting_items.items():
                # Convert any stage names to progressive (safety net for progressive_items=on)
                item_name = STAGE_TO_PROGRESSIVE.get(raw_name, raw_name)
                # Generic sshd-rando placeholders have no dungeon, so they can't be
                # meaningfully granted in Archipelago. Never precollect them.
                if raw_name in ("Small Key", "Map"):
                    print(f"  [WARNING] generic '{raw_name}' x{count} has no dungeon - skipped")
                    continue
                # Skip Sailcloth if already force-precollected above
                if item_name == "Sailcloth" and not self.options.randomize_sailcloth.value:
                    print(f"  {item_name} x{count} (skipped, already force-granted)")
                    continue
                if item_name in ITEM_TABLE:
                    for _ in range(count):
                        item = self.create_item(item_name)
                        self.multiworld.push_precollected(item)
                    print(f"  {item_name} x{count}")
                else:
                    print(f"  [WARNING] '{raw_name}' not found in ITEM_TABLE - skipped")
        
        # --- BUILD POOL FROM SSHD-RANDO WORLD (source of truth) ---
        # The sshd-rando world was generated in generate_early() with all config.yaml
        # settings applied. Its filled locations contain the exact items it chose,
        # including traps, respecting item_pool size, key removal, etc.
        # NOTE: Starting items were already removed from sshd-rando's item_pool before
        # fill_worlds() ran, so items at locations are exclusively non-starting items.
        sshd_pool = getattr(self, '_sshd_full_item_pool', {})
        
        item_pool = []
        
        if sshd_pool:
            print(f"[__init__.py] Building Archipelago item pool from sshd-rando world...")
            
            # Build a unified pool: count each item across all sshd-rando locations,
            # converting stage names to progressive names.
            from collections import Counter
            ap_pool_counts = Counter()
            
            for item_name, count in sshd_pool.items():
                # Convert stage names to progressive names
                ap_name = STAGE_TO_PROGRESSIVE.get(item_name, item_name)
                ap_pool_counts[ap_name] += count
            
            # Greg and Tim are AP-only progression items. Keep the vanilla
            # Green Rupee/Tumbleweed junk forms out of the AP pool, but inject
            # one Greg/Tim when the corresponding goal requirement is enabled.
            if self.options.require_greg.value:
                ap_pool_counts["Greg The Green Rupee"] += 1
            ap_pool_counts["Green Rupee"] = 0

            if self.options.require_tim.value:
                ap_pool_counts["Tim The Tumbleweed"] += 1
            ap_pool_counts["Tumbleweed"] = 0

            # Key Rings mode: replace all dungeon-specific small keys with one Key Ring per dungeon.
            # Skeleton Key mode: replace ALL small keys (all dungeons) with a single Skeleton Key.
            sk_mode = self._effective_small_key_mode()  # e.g. "key_rings", "skeleton_key"
            ALL_SMALL_KEY_NAMES = [
                "Skyview Temple Small Key", "Lanayru Mining Facility Small Key",
                "Ancient Cistern Small Key", "Fire Sanctuary Small Key",
                "Sandship Small Key", "Sky Keep Small Key", "Lanayru Caves Small Key",
            ]
            DUNGEON_TO_KEY_RING = {
                "Skyview Temple Small Key":            "Skyview Temple Key Ring",
                "Lanayru Mining Facility Small Key":   "Lanayru Mining Facility Key Ring",
                "Ancient Cistern Small Key":           "Ancient Cistern Key Ring",
                "Fire Sanctuary Small Key":            "Fire Sanctuary Key Ring",
                "Sandship Small Key":                  "Sandship Key Ring",
                "Sky Keep Small Key":                  "Sky Keep Key Ring",
                "Lanayru Caves Small Key":             "Lanayru Caves Key Ring",
            }
            if sk_mode == "key_rings":
                for sk_name in ALL_SMALL_KEY_NAMES:
                    if ap_pool_counts.get(sk_name, 0) > 0:
                        ap_pool_counts[sk_name] = 0
                        ring_name = DUNGEON_TO_KEY_RING[sk_name]
                        ap_pool_counts[ring_name] = 1
                print("[__init__.py] Key Rings mode: replaced small keys with per-dungeon key rings")
            elif sk_mode == "skeleton_key":
                total_removed = 0
                for sk_name in ALL_SMALL_KEY_NAMES:
                    if ap_pool_counts.get(sk_name, 0) > 0:
                        total_removed += ap_pool_counts.pop(sk_name, 0)
                if total_removed > 0:
                    ap_pool_counts["Skeleton Key"] = 1
                    print(f"[__init__.py] Skeleton Key mode: replaced {total_removed} small keys with 1 Skeleton Key")
            elif sk_mode == "all_keys":
                # Add both a per-dungeon Key Ring and a global Skeleton Key
                total_removed = 0
                for sk_name in ALL_SMALL_KEY_NAMES:
                    count = ap_pool_counts.get(sk_name, 0)
                    if count > 0:
                        total_removed += count
                        ap_pool_counts[sk_name] = 0
                        ring_name = DUNGEON_TO_KEY_RING[sk_name]
                        ap_pool_counts[ring_name] = 1
                if total_removed > 0:
                    ap_pool_counts["Skeleton Key"] = 1
                print(f"[__init__.py] All-keys mode: replaced {total_removed} small keys with key rings + 1 Skeleton Key")
            
            # ── Defensive cleanup: items that must never be in the pool ──────
            # Generic "Small Key" / "Map" are sshd-rando placeholders. Archipelago
            # only knows the dungeon-specific names, so any leftover (e.g. from a
            # location whose dungeon could not be resolved) must not leak in.
            for _generic in ("Small Key", "Map"):
                _leftover = ap_pool_counts.pop(_generic, 0)
                if _leftover:
                    print(f"[__init__.py] Dropped {_leftover} unconverted generic '{_generic}' item(s) from the pool")
            # Key Rings only exist when Key Rings are enabled.
            if sk_mode not in ("key_rings", "all_keys"):
                for _ring in DUNGEON_TO_KEY_RING.values():
                    if ap_pool_counts.pop(_ring, 0):
                        print(f"[__init__.py] Dropped '{_ring}' from the pool (Key Rings are off)")
            # The Skeleton Key only exists when it is enabled.
            if sk_mode not in ("skeleton_key", "all_keys"):
                if ap_pool_counts.pop("Skeleton Key", 0):
                    print("[__init__.py] Dropped 'Skeleton Key' from the pool (Skeleton Key is off)")
            # Bird Statue unlock items only exist when statues need unlocking.
            if not self.options.bird_statues_need_unlock.value:
                for _stat in [n for n in list(ap_pool_counts) if n.endswith(" Statue Unlock")]:
                    ap_pool_counts.pop(_stat, None)
            
            # Add all placed items directly to the AP pool.
            # No subtraction needed — sshd-rando already removed starting items
            # from item_pool before fill_worlds() ran, so items at locations
            # are exclusively non-starting items. Starting items were precollected above.
            for ap_name, count in ap_pool_counts.items():
                # Skip items not in our ITEM_TABLE (e.g. sshd-rando internal items)
                if ap_name not in ITEM_TABLE:
                    continue
                
                # Skip non-pool items
                if ap_name in SKIP_ITEMS or ap_name in SKIP_GODDESS_CUBES:
                    continue
                
                for _ in range(count):
                    item_pool.append(self.create_item(ap_name))
            
            # Log trap counts
            trap_count = len([i for i in item_pool if i.classification == IC.trap])
            if trap_count > 0:
                print(f"[__init__.py] Traps in AP pool: {trap_count}")
        else:
            # --- FALLBACK: hardcoded STANDARD pool ---
            # Used only if sshd-rando world extraction failed
            print(f"[__init__.py] WARNING: No sshd-rando pool available, using hardcoded STANDARD fallback")
            
            # Determine excluded types to filter shuffle-dependent items
            excluded_types = self._get_excluded_item_types()
            
            # Map items to the location type they belong to (so we can exclude them)
            _ITEM_TO_LOC_TYPE = {
                "Group of Tadtones": "Tadtones",
                "Gratitude Crystal": "Gratitude Crystals",
            }
            
            POOL_ITEM_COUNTS = {
                "Progressive Sword": 6,
                "Progressive Bow": 3,
                "Progressive Beetle": 4,
                "Progressive Bug Net": 2,
                "Progressive Slingshot": 2,
                "Progressive Mitts": 2,
                "Progressive Pouch": 5,
                "Progressive Wallet": 4,
                "Extra Wallet": 3,
                "Song of the Hero Part": 4,
                "Key Piece": 5,
                "Empty Bottle": 5,
                "Gratitude Crystal Pack": 13,
                "Gratitude Crystal": 15,
                "Group of Tadtones": 17,
                "Skyview Temple Small Key": 2,
                "Ancient Cistern Small Key": 2,
                "Sandship Small Key": 2,
                "Fire Sanctuary Small Key": 3,
                "Lanayru Caves Small Key": 2,
                # Key rings/skeleton key are not in the standard fallback pool
                # (they are added dynamically if small_key_shuffle == key_rings/skeleton_key)
                "Heart Medal": 2,
                "Rupee Medal": 2,
                "Heart Piece": 24,
                "Heart Container": 6,
                "Life Medal": 2,
                "Wooden Shield": 1,
                "Hylian Shield": 1,
                "Cursed Medal": 1,
                "Treasure Medal": 1,
                "Potion Medal": 1,
                "Small Seed Satchel": 1,
                "Small Quiver": 1,
                "Small Bomb Bag": 1,
                "Bug Medal": 1,
                "Golden Skull": 1,
                "Goddess Plume": 1,
                "Dusk Relic": 1,
                "5 Bombs": 1,
                "Green Rupee": 0,
                "Tumbleweed": 0,
            }
            
            # When Earth Temple is open, Key Pieces are removed from the
            # sshd-rando item pool. Mirror that in the AP pool so the counts
            # stay in sync and the fill doesn't place unreachable items.
            if self.options.open_earth_temple.value == 0:  # open
                POOL_ITEM_COUNTS.pop("Key Piece", None)
            
            # Items that must NOT be added by the generic "every progression/useful
            # item" sweep below: they only belong in the pool when their option is on
            # (or never, for the generic placeholders).
            _fb_skip = {"Small Key", "Map", "Skeleton Key", "Archipelago Item"}
            _fb_skip |= {n for n in ITEM_TABLE if n.endswith(" Key Ring")}
            if not self.options.bird_statues_need_unlock.value:
                _fb_skip |= {n for n in ITEM_TABLE if n.endswith(" Statue Unlock")}
            if not self.options.require_greg.value:
                _fb_skip.add("Greg The Green Rupee")
            if not self.options.require_tim.value:
                _fb_skip.add("Tim The Tumbleweed")
            if self.options.boss_key_shuffle.current_key == "removed":
                _fb_skip |= {n for n in ITEM_TABLE if n.endswith(" Boss Key")}
            
            for name, data in ITEM_TABLE.items():
                if name in SKIP_ITEMS or name in PROGRESSIVE_STAGE_ITEMS:
                    continue
                if data.classification == IC.trap:
                    continue
                # Skip items whose shuffle is off
                item_loc_type = _ITEM_TO_LOC_TYPE.get(name)
                if item_loc_type and item_loc_type in excluded_types:
                    continue
                # Skip Goddess Cube dummy items
                if "Goddess Cube" in name:
                    continue
                
                if name in POOL_ITEM_COUNTS:
                    total_count = POOL_ITEM_COUNTS[name]
                    starting_count = starting_items.get(name, 0)
                    pool_count = max(0, total_count - starting_count)
                    for _ in range(pool_count):
                        item_pool.append(self.create_item(name))
                elif data.classification in (IC.progression, IC.useful):
                    if name in _fb_skip:
                        continue
                    starting_count = starting_items.get(name, 0)
                    if starting_count == 0:
                        item_pool.append(self.create_item(name))

            # In the fallback path, apply key_rings / skeleton_key conversion
            _fallback_sk_mode = self._effective_small_key_mode()
            ALL_SMALL_KEY_NAMES_FB = {
                "Skyview Temple Small Key":          "Skyview Temple Key Ring",
                "Lanayru Mining Facility Small Key": "Lanayru Mining Facility Key Ring",
                "Ancient Cistern Small Key":         "Ancient Cistern Key Ring",
                "Fire Sanctuary Small Key":          "Fire Sanctuary Key Ring",
                "Sandship Small Key":                "Sandship Key Ring",
                "Sky Keep Small Key":                "Sky Keep Key Ring",
                "Lanayru Caves Small Key":           "Lanayru Caves Key Ring",
            }
            if _fallback_sk_mode == "key_rings":
                converted_pool = []
                rings_added: set[str] = set()
                for item in item_pool:
                    if item.name in ALL_SMALL_KEY_NAMES_FB:
                        ring = ALL_SMALL_KEY_NAMES_FB[item.name]
                        if ring not in rings_added:
                            converted_pool.append(self.create_item(ring))
                            rings_added.add(ring)
                        # else: drop the extra; key ring already added
                    else:
                        converted_pool.append(item)
                item_pool = converted_pool
            elif _fallback_sk_mode == "skeleton_key":
                sk_added = False
                converted_pool = []
                for item in item_pool:
                    if item.name in ALL_SMALL_KEY_NAMES_FB:
                        if not sk_added:
                            converted_pool.append(self.create_item("Skeleton Key"))
                            sk_added = True
                        # else: drop remaining small keys
                    else:
                        converted_pool.append(item)
                item_pool = converted_pool
            elif _fallback_sk_mode == "all_keys":
                # Key Rings AND Skeleton Key both on: one ring per dungeon + 1 skeleton key
                converted_pool = []
                rings_added = set()
                for item in item_pool:
                    if item.name in ALL_SMALL_KEY_NAMES_FB:
                        ring = ALL_SMALL_KEY_NAMES_FB[item.name]
                        if ring not in rings_added:
                            converted_pool.append(self.create_item(ring))
                            rings_added.add(ring)
                    else:
                        converted_pool.append(item)
                converted_pool.append(self.create_item("Skeleton Key"))
                item_pool = converted_pool
            elif _fallback_sk_mode == "removed":
                # Small keys removed: drop them (Lanayru Caves has its own setting)
                item_pool = [
                    i for i in item_pool
                    if not (i.name in ALL_SMALL_KEY_NAMES_FB and i.name != "Lanayru Caves Small Key")
                ]
        
        # Single-copy dungeon items (maps, boss keys, key rings, skeleton key) that
        # the player already starts with (AP start_inventory or sshd-rando starting
        # items) must not ALSO remain in the pool, e.g. starting with every map while
        # maps are shuffled "own dungeon" would otherwise leave all maps in dungeons.
        from collections import Counter as _Counter
        _precollected = _Counter(
            i.name for i in self.multiworld.precollected_items[self.player]
        )
        _kept_pool = []
        _dropped_dupes = []
        for _it in item_pool:
            _single = (
                _it.name.endswith((" Map", " Boss Key", " Key Ring"))
                or _it.name == "Skeleton Key"
            )
            if _single and _precollected.get(_it.name, 0) > 0:
                _precollected[_it.name] -= 1
                _dropped_dupes.append(_it.name)
                continue
            _kept_pool.append(_it)
        if _dropped_dupes:
            print(f"[__init__.py] Removed {len(_dropped_dupes)} pool item(s) the player already starts with: {sorted(_dropped_dupes)}")
            item_pool = _kept_pool
        
        # Fill remaining slots with weighted junk filler items.
        # NOTE: In the hardcoded fallback path, chest-unsafe items are excluded
        # entirely from generated filler because pre-fill/excluded-location flow can
        # leave only chest locations available near the end of fill.
        JUNK_FILL_WEIGHTS = [
            # Rupees — high weight for variety
            # Green Rupee excluded: capped at 1 in the main pool above
            ("Blue Rupee", 15),
            ("Red Rupee", 15),
            ("Silver Rupee", 8),
            ("Gold Rupee", 3),
            # Ammo
            ("10 Arrows", 3),
            ("5 Bombs", 3),
            ("10 Bombs", 2),
            ("5 Deku Seeds", 2),
            ("10 Deku Seeds", 2),
        ]
        junk_items = [(name, w) for name, w in JUNK_FILL_WEIGHTS if name in ITEM_TABLE]
        junk_names = [name for name, _ in junk_items]
        junk_weights = [w for _, w in junk_items]
        
        while len(item_pool) < total_locations:
            junk_name = self.random.choices(junk_names, weights=junk_weights, k=1)[0]
            item_pool.append(self.create_item(junk_name))

        if not sshd_pool:
            safe_junk_names = [name for name, _ in junk_items]
            safe_junk_weights = [weight for _, weight in junk_items]
            replaced_unsafe = 0
            for index, item in enumerate(item_pool):
                if item.name in self.CHEST_UNSAFE_ITEMS:
                    safe_name = self.random.choices(safe_junk_names, weights=safe_junk_weights, k=1)[0]
                    item_pool[index] = self.create_item(safe_name)
                    replaced_unsafe += 1
            if replaced_unsafe:
                print(f"[__init__.py] Replaced {replaced_unsafe} chest-unsafe fallback items with safe junk")

            # The hardcoded fallback pool starts trap-free by default.
            # Apply trap replacement so trap_mode works without extract data.
            self._apply_fallback_traps(item_pool)

        # If we have more items than locations (can happen when items from
        # excluded locations are recovered into the pool), trim non-progression first
        if len(item_pool) > total_locations:
            excess = len(item_pool) - total_locations
            print(f"[__init__.py] Pool has {len(item_pool)} items but only {total_locations} locations, trimming {excess} items")
            # Sort: progression first, then useful, then filler/trap — trim from the end
            item_pool.sort(key=lambda i: (
                0 if i.classification == IC.progression else
                1 if i.classification == IC.useful else 2
            ))
            item_pool = item_pool[:total_locations]
        
        print(f"[__init__.py] Created item pool:")
        print(f"  Total locations: {total_locations}")
        print(f"  Progression/Useful items: {len([i for i in item_pool if i.classification in (IC.progression, IC.useful)])}")
        print(f"  Filler items: {len([i for i in item_pool if i.classification == IC.filler])}")
        print(f"  Trap items: {len([i for i in item_pool if i.classification == IC.trap])}")
        print(f"  Starting items (precollected): {sum(starting_items.values())}")
        
        # Add items to the multiworld pool
        self.multiworld.itempool += item_pool
    
    # ── Chest-unsafe item set ────────────────────────────────────────────
    # Bugs and materials cause a crash when given from a chest.
    # Used in both create_items() (capping filler) and set_rules() (item_rule).
    CHEST_UNSAFE_ITEMS: frozenset = frozenset({
        # Bugs
        "Faron Grasshopper", "Woodland Rhino Beetle", "Deku Hornet",
        "Skyloft Mantis", "Volcanic Ladybug", "Blessed Butterfly",
        "Lanayru Ant", "Sand Cicada", "Gerudo Dragonfly",
        "Eldin Roller", "Sky Stag Beetle", "Starry Firefly",
        # Materials
        "Hornet Larvae", "Bird Feather", "Tumbleweed", "Lizard Tail",
        "Eldin Ore", "Ancient Flower", "Amber Relic", "Dusk Relic",
        "Jelly Blob", "Monster Claw", "Monster Horn", "Ornamental Skull",
        "Evil Crystal", "Blue Bird Feather", "Golden Skull", "Goddess Plume",
    })

    # ── Dungeon item pre-fill constants ──────────────────────────────────
    
    # Maps each dungeon to its small key name(s), boss key name, map name, and key ring name.
    DUNGEON_ITEM_NAMES: dict[str, dict[str, list[str]]] = {
        "Skyview Temple": {
            "small_keys": ["Skyview Temple Small Key"],
            "key_rings": ["Skyview Temple Key Ring"],
            "boss_keys": ["Skyview Temple Boss Key"],
            "maps": ["Skyview Temple Map"],
        },
        "Earth Temple": {
            "small_keys": [],
            "key_rings": [],
            "boss_keys": ["Earth Temple Boss Key"],
            "maps": ["Earth Temple Map"],
        },
        "Lanayru Mining Facility": {
            "small_keys": ["Lanayru Mining Facility Small Key"],
            "key_rings": ["Lanayru Mining Facility Key Ring"],
            "boss_keys": ["Lanayru Mining Facility Boss Key"],
            "maps": ["Lanayru Mining Facility Map"],
        },
        "Ancient Cistern": {
            "small_keys": ["Ancient Cistern Small Key"],
            "key_rings": ["Ancient Cistern Key Ring"],
            "boss_keys": ["Ancient Cistern Boss Key"],
            "maps": ["Ancient Cistern Map"],
        },
        "Fire Sanctuary": {
            "small_keys": ["Fire Sanctuary Small Key"],
            "key_rings": ["Fire Sanctuary Key Ring"],
            "boss_keys": ["Fire Sanctuary Boss Key"],
            "maps": ["Fire Sanctuary Map"],
        },
        "Sandship": {
            "small_keys": ["Sandship Small Key"],
            "key_rings": ["Sandship Key Ring"],
            "boss_keys": ["Sandship Boss Key"],
            "maps": ["Sandship Map"],
        },
        "Sky Keep": {
            "small_keys": ["Sky Keep Small Key"],
            "key_rings": ["Sky Keep Key Ring"],
            "boss_keys": [],
            "maps": ["Sky Keep Map"],
        },
    }
    
    # All dungeons (AP location regions that are considered "dungeons")
    ALL_DUNGEON_REGIONS: set[str] = set(DUNGEON_ITEM_NAMES.keys())
    
    # Minimum small-key count required to reach each AP region (YAML area) inside
    # a dungeon.  Derived from the sshd-rando YAML exit requirements.  Regions
    # not listed default to 0 (reachable from the dungeon entrance without keys).
    # Used by _place_restricted_items to prevent placing a key behind its own door.
    _KEY_GATED_REGIONS: dict[str, dict[str, int]] = {
        "Skyview Temple": {
            # 1-key door: SVT First Hub Center Room → SVT Second Hub Center Room
            "SVT Second Hub Center Room": 1,
            "SVT Miniboss Room": 1,
            "SVT Second Hub Left Rooms": 1,
            # 2-key door: SVT Second Hub Center Room → SVT Staldra Room
            "SVT Staldra Room": 2,
            "SVT Last Room Before Spider": 2,
            "SVT Last Room Before Rope": 2,
            "SVT Last Room After Rope": 2,
            "SVT Last Room Near Chest after Vines": 2,
            "Skyview Boss Room": 2,
            "Skyview Spring - Slingshot top of Door": 2,
            "Skyview Spring - Bonk Broken Left Pillar": 2,
            "Skyview Spring - Bonk Broken Right Pillar": 2,
            "Skyview Spring - Rupee on Spring Pillar": 2,
            "Skyview Spring - Slingshot Post Left of Goddess Crest": 2,
            "Skyview Spring - Slingshot Post Right of Goddess Crest": 2,
            "Skyview Spring - Goddess Cube behind Crest": 2,
            "Skyview Spring": 2,
        },
        "Earth Temple": {
            # ET doesn't have small keys, but include for completeness
        },
        "Lanayru Mining Facility": {
            # 1-key door: LMF First Hub → LMF Key Locked Room
            "LMF Key Locked Room": 1,
            # Downstream of LMF Key Locked Room (via Timeshift Stone event):
            # LMF Hop Across Boxes Room is only reachable via the key-locked chain
            # when shortcut_lmf_boxes is off.  Without this, the small key may be
            # placed in the Hop Across Boxes chests, creating a deadlock.
            "LMF Hop Across Boxes Room": 1,
            "LMF Hop Across Boxes Room Near Exit": 1,
        },
        "Ancient Cistern": {
            # Both key doors require all 2 keys
            "AC Back Room": 2,
            "AC Inside Statue": 2,
            "AC Basement": 2,
            "AC Under the Statue": 2,
            "AC Basement Rotating Vines": 2,
            "AC Basement Bone Pile with Long Thread": 2,
            "AC Platform with Thread to Basement": 2,
            "AC Platform Before Boss": 2,
            "Ancient Cistern Boss Room": 2,
            "Ancient Cistern Flame Room": 2,
        },
        "Fire Sanctuary": {
            # 1-key door: FS First Room Past Water Plants → FS First Outside
            "FS First Outside Section": 1,
            "FS First Magmanos Room": 1,
            "FS First Magmanos Room Balcony": 1,
            "FS South Bridge": 1,
            "FS Room with First Lava River": 1,
            "FS Room with First Lava River Past River": 1,
            "FS First Trapped Mogma Room Upper": 1,
            "FS North Bridge West Side": 1,
            "FS North Bridge Bottom": 1,
            "FS North Bridge East Side": 1,
            "FS Second Trapped Mogma Room": 1,
            "FS Under Magmanos Fight Room Past Sliding Door": 1,
            # 2-key door: FS Room w/ First Lava River Past River → FS Water Fruit Room
            "FS Water Fruit Room": 2,
            "FS Water Fruit Room After Frog": 2,
            "FS Magmanos Fight Room": 2,
            "FS First Trapped Mogma Room Lower": 2,
            "FS Under Magmanos Fight Room": 2,
            # 3-key door: FS Under Magmanos Fight Room → FS West of Boss Door Before Lava River
            "FS West of Boss Door Before Lava River": 3,
            "FS West of Boss Door": 3,
            "FS In Front of Boss Door": 3,
            "FS In Front of Boss Door Past Bars": 3,
            "FS Lizalfos Fight Room": 3,
            "FS Staircase Room Lower": 3,
            "FS Staricase Room Upper": 3,
            "FS Boss Key Room": 3,
            "Fire Sanctuary Boss Room": 3,
            "Fire Sanctuary Flame Room": 3,
            # Accessible from FS In Front of Boss Door (tier 3)
            "Inside the Fire Sanctuary Statue": 3,
        },
        "Sandship": {
            # All key doors require all 2 keys
            "Sandship Captain's Cabin": 2,
            "Sandship Ship's Bow": 2,
        },
        "Sky Keep": {
            # 1-key door: SK Ancient Cistern Room South → SK Sacred Power of Farore Room
            "SK Sacred Power of Farore Room": 1,
        },
    }
    
    # Maps each dungeon to its parent "hint region" (the overworld area outside the dungeon).
    # Used for "own_region" key shuffle mode.
    DUNGEON_TO_HINT_REGION: dict[str, str] = {
        "Skyview Temple": "Faron Woods",
        "Earth Temple": "Eldin Volcano",
        "Lanayru Mining Facility": "Lanayru Desert",
        "Ancient Cistern": "Lake Floria",
        "Fire Sanctuary": "Volcano Summit",
        "Sandship": "Lanayru Sand Sea",
        "Sky Keep": "Central Skyloft",
    }
    
    # Maps each hint region to the set of AP location regions it encompasses.
    HINT_REGION_TO_AP_REGIONS: dict[str, set[str]] = {
        "Faron Woods": {"Faron Woods", "Deep Woods", "Inside the Great Tree",
                        "Inside the Flooded Great Tree", "Flooded Faron Woods"},
        "Lake Floria": {"Lake Floria", "Floria Waterfall"},
        "Eldin Volcano": {"Eldin Volcano", "Mogma Turf", "Bokoblin Base",
                          "Lower Eldin Cave", "Upper Eldin Cave", "Thrill Digger Cave"},
        "Volcano Summit": {"Volcano Summit"},
        "Lanayru Desert": {"Lanayru Mine", "Lanayru Desert", "Temple of Time",
                           "Fire Node", "Lightning Node"},
        "Lanayru Sand Sea": {"Lanayru Gorge", "Ancient Harbour", "Shipyard",
                             "Skipper's Retreat", "Skipper's Retreat Shack",
                             "Pirate Stronghold", "Pirate Stronghold Interior", "Pirate Stronghold Dock",
                             "Construction Bay"},
        "Central Skyloft": {"Central Skyloft", "Upper Skyloft", "Skyloft Village",
                            "Knight Academy", "Sparring Hall", "Bazaar",
                            "Batreaux's House", "Lumpy Pumpkin",
                            "Inside the Statue of the Goddess"},
    }
    
    # All regions that are considered "overworld" (non-dungeon, non-sky).
    # Built dynamically; used for "overworld" key shuffle mode.
    
    def _get_dungeon_locations(self, dungeon: str) -> list:
        """Get all unfilled AP locations in a specific dungeon."""
        return [
            loc for loc in self.multiworld.get_locations(self.player)
            if loc.address is not None
            and loc.item is None
            and not self._is_user_excluded(loc)
            and getattr(loc, "sshd_region", loc.name.split(" - ")[0] if " - " in loc.name else "") == dungeon
        ]
    
    def _get_locations_by_region_names(self, region_names: set[str]) -> list:
        """Get all unfilled AP locations whose region is in the given set."""
        from .Locations import LOCATION_TABLE
        return [
            loc for loc in self.multiworld.get_locations(self.player)
            if loc.address is not None
            and loc.item is None
            and not self._is_user_excluded(loc)
            and LOCATION_TABLE.get(loc.name, None) is not None
            and LOCATION_TABLE[loc.name].region in region_names
        ]
    
    def _get_all_dungeon_location_set(self) -> set[str]:
        """Get the set of all location names that are inside any dungeon."""
        from .Locations import LOCATION_TABLE
        return {
            name for name, loc_data in LOCATION_TABLE.items()
            if loc_data.region in self.ALL_DUNGEON_REGIONS
        }

    def _get_overworld_locations(self) -> list:
        """Get all unfilled AP locations in the overworld (not in a dungeon, not in sky/skyloft)."""
        from .Locations import LOCATION_TABLE
        dungeon_locs = self._get_all_dungeon_location_set()
        return [
            loc for loc in self.multiworld.get_locations(self.player)
            if loc.address is not None
            and loc.item is None
            and not self._is_user_excluded(loc)
            and loc.name not in dungeon_locs
        ]
    
    def pre_fill(self) -> None:
        """
        Restrict dungeon items (small keys, boss keys, maps) based on shuffle settings.
        
        This pulls restricted items out of the general multiworld.itempool and places
        them into only valid locations using fill_restrictive, so Archipelago's fill
        algorithm respects the player's key/map shuffle settings.
        
        Placement order (earlier phases have higher priority):
          1. Triforce pieces at required dungeon end locations
          2. Progressive Swords at dungeon end locations
          3. Other progression at dungeon end locations
          4. Small keys, boss keys, maps (restricted by shuffle mode)
          5. Triforce Shuffle fallback (vanilla / sky_keep only if not already placed)
        """
        from .Locations import LOCATION_TABLE
        # fill_restrictive is no longer used — direct placement handles all
        # dungeon-restricted items since sshd-rando verified completability.
        
        small_key_mode = self._effective_small_key_mode()   # e.g. "own_region"
        boss_key_mode = self.options.boss_key_shuffle.current_key     # e.g. "own_dungeon" 
        map_mode = self.options.map_shuffle.current_key               # e.g. "own_dungeon_restricted"
        triforce_mode = self.options.triforce_shuffle.current_key     # e.g. "anywhere"
        # Keep the true AP required-dungeon count for selection/barren handling.
        required_count = self._effective_required_dungeon_count()
        chosen_dungeons = self._user_chosen_dungeons()
        # When dungeon_goal_requirement AP toggle is on, the goal condition checks
        # dungeon count at victory time, so progression should not be forced to
        # dungeon-end locations.
        should_force_end_of_dungeon_progression = (
            not self.options.dungeon_goal_requirement.value and required_count > 0
        )
        
        print(f"[__init__.py] pre_fill (v2-direct): small_keys={small_key_mode}, boss_keys={boss_key_mode}, "
              f"map_mode={map_mode}, triforce={triforce_mode}, required_dungeons={required_count}, "
              f"dungeon_goal_requirement={self.options.dungeon_goal_requirement.value}")
        
        # "anywhere" and "removed" modes need no restriction — AP fill handles them.
        # "vanilla" is handled by sshd-rando's fill, but we also enforce it here.
        
        def _collect_items_from_pool(item_names: list[str]) -> list:
            """Remove and return all items with matching names from multiworld.itempool."""
            collected = []
            remaining = []
            name_set = set(item_names)
            for item in self.multiworld.itempool:
                if item.player == self.player and item.name in name_set:
                    collected.append(item)
                else:
                    remaining.append(item)
            self.multiworld.itempool = remaining
            return collected
        
        def _get_valid_locations_for_mode(mode: str, dungeon: str) -> list:
            """Valid unfilled locations for a shuffle mode and dungeon, minus any
            location the player excluded in their YAML."""
            return [
                loc for loc in _get_valid_locations_for_mode_unfiltered(mode, dungeon)
                if not self._is_user_excluded(loc)
            ]

        def _get_valid_locations_for_mode_unfiltered(mode: str, dungeon: str) -> list:
            """Get valid unfilled locations for a given shuffle mode and dungeon."""
            if mode in ("own_dungeon", "own_dungeon_restricted", "own_dungeon_unrestricted", "vanilla"):
                # Restrict to the dungeon's own locations
                return [
                    loc for loc in self.multiworld.get_locations(self.player)
                    if loc.address is not None
                    and loc.item is None
                    and LOCATION_TABLE.get(loc.name) is not None
                    and LOCATION_TABLE[loc.name].region == dungeon
                ]
            elif mode == "any_dungeon":
                # Restrict to any dungeon location
                return [
                    loc for loc in self.multiworld.get_locations(self.player)
                    if loc.address is not None
                    and loc.item is None
                    and LOCATION_TABLE.get(loc.name) is not None
                    and LOCATION_TABLE[loc.name].region in self.ALL_DUNGEON_REGIONS
                ]
            elif mode == "own_region":
                # Restrict to dungeon + its parent hint region
                hint_region = self.DUNGEON_TO_HINT_REGION.get(dungeon, "")
                valid_regions = self.HINT_REGION_TO_AP_REGIONS.get(hint_region, set()).copy()
                valid_regions.add(dungeon)  # Include the dungeon itself
                return [
                    loc for loc in self.multiworld.get_locations(self.player)
                    if loc.address is not None
                    and loc.item is None
                    and LOCATION_TABLE.get(loc.name) is not None
                    and LOCATION_TABLE[loc.name].region in valid_regions
                ]
            elif mode == "overworld":
                # Restrict to non-dungeon locations
                all_dungeon_locs = self._get_all_dungeon_location_set()
                return [
                    loc for loc in self.multiworld.get_locations(self.player)
                    if loc.address is not None
                    and loc.item is None
                    and loc.name not in all_dungeon_locs
                ]
            else:
                # "anywhere" or "removed" — no restriction needed
                return []
        
        def _place_restricted_items(item_type: str, mode: str, items_by_dungeon: dict[str, list]):
            """Place items restricted to valid locations per dungeon using direct placement.
            
            For small keys, uses _KEY_GATED_REGIONS to ensure keys are never placed
            behind the doors they open (e.g., the 2nd AC Small Key can't go in a
            location behind the 2-key door).  Keys are placed greedily: key K of N
            is placed only in a location reachable with K-1 keys.
            
            For boss keys and maps, simple random placement is fine since they don't
            gate access to the regions where they can be found.
            """
            if mode in ("anywhere", "removed"):
                return  # No restriction — leave items in the general pool
            
            for dungeon, items in items_by_dungeon.items():
                if not items:
                    continue
                    
                valid_locations = _get_valid_locations_for_mode(mode, dungeon)
                
                # Boss keys must NEVER go in boss-locked locations (behind the
                # boss door): "Defeat Boss" and dungeon reward/flame locations.
                if item_type == "boss_keys":
                    boss_locked = set(DUNGEON_END_LOCATIONS.get(dungeon, []))
                    boss_locked.add(f"{dungeon} - Defeat Boss")
                    before = len(valid_locations)
                    valid_locations = [loc for loc in valid_locations
                                       if loc.name not in boss_locked]
                    excluded = before - len(valid_locations)
                    if excluded:
                        print(f"[__init__.py] Excluded {excluded} boss-locked location(s) "
                              f"from {dungeon} boss key placement")
                
                if not valid_locations:
                    print(f"[__init__.py] WARNING: No valid locations for {item_type} "
                          f"in {dungeon} with mode={mode}. Leaving in general pool.")
                    self.multiworld.itempool.extend(items)
                    continue
                
                # For small keys, place in logic order to avoid self-locking.
                key_gates = self._KEY_GATED_REGIONS.get(dungeon, {})
                if item_type == "small_keys" and key_gates:
                    # Classify each location by the minimum keys needed to reach it.
                    locs_by_tier: dict[int, list] = {}
                    for loc in valid_locations:
                        region_name = loc.parent_region.name if loc.parent_region else ""
                        min_keys = key_gates.get(region_name, 0)
                        locs_by_tier.setdefault(min_keys, []).append(loc)
                    
                    # Shuffle within each tier
                    for tier_locs in locs_by_tier.values():
                        self.random.shuffle(tier_locs)
                    
                    n_keys = len(items)
                    placed_count = 0
                    for k in range(n_keys):
                        # Key (k+1) needs a location reachable with at most k keys.
                        # Collect all locations from tiers 0..k.
                        candidates = []
                        for tier in sorted(locs_by_tier.keys()):
                            if tier <= k:
                                candidates.extend(locs_by_tier[tier])
                        
                        if candidates:
                            loc = candidates.pop(0)
                            # Remove from the tier so it's not reused
                            tier_key = key_gates.get(
                                loc.parent_region.name if loc.parent_region else "", 0
                            )
                            if loc in locs_by_tier.get(tier_key, []):
                                locs_by_tier[tier_key].remove(loc)
                            
                            item = items.pop(0)
                            loc.place_locked_item(item)
                            placed_count += 1
                        else:
                            print(f"[__init__.py] WARNING: No safe location for "
                                  f"key {k+1}/{n_keys} in {dungeon}")
                            break
                    
                    if placed_count > 0:
                        print(f"[__init__.py] Placed {placed_count} {item_type} in {dungeon} "
                              f"(logic-aware)")
                    if items:
                        print(f"[__init__.py] WARNING: {len(items)} excess {item_type} for {dungeon}")
                        self.multiworld.itempool.extend(items)
                else:
                    # Non-key items or dungeons with no key gates: simple random placement
                    self.random.shuffle(valid_locations)
                    
                    placed_count = 0
                    while items and valid_locations:
                        item = items.pop(0)
                        loc = valid_locations.pop(0)
                        loc.place_locked_item(item)
                        placed_count += 1
                    
                    if placed_count > 0:
                        print(f"[__init__.py] Placed {placed_count} {item_type} in {dungeon}")
                    
                    if items:
                        print(f"[__init__.py] WARNING: {len(items)} excess {item_type} for {dungeon} "
                              f"(not enough locations), adding to general pool")
                        self.multiworld.itempool.extend(items)
        
        # ── End-of-Dungeon Priority Placement (FIRST) ───────────────────
        # Place Triforce pieces and important progression items at dungeon
        # end locations BEFORE keys/maps, so keys can't steal these slots.
        
        DUNGEON_END_LOCATIONS: dict[str, list[str]] = {
            "Skyview Temple": [
                "Skyview Spring - Strike Crest",
            ],
            "Earth Temple": [
                "Earth Spring - Strike Crest",
            ],
            "Lanayru Mining Facility": [
                "Lanayru Mining Facility - Exit Hall of Ancient Robots",
            ],
            "Ancient Cistern": [
                "Ancient Cistern - Farore's Flame",
            ],
            "Sandship": [
                "Sandship - Nayru's Flame",
            ],
            "Fire Sanctuary": [
                "Fire Sanctuary - Din's Flame",
            ],
            "Sky Keep": [
                "Sky Keep - Sacred Power of Din",
                "Sky Keep - Sacred Power of Nayru",
                "Sky Keep - Sacred Power of Farore",
            ],
        }
        
        include_sky_keep = self._effective_include_sky_keep()
        all_main_dungeons = [
            "Skyview Temple", "Earth Temple", "Lanayru Mining Facility",
            "Ancient Cistern", "Sandship", "Fire Sanctuary",
        ]
        if include_sky_keep:
            all_main_dungeons.append("Sky Keep")
        all_dungeon_end_locations = {
            loc_name
            for dungeon in all_main_dungeons
            for loc_name in DUNGEON_END_LOCATIONS.get(dungeon, [])
        }

        def _demote_dungeon_progression_items(target_dungeons: list[str], label: str) -> None:
            if not target_dungeons:
                return
            dungeon_item_names = set()
            for dungeon in target_dungeons:
                dungeon_info = self.DUNGEON_ITEM_NAMES.get(dungeon, {})
                dungeon_item_names.update(dungeon_info.get("small_keys", []))
                dungeon_item_names.update(dungeon_info.get("key_rings", []))
                dungeon_item_names.update(dungeon_info.get("boss_keys", []))

            demoted_count = 0
            for item in self.multiworld.itempool:
                if item.player != self.player or item.name not in dungeon_item_names:
                    continue
                if IC.progression in item.classification:
                    item.classification = IC.filler
                    demoted_count += 1

            if demoted_count:
                print(f"[__init__.py] pre_fill: Demoted {demoted_count} key item(s) in {label} "
                      f"from progression to filler")

        def _apply_barren_exclusions(candidate_locations: list, label: str) -> None:
            """Make every location in an unrequired (barren) dungeon filler-only.

            Each location is locked with a filler item taken from the pool, so the
            whole dungeon is filler from start to finish, not just up to the first
            key. Any location left over because the pool ran out of filler is marked
            EXCLUDED as a fallback, which still blocks progression items.
            """
            selected_locations = list(candidate_locations)
            self.random.shuffle(selected_locations)

            filler_pool = [
                item for item in self.multiworld.itempool
                if item.player == self.player and item.classification == IC.filler
            ]
            self.random.shuffle(filler_pool)

            placed_count = min(len(selected_locations), len(filler_pool))
            used_item_ids = set()
            for loc, item in zip(selected_locations[:placed_count], filler_pool[:placed_count]):
                loc.place_locked_item(item)
                used_item_ids.add(id(item))

            if used_item_ids:
                self.multiworld.itempool = [
                    item for item in self.multiworld.itempool
                    if id(item) not in used_item_ids
                ]

            remaining = selected_locations[placed_count:]
            for loc in remaining:
                loc.progress_type = LocationProgressType.EXCLUDED

            print(f"[__init__.py] pre_fill: Filled {placed_count} locations in {label} "
                  f"with filler (empty_unrequired_dungeons)")
            if remaining:
                print(f"[__init__.py] WARNING: Not enough filler for {label}; "
                      f"{len(remaining)} location(s) marked EXCLUDED instead")

        # Build dungeon → set of AP region names from YAML area_data so we can find
        # event locations (address=None) that live inside unrequired dungeons.
        # Events in unrequired dungeons must be demoted from progression to filler,
        # otherwise the post-fill accessibility sweep flags them as permanently stuck.
        _dungeon_to_region_names: dict[str, set[str]] = {}
        if hasattr(self, '_logic_converter') and hasattr(self._logic_converter, 'area_data'):
            for _area_node in self._logic_converter.area_data:
                _dungeon = _area_node.get("dungeon")
                if _dungeon:
                    _dungeon_to_region_names.setdefault(_dungeon, set()).add(_area_node["name"])
        # Several "spring/satellite" areas are defined outside dungeon YAML files and
        # carry no dungeon: tag.  Hardcode them into the correct parent dungeon.
        _dungeon_to_region_names.setdefault("Fire Sanctuary", set()).add("Inside the Fire Sanctuary Statue")
        _dungeon_to_region_names.setdefault("Skyview Temple", set()).add("Skyview Spring")
        _dungeon_to_region_names.setdefault("Earth Temple", set()).add("Earth Spring")

        def _demote_unrequired_dungeon_events(dungeons_to_demote: list, label: str) -> None:
            """Demote event items (address=None) inside unrequired dungeon regions from
            progression to filler so the post-fill sweep doesn't flag them as stuck."""
            unrequired_region_names: set[str] = set()
            for _d in dungeons_to_demote:
                unrequired_region_names.update(_dungeon_to_region_names.get(_d, set()))
            demoted = 0
            for loc in self.multiworld.get_locations(self.player):
                if loc.address is not None or loc.item is None:
                    continue
                if loc.parent_region and loc.parent_region.name in unrequired_region_names:
                    loc.item.classification = IC.filler
                    demoted += 1
            if demoted:
                print(f"[__init__.py] pre_fill: Demoted {demoted} event item(s) in {label} "
                      f"unrequired dungeon regions from progression to filler")

        # If the true required count is 0 and empty_unrequired_dungeons is on,
        # all dungeons are barren.
        # Do not apply this while dungeon_goal_requirement is on, or dungeon
        # completion events can become permanently unreachable.
        if (
            required_count == 0
            and self.options.empty_unrequired_dungeons.value
            and not self.options.dungeon_goal_requirement.value
        ):
            _demote_dungeon_progression_items(all_main_dungeons, "all dungeons")
            _all_barren_region_names = set()
            for _d in all_main_dungeons:
                _all_barren_region_names.update(_dungeon_to_region_names.get(_d, {_d}))
            dungeon_locations = []
            for loc in self.multiworld.get_locations(self.player):
                if loc.address is None or loc.item is not None:
                    continue
                loc_data = LOCATION_TABLE.get(loc.name)
                if (loc_data and loc_data.region in _all_barren_region_names) or loc.name in all_dungeon_end_locations:
                    dungeon_locations.append(loc)
            _apply_barren_exclusions(dungeon_locations, "all dungeons")
            _demote_unrequired_dungeon_events(list(all_main_dungeons), "all dungeons")
        elif required_count == 0 and self.options.empty_unrequired_dungeons.value:
            print("[__init__.py] pre_fill: Skipping all-dungeons barren mode because dungeon_goal_requirement is enabled")

        if required_count > 0:
            eligible_dungeons = list(all_main_dungeons)
            
            # Use the dungeons the player chose; otherwise pick randomly
            if chosen_dungeons:
                selected_dungeons = [d for d in eligible_dungeons if d in chosen_dungeons]
                selected_count = len(selected_dungeons)
            else:
                selected_count = min(required_count, len(eligible_dungeons))
                self.random.shuffle(eligible_dungeons)
                selected_dungeons = eligible_dungeons[:selected_count]
            
            # Store the selection so _generate_sshd_patches can sync Fi's text
            self._ap_required_dungeons = list(selected_dungeons)

            # With empty_unrequired_dungeons on, mark all unrequired dungeon locations
            # as EXCLUDED so AP's fill algorithm never places progression items there.
            if self.options.empty_unrequired_dungeons.value:
                unrequired_dungeons = [d for d in eligible_dungeons if d not in selected_dungeons]
                _demote_dungeon_progression_items(unrequired_dungeons, str(unrequired_dungeons))
                unrequired_end_locations = {
                    loc_name
                    for dungeon in unrequired_dungeons
                    for loc_name in DUNGEON_END_LOCATIONS.get(dungeon, [])
                }
                _unrequired_region_names = set()
                for _d in unrequired_dungeons:
                    _unrequired_region_names.update(_dungeon_to_region_names.get(_d, {_d}))
                dungeon_locations = []
                for loc in self.multiworld.get_locations(self.player):
                    if loc.address is None or loc.item is not None:
                        continue
                    loc_data = LOCATION_TABLE.get(loc.name)
                    if (loc_data and loc_data.region in _unrequired_region_names) or loc.name in unrequired_end_locations:
                        dungeon_locations.append(loc)
                _apply_barren_exclusions(dungeon_locations, str(unrequired_dungeons))
                _demote_unrequired_dungeon_events(unrequired_dungeons, str(unrequired_dungeons))

            if should_force_end_of_dungeon_progression:
                # Collect unfilled end-of-dungeon locations for the selected dungeons
                end_loc_names: set[str] = set()
                for dungeon in selected_dungeons:
                    end_loc_names.update(DUNGEON_END_LOCATIONS.get(dungeon, []))
                # Sky Keep's Sacred Power rooms must not be forced end-of-dungeon slots.
                # They are gated by the same progression items placed here, so pinning
                # every progression item to dungeon ends (9 items into 9 slots) leaves
                # no slack and can make the seed unbeatable. Let normal fill place them.
                if "Sky Keep" in selected_dungeons:
                    end_loc_names -= set(DUNGEON_END_LOCATIONS.get("Sky Keep", []))
                    print("[__init__.py] pre_fill: Excluding Sky Keep Sacred Power locations from forced end-of-dungeon placement")

                def _get_unfilled_end_locations() -> list:
                    return [
                        loc for loc in self.multiworld.get_locations(self.player)
                        if loc.address is not None
                        and loc.item is None
                        and not self._is_user_excluded(loc)
                        and loc.name in end_loc_names
                    ]

                available_end_locs = _get_unfilled_end_locations()
                print(f"[__init__.py] pre_fill: End-of-dungeon placement for {selected_count} dungeons: "
                      f"{selected_dungeons} ({len(available_end_locs)} available end locations)")

                # Phase 1: Triforce pieces (highest priority)
                # Direct placement — sshd-rando verified completability, so we just
                # need triforces at dungeon end locations without AP reachability checks.
                triforce_end_items = _collect_items_from_pool([
                    "Triforce of Courage", "Triforce of Power", "Triforce of Wisdom"
                ])
                if triforce_end_items:
                    locs = _get_unfilled_end_locations()
                    self.random.shuffle(locs)
                    self.random.shuffle(triforce_end_items)
                    placed_count = 0
                    while triforce_end_items and locs:
                        item = triforce_end_items.pop(0)
                        loc = locs.pop(0)
                        loc.place_locked_item(item)
                        placed_count += 1
                    print(f"[__init__.py] pre_fill: Placed {placed_count}/3 Triforce pieces at dungeon ends")
                    if triforce_end_items:
                        self.multiworld.itempool.extend(triforce_end_items)

                # Phase 2: Progressive Swords (second priority)
                sword_end_items = _collect_items_from_pool(["Progressive Sword"])
                if sword_end_items:
                    locs = _get_unfilled_end_locations()
                    self.random.shuffle(locs)
                    sword_count = len(sword_end_items)
                    placed = 0
                    while sword_end_items and locs:
                        item = sword_end_items.pop(0)
                        loc = locs.pop(0)
                        loc.place_locked_item(item)
                        placed += 1
                    print(f"[__init__.py] pre_fill: Placed {placed}/{sword_count} Progressive Swords at dungeon ends")
                    if sword_end_items:
                        self.multiworld.itempool.extend(sword_end_items)

                # Phase 3: Other progression items (lowest priority, fill remaining slots)
                remaining_end_locs = _get_unfilled_end_locations()
                if remaining_end_locs:
                    other_progression = [
                        item for item in self.multiworld.itempool
                        if item.player == self.player and item.classification == IC.progression
                    ]
                    if other_progression:
                        # Remove from pool temporarily
                        other_set = set(id(item) for item in other_progression)
                        self.multiworld.itempool = [
                            item for item in self.multiworld.itempool
                            if id(item) not in other_set
                        ]
                        self.random.shuffle(remaining_end_locs)
                        self.random.shuffle(other_progression)
                        other_count = len(other_progression)
                        placed = 0
                        while other_progression and remaining_end_locs:
                            item = other_progression.pop(0)
                            loc = remaining_end_locs.pop(0)
                            loc.place_locked_item(item)
                            placed += 1

                        print(f"[__init__.py] pre_fill: Placed {placed}/{other_count} other progression items at dungeon ends")
                        if other_progression:
                            self.multiworld.itempool.extend(other_progression)
            else:
                print("[__init__.py] pre_fill: Skipping end-of-dungeon progression placement (dungeon_goal_requirement is enabled)")
        
        # ── Small Keys ───────────────────────────────────────────────────
        if small_key_mode not in ("anywhere", "removed", "key_rings", "skeleton_key", "all_keys"):
            small_key_items: dict[str, list] = {}
            for dungeon, info in self.DUNGEON_ITEM_NAMES.items():
                items = _collect_items_from_pool(info["small_keys"])
                if items:
                    small_key_items[dungeon] = items
            
            total_sk = sum(len(v) for v in small_key_items.values())
            print(f"[__init__.py] pre_fill: Placing {total_sk} small keys with mode={small_key_mode}")
            _place_restricted_items("small_keys", small_key_mode, small_key_items)

        # ── Key Rings ────────────────────────────────────────────────────
        # Each key ring counts as all small keys for its dungeon.
        # Place it in tier-0 (no key doors required) within the dungeon.
        if small_key_mode in ("key_rings", "all_keys"):
            key_ring_items: dict[str, list] = {}
            for dungeon, info in self.DUNGEON_ITEM_NAMES.items():
                items = _collect_items_from_pool(info.get("key_rings", []))
                if items:
                    key_ring_items[dungeon] = items
            # Also handle Lanayru Caves Key Ring
            lc_rings = _collect_items_from_pool(["Lanayru Caves Key Ring"])
            if lc_rings:
                key_ring_items["Lanayru Caves"] = lc_rings

            total_kr = sum(len(v) for v in key_ring_items.values())

            # Respect the underlying Small Key Shuffle preference: "anywhere"
            # means these can go anywhere in the ENTIRE multiworld, not just
            # this player's own game. Release them to the general item pool
            # so AP's standard fill places them across all players' worlds.
            if self.options.small_key_shuffle.current_key == "anywhere":
                for items in key_ring_items.values():
                    self.multiworld.itempool.extend(items)
                if total_kr > 0:
                    print(f"[__init__.py] pre_fill: Releasing {total_kr} key rings to the "
                          f"general pool (small_key_shuffle=anywhere, can appear in any game)")
            elif total_kr > 0:
                print(f"[__init__.py] pre_fill: Placing {total_kr} key rings (tier-0 in own dungeon)")
                for dungeon, items in key_ring_items.items():
                    if not items:
                        continue
                    valid_locations = _get_valid_locations_for_mode("own_dungeon", dungeon)
                    if not valid_locations:
                        # Lanayru Caves may not match dungeon names exactly; try region match
                        valid_locations = [
                            loc for loc in self.multiworld.get_locations(self.player)
                            if loc.address is not None and loc.item is None
                            and not self._is_user_excluded(loc)
                            and LOCATION_TABLE.get(loc.name) is not None
                            and LOCATION_TABLE[loc.name].region in (
                                "Lanayru Caves", "Lanayru Caves Past Locked Door"
                            )
                        ] if dungeon == "Lanayru Caves" else []
                    if not valid_locations:
                        print(f"[__init__.py] WARNING: No valid locations for key ring in {dungeon}. "
                              f"Adding to general pool.")
                        self.multiworld.itempool.extend(items)
                        continue

                    # Restrict to tier-0: locations NOT behind any key door in this dungeon
                    key_gates = self._KEY_GATED_REGIONS.get(dungeon, {})
                    tier0_locs = [
                        loc for loc in valid_locations
                        if key_gates.get(loc.parent_region.name if loc.parent_region else "", 0) == 0
                    ]
                    placement_pool = tier0_locs if tier0_locs else valid_locations
                    self.random.shuffle(placement_pool)

                    placed = 0
                    while items and placement_pool:
                        item = items.pop(0)
                        loc = placement_pool.pop(0)
                        loc.place_locked_item(item)
                        placed += 1

                    if placed:
                        print(f"[__init__.py] Placed {placed} key ring(s) in {dungeon} (tier-0)")
                    if items:
                        print(f"[__init__.py] WARNING: excess key ring for {dungeon}, adding to pool")
                        self.multiworld.itempool.extend(items)

        # ── Skeleton Key ─────────────────────────────────────────────────
        # One global item that unlocks all key doors. Must be placed before
        # any key-gated area to avoid soft-locks.
        if small_key_mode in ("skeleton_key", "all_keys"):
            sk_items = _collect_items_from_pool(["Skeleton Key"])

            # Same "anywhere" release logic as Key Rings above.
            if sk_items and self.options.small_key_shuffle.current_key == "anywhere":
                self.multiworld.itempool.extend(sk_items)
                print(f"[__init__.py] pre_fill: Releasing Skeleton Key to the general pool "
                      f"(small_key_shuffle=anywhere, can appear in any game)")
                sk_items = []

            if sk_items:
                # Collect all key-gated regions across all dungeons (tier > 0)
                all_gated_regions: set[str] = set()
                for dungeon_gates in self._KEY_GATED_REGIONS.values():
                    all_gated_regions.update(dungeon_gates.keys())
                # Also gate Lanayru Caves past-locked-door region
                all_gated_regions.add("Lanayru Caves Past Locked Door")

                # Valid: any non-event location that is NOT in a key-gated region
                valid_locations = [
                    loc for loc in self.multiworld.get_locations(self.player)
                    if loc.address is not None and loc.item is None
                    and not self._is_user_excluded(loc)
                    and (loc.parent_region is None or loc.parent_region.name not in all_gated_regions)
                ]
                if not valid_locations:
                    print("[__init__.py] WARNING: No tier-0 locations for Skeleton Key. "
                          "Returning to general pool.")
                    self.multiworld.itempool.extend(sk_items)
                else:
                    self.random.shuffle(valid_locations)
                    placed = 0
                    while sk_items and valid_locations:
                        item = sk_items.pop(0)
                        loc = valid_locations.pop(0)
                        loc.place_locked_item(item)
                        placed += 1
                    if placed:
                        print(f"[__init__.py] Placed Skeleton Key in a tier-0 location")
                    if sk_items:
                        self.multiworld.itempool.extend(sk_items)

        # ── Lanayru Caves Keys (separate setting) — skip when key_rings/skeleton_key active
        lanayru_caves_mode = self.options.lanayru_caves_keys.current_key
        # key_rings and skeleton_key modes override lanayru_caves_keys
        if small_key_mode in ("key_rings", "skeleton_key"):
            lanayru_caves_mode = "removed"  # already handled above, skip here
        
        # ── Boss Keys (logic-aware placement) ─────────────────────────
        if boss_key_mode not in ("anywhere", "removed"):
            from Fill import sweep_from_pool
            from BaseClasses import CollectionState

            boss_key_items: dict[str, list] = {}
            for dungeon, info in self.DUNGEON_ITEM_NAMES.items():
                items = _collect_items_from_pool(info["boss_keys"])
                if items:
                    boss_key_items[dungeon] = items
            
            total_bk = sum(len(v) for v in boss_key_items.values())
            print(f"[__init__.py] pre_fill: Placing {total_bk} boss keys with mode={boss_key_mode}")

            # Sweep with the FULL item pool to find the maximum reachability.
            # This tells us which dungeon locations are reachable if all items
            # are placed optimally.
            pool_list = list(self.multiworld.itempool)
            max_state = sweep_from_pool(
                CollectionState(self.multiworld),
                pool_list
            )

            reachable_set = max_state.reachable_regions.get(self.player, set())
            all_regions = list(self.multiworld.regions.region_cache.get(self.player, {}).values())
            print(f"[__init__.py] sweep_from_pool: {len(reachable_set)}/{len(all_regions)} regions reachable")

            for dungeon, items in boss_key_items.items():
                if not items:
                    continue
                valid_locations = _get_valid_locations_for_mode(boss_key_mode, dungeon)
                # Exclude boss-locked locations (Defeat Boss + dungeon reward)
                boss_locked = set(DUNGEON_END_LOCATIONS.get(dungeon, []))
                boss_locked.add(f"{dungeon} - Defeat Boss")
                before = len(valid_locations)
                valid_locations = [loc for loc in valid_locations
                                   if loc.name not in boss_locked]
                excluded = before - len(valid_locations)
                if excluded:
                    print(f"[__init__.py] Excluded {excluded} boss-locked location(s) "
                          f"from {dungeon} boss key placement")

                if not valid_locations:
                    print(f"[__init__.py] WARNING: No valid locations for boss_keys "
                          f"in {dungeon}. Adding to general pool.")
                    self.multiworld.itempool.extend(items)
                    continue

                # Prefer locations reachable with maximum exploration
                reachable = [loc for loc in valid_locations
                             if loc.can_reach(max_state)]
                self.random.shuffle(reachable)
                
                if reachable:
                    loc = reachable[0]
                    loc.place_locked_item(items.pop(0))
                    print(f"[__init__.py] Placed 1 boss_keys in {dungeon} "
                          f"(reachable: {loc.name})")
                else:
                    # Fallback: place in any valid location (best effort)
                    self.random.shuffle(valid_locations)
                    loc = valid_locations[0]
                    loc.place_locked_item(items.pop(0))
                    print(f"[__init__.py] Placed 1 boss_keys in {dungeon} "
                          f"(fallback, no reachable location found: {loc.name})")
                
                if items:
                    self.multiworld.itempool.extend(items)
        
        # ── Dungeon Maps ─────────────────────────────────────────────────
        if map_mode not in ("anywhere",):
            map_items: dict[str, list] = {}
            for dungeon, info in self.DUNGEON_ITEM_NAMES.items():
                items = _collect_items_from_pool(info["maps"])
                if items:
                    map_items[dungeon] = items
            
            total_maps = sum(len(v) for v in map_items.values())
            if total_maps > 0:
                print(f"[__init__.py] pre_fill: Placing {total_maps} maps with mode={map_mode}")
                _place_restricted_items("maps", map_mode, map_items)
        
        # ── Lanayru Caves Keys (separate setting) ───────────────────────
        # Note: lanayru_caves_mode was set above (overridden to "removed" for key_rings/skeleton_key)
        if lanayru_caves_mode not in ("anywhere", "removed"):
            lc_items = _collect_items_from_pool(["Lanayru Caves Small Key"])
            if lc_items:
                print(f"[__init__.py] pre_fill: Placing {len(lc_items)} Lanayru Caves keys with mode={lanayru_caves_mode}")
                if lanayru_caves_mode == "vanilla":
                    # Restrict to Lanayru Caves locations
                    valid_locs = [
                        loc for loc in self.multiworld.get_locations(self.player)
                        if loc.address is not None
                        and loc.item is None
                        and not self._is_user_excluded(loc)
                        and LOCATION_TABLE.get(loc.name) is not None
                        and LOCATION_TABLE[loc.name].region == "Lanayru Caves"
                    ]
                elif lanayru_caves_mode == "overworld":
                    all_dungeon_locs = self._get_all_dungeon_location_set()
                    valid_locs = [
                        loc for loc in self.multiworld.get_locations(self.player)
                        if loc.address is not None
                        and loc.item is None
                        and not self._is_user_excluded(loc)
                        and loc.name not in all_dungeon_locs
                    ]
                else:
                    valid_locs = []
                
                if valid_locs:
                    self.random.shuffle(valid_locs)
                    placed = 0
                    while lc_items and valid_locs:
                        item = lc_items.pop(0)
                        loc = valid_locs.pop(0)
                        loc.place_locked_item(item)
                        placed += 1
                    if placed:
                        print(f"[__init__.py] Placed {placed} Lanayru Caves keys")
                
                if lc_items:
                    self.multiworld.itempool.extend(lc_items)
        
        # ── Triforce Shuffle Fallback ────────────────────────────────────
        # Only applies if triforces weren't placed at dungeon ends above.
        # Handle vanilla/sky_keep modes for any triforces still in the pool.
        triforce_mode = self.options.triforce_shuffle.current_key
        if triforce_mode not in ("anywhere",):
            triforce_items = _collect_items_from_pool([
                "Triforce of Courage",
                "Triforce of Power",
                "Triforce of Wisdom"
            ])
            if triforce_items:
                print(f"[__init__.py] pre_fill: Triforce Shuffle fallback - placing {len(triforce_items)} remaining Triforce pieces with mode={triforce_mode}")
                
                if triforce_mode == "vanilla":
                    # Restrict to the 3 vanilla Sky Keep locations
                    vanilla_triforce_locs = [
                        "Sky Keep - Sacred Power of Din",
                        "Sky Keep - Sacred Power of Nayru",
                        "Sky Keep - Sacred Power of Farore"
                    ]
                    valid_locs = [
                        loc for loc in self.multiworld.get_locations(self.player)
                        if loc.address is not None
                        and loc.item is None
                        and not self._is_user_excluded(loc)
                        and loc.name in vanilla_triforce_locs
                    ]
                elif triforce_mode == "sky_keep":
                    # Restrict to any Sky Keep location
                    valid_locs = [
                        loc for loc in self.multiworld.get_locations(self.player)
                        if loc.address is not None
                        and loc.item is None
                        and not self._is_user_excluded(loc)
                        and LOCATION_TABLE.get(loc.name) is not None
                        and LOCATION_TABLE[loc.name].region == "Sky Keep"
                    ]
                else:
                    valid_locs = []
                
                if valid_locs:
                    self.random.shuffle(valid_locs)
                    placed = 0
                    while triforce_items and valid_locs:
                        item = triforce_items.pop(0)
                        loc = valid_locs.pop(0)
                        loc.place_locked_item(item)
                        placed += 1
                    if placed:
                        print(f"[__init__.py] Placed {placed} Triforce pieces at {triforce_mode} locations")
                
                if triforce_items:
                    print(f"[__init__.py] {len(triforce_items)} Triforce pieces could not be placed, adding to general pool")
                    self.multiworld.itempool.extend(triforce_items)
        
        print(f"[__init__.py] pre_fill complete")

    def set_rules(self) -> None:
        """
        Set access rules for regions and locations.
        
        If full logic was built by logic_converter (in create_regions), rules
        are already set on entrances, events, and locations. We only need to
        set the completion condition here.
        
        Falls back to basic Rules.py rules if full logic wasn't available.
        """
        if getattr(self, '_using_full_logic', False):
            # Full logic already applied by logic_converter in create_regions.
            # Just set the completion condition.
            set_completion_condition(self)
        else:
            # Fallback: use basic rules from Rules.py
            set_rules(self)
        
        manually_excluded = getattr(self, '_sshd_excluded_locations', set())
        if manually_excluded:
            excluded_count = 0
            for region in self.multiworld.regions:
                if region.player != self.player:
                    continue
                for location in region.locations:
                    if location.name in manually_excluded:
                        location.progress_type = LocationProgressType.EXCLUDED
                        excluded_count += 1

            if excluded_count:
                print(f"[__init__.py] Applied manual excluded-location restrictions: "
                      f"{excluded_count} locations - filler/trap only")

        # ── Beedle's Airshop item restrictions ──────────────────────────────
        # When beedle_shop_shuffle is "junk_only", restrict those locations to
        # this player's own filler/junk items (a game-design choice, not a
        # technical limitation). "randomized" now allows any item, including
        # other players' items — purchase detection reads the flag through
        # the game's own FlagMgr code (request_flag_operation/AP_FLAG_REQUEST),
        # so cross-world items are detected correctly.
        beedle_shop_val = self.options.beedle_shop_shuffle.value  # 0=vanilla, 1=junk_only, 2=randomized
        if beedle_shop_val != 0:  # Not vanilla — Beedle locations exist
            beedle_count = 0
            for region in self.multiworld.regions:
                if region.player != self.player:
                    continue
                for location in region.locations:
                    loc_data = LOCATION_TABLE.get(location.name)
                    if loc_data and "Beedle's Airshop" in loc_data.types:
                        if beedle_shop_val == 1:  # junk_only
                            # Only allow filler/junk items — no progression or useful
                            location.progress_type = LocationProgressType.EXCLUDED
                        
                        beedle_count += 1
            
            mode_name = "junk_only" if beedle_shop_val == 1 else "randomized"
            if beedle_count:
                print(f"[__init__.py] Applied Beedle restrictions ({mode_name}): "
                      f"{beedle_count} locations"
                      + (" — junk/filler only" if beedle_shop_val == 1 else " — any item allowed"))
        
        # ── Bug/Material chest restriction ──────────────────────────────────
        # Bugs and materials crash the game when placed in chests.
        # Restrict them to non-chest locations only (freestanding, closets,
        # other players' games, etc.).
        chest_restricted_count = 0
        for region in self.multiworld.regions:
            if region.player != self.player:
                continue
            for location in region.locations:
                loc_data = LOCATION_TABLE.get(location.name)
                if not loc_data:
                    continue
                if "Chests" in loc_data.types or "Goddess Chests" in loc_data.types:
                    # Combine with any existing item_rule
                    existing_rule = location.item_rule
                    location.item_rule = lambda item, _er=existing_rule, _unsafe=self.CHEST_UNSAFE_ITEMS: (
                        _er(item) and item.name not in _unsafe
                    )
                    chest_restricted_count += 1
        if chest_restricted_count:
            print(f"[__init__.py] Applied bug/material chest restrictions: "
                  f"{chest_restricted_count} chest locations blocked")
    
    def post_fill(self) -> None:
        """
        Run after the fill to diagnose any accessibility issues.
        
        Simulates a full sphere sweep across the multiworld and reports
        which advancement locations are truly stuck (unreachable even after
        collecting everything reachable). The sweep does NOT short-circuit
        when the game becomes beatable — it continues to completion so we
        get an accurate picture of unreachable locations.
        
        Only the first SSHD player runs this (to avoid duplicate output
        when multiple SSHD players exist in the same multiworld).
        """
        from BaseClasses import CollectionState
        
        # Only run once: skip if another SSHD player already ran this check
        sshd_players = [
            p for p in self.multiworld.player_ids
            if hasattr(self.multiworld.worlds[p], '_sshd_post_fill_done')
        ]
        if sshd_players:
            return
        self._sshd_post_fill_done = True
        
        try:
            state = CollectionState(self.multiworld)
            advancement_locs = [
                loc for loc in self.multiworld.get_locations()
                if loc.advancement
            ]
            
            remaining = list(advancement_locs)
            iteration = 0
            beatable = False
            beatable_at_sphere = -1
            
            # Full sweep — do NOT break early on beatability
            while remaining:
                sphere = [loc for loc in remaining if loc.can_reach(state)]
                if not sphere:
                    break
                for loc in sphere:
                    remaining.remove(loc)
                    if loc.item:
                        state.collect(loc.item, True, loc)
                iteration += 1
                if not beatable and self.multiworld.has_beaten_game(state):
                    beatable = True
                    beatable_at_sphere = iteration
            
            if remaining:
                # Report stuck locations for debugging
                print(f"[SSHD-DIAG] Post-fill check: {len(remaining)} advancement locations unreachable "
                      f"(of {len(advancement_locs)} total, {iteration} spheres, "
                      f"game {'beatable at sphere ' + str(beatable_at_sphere) if beatable else 'NOT beatable'})")
                for loc in remaining[:30]:
                    region_name = loc.parent_region.name if loc.parent_region else "None"
                    item_name = loc.item.name if loc.item else "None"
                    print(f"  STUCK: {loc.name} (region={region_name}, item={item_name})")
                
                # Also check which regions are unreachable
                unreachable_regions = set()
                for loc in remaining:
                    if loc.parent_region and not loc.parent_region.can_reach(state):
                        unreachable_regions.add(loc.parent_region.name)
                if unreachable_regions:
                    print(f"[SSHD-DIAG] Unreachable regions ({len(unreachable_regions)}):")
                    for rn in sorted(unreachable_regions)[:20]:
                        print(f"  UNREACHABLE REGION: {rn}")
                
                if not beatable:
                    # Check what's missing for completion
                    resolved = getattr(self, '_sshd_resolved_settings', {})
                    print(f"[SSHD-DIAG] Game NOT beatable at end of sweep")
                    print(f"  Progressive Swords collected: {state.count('Progressive Sword', self.player)}")
                    print(f"  got_sword_requirement: {resolved.get('got_sword_requirement', 'unknown')}")
                    print(f"  required_dungeons: {resolved.get('required_dungeons', 'unknown')}")
                    boss_keys = ['Skyview Temple Boss Key', 'Earth Temple Boss Key',
                                'Lanayru Mining Facility Boss Key', 'Ancient Cistern Boss Key',
                                'Sandship Boss Key', 'Fire Sanctuary Boss Key']
                    for bk in boss_keys:
                        print(f"  {bk}: {'YES' if state.has(bk, self.player) else 'no'}")
                    print(f"  Has Game Beatable: {'YES' if state.has('Game Beatable', self.player) else 'no'}")
            else:
                status = f"beatable at sphere {beatable_at_sphere}" if beatable else "all locations reachable but game not beaten"
                print(f"[SSHD-DIAG] Post-fill check OK: all {len(advancement_locs)} advancement locations "
                      f"reachable in {iteration} spheres, game {status}")
        except Exception as e:
            print(f"[SSHD-DIAG] Post-fill diagnostic failed: {e}")
            import traceback
            traceback.print_exc()

        # Initialize threading event for synchronizing generate_output() with modify_multidata().
        # AP runs generate_output() and write_multidata() (which calls fill_slot_data + modify_multidata)
        # concurrently in the same thread pool. modify_multidata() must wait for generate_output()
        # to finish before it can read self._goddess_chest_data.
        import threading
        self._goddess_chest_event = threading.Event()

    def _get_entrance_start_spawn_connection(self) -> Any:
        """
        Return the arrival connection string for the shuffled starting spawn, or
        None when the starting spawn was not randomized.

        The Spawn entrance is the start exit. The shuffle sets its replaces to the
        original entrance whose spawn the player lands on, which is the arrival.
        """
        world = getattr(self, "_sshd_world_cache", None)
        if world is None:
            return None
        for area in world.areas.values():
            for entrance in area.exits:
                if not (entrance.shuffled and entrance.type == "Spawn"):
                    continue
                # After the shuffle, replaces is the original entrance whose spawn the player
                # lands on. This is the same arrival rule the tracker uses for every transition.
                if entrance.replaces is not None:
                    return entrance.replaces.original_name
                print("[__init__.py] Starting spawn is shuffled but has no replaces entrance")
                return None
        return None

    def _build_entrance_lookups(self) -> tuple[dict, dict]:
        """
        Vanilla entrance topology for the client's discovery tracking:
          "stage:room:index"            (physical exit)  -> connection string
          "stage:room:entrance"         (physical spawn) -> connection string
        Layer is left out of the spawn key: the game reports a different layer for some
        arrivals, and no spawn is ambiguous without it.
        This describes where exits and spawns are, not where they lead after the
        shuffle, so it is not spoiler data.
        """
        exits: dict[str, str] = {}
        spawns: dict[str, str] = {}
        world = getattr(self, "_sshd_world_cache", None)
        if world is None:
            return exits, spawns

        def as_list(value):
            return value if isinstance(value, list) else []

        for area in world.areas.values():
            for entrance in area.exits:
                name = entrance.original_name
                for info in as_list(getattr(entrance, "exit_infos", None)) + as_list(
                    getattr(entrance, "secondary_exit_infos", None)
                ):
                    exits[f"{info['stage']}:{info['room']}:{info['index']}"] = name
                for info in as_list(getattr(entrance, "spawn_info", None)) + as_list(
                    getattr(entrance, "secondary_spawn_info", None)
                ):
                    spawns[f"{info['stage']}:{info['room']}:{info['entrance']}"] = name
        return exits, spawns

    def fill_slot_data(self) -> dict[str, Any]:
        """Generate slot data for the client."""
        slot_data = {
            "world_version": WORLD_VERSION,
            "rando_version": RANDO_VERSION,
            "seed": self.multiworld.seed,
        }
        
        # Add all player options for client validation
        for field in fields(self.options):
            option_name = field.name
            option_value = getattr(self.options, field.name)
            slot_data[f"option_{option_name}"] = option_value.value
        
        # Server-owner setting from host.yaml (not a player option), so the client can check it
        slot_data["option_allow_kill_other_players"] = _host_setting_enabled("sshd_options", "allow_kill_other_players")

        # Build location-to-item mapping for the client
        # This maps Archipelago item codes to SSHD location codes
        location_to_item_map = {}
        for location in self.multiworld.get_locations(self.player):
            if location.address is not None and location.item:
                # Map: location_code -> {item_id, player} so the client can
                # distinguish items destined for this player vs other players.
                location_to_item_map[location.address] = {
                    "item_id": location.item.code,
                    "player": location.item.player,
                }
        
        slot_data["location_to_item_map"] = location_to_item_map

        # Starting spawn arrival (connection string) for the tracker. The client
        # publishes it to DataStorage on connect. The lookups below are the vanilla
        # topology (where exits and spawns are, not where they lead after shuffle),
        # so they are not spoiler data. The shuffle itself is learned by discovery.
        slot_data["entrance_start_spawn"] = self._get_entrance_start_spawn_connection()
        exit_lookup, spawn_lookup = self._build_entrance_lookups()
        slot_data["entrance_exit_lookup"] = exit_lookup
        slot_data["entrance_spawn_lookup"] = spawn_lookup

        # Goddess cube location -> story flag mapping (decoupled cubes only).
        # The client polls these story flags to detect cube strikes as location checks.
        if self._goddess_cubes_decoupled():
            from .Locations import GODDESS_CUBE_STORY_FLAGS
            goddess_cube_story_flags = {}
            for location in self.multiworld.get_locations(self.player):
                cube_flag = GODDESS_CUBE_STORY_FLAGS.get(location.name)
                if cube_flag is not None and location.address is not None:
                    goddess_cube_story_flags[str(location.address)] = cube_flag
            slot_data["goddess_cube_story_flags"] = goddess_cube_story_flags
        
        # Build custom flag mapping for ALL locations
        # This happens during slot_data generation (before generate_output)
        # so the client gets the mapping immediately on connect
        # Cache it so we can reuse the same mapping when injecting into sshd-rando
        print("[__init__.py] Building custom flag mapping for slot_data...")
        self._custom_flag_mapping = self._build_custom_flag_mapping()
        
        slot_data["custom_flag_to_location"] = self._custom_flag_mapping
        # Grass blade flags (16-bit): flag -> location code, and location code -> blade number.
        slot_data["blade_flag_to_location"] = dict(getattr(self, "_blade_flag_to_location", {}))
        slot_data["blade_index_by_location"] = dict(getattr(self, "_blade_index_by_location", {}))
        print(f"[__init__.py] Added {len(self._custom_flag_mapping)} custom flag -> location mappings to slot_data")
        
        # Build reverse mapping: location -> custom_flag for item giving
        # This lets the client set custom flags to trigger vanilla item pickups
        location_to_custom_flag = {loc_code: flag for flag, loc_code in self._custom_flag_mapping.items()}
        slot_data["location_to_custom_flag"] = location_to_custom_flag

        # Fi notes: one free custom flag per progression/useful location in this
        # world. Hinting one of these locations sets its flag, which lives in the
        # save file, so the notes are per save. See _build_note_flags().
        slot_data["note_flags"] = self._build_note_flags()
        print(f"[__init__.py] Added {len(slot_data['note_flags'])} Fi note flags to slot_data")
        
        # Build AP item info for cross-world items (item 216 locations)
        # Maps custom_flag_id -> {"item": item_name, "player": player_name}
        # This lets the client tell the game what item name and player name to display
        #
        # Beedle's Airshop locations are identified in-game by their vanilla
        # sold_out_storyflag rather than a normal AP custom_flag (they never
        # get one - see the shop-restrictions comment above), so they get a
        # separate flag_id namespace here: bit 15 set, storyflag in the low
        # bits. Real custom_flag_ids only ever use bits 0-10 (bit 10 = extended
        # group, used by pots), so this can
        # never collide. shop.rs's handle_shop_traps() writes
        # LAST_AP_ITEM_FLAG_ID with the same 0x8000 | storyflag encoding at
        # purchase time.
        BEEDLE_SOLD_OUT_STORYFLAGS = {
            "Beedle's Airshop - 300 Rupee Item": 942,
            "Beedle's Airshop - 600 Rupee Item": 943,
            "Beedle's Airshop - 1200 Rupee Item": 944,
            "Beedle's Airshop - 800 Rupee Item": 814,
            "Beedle's Airshop - 1600 Rupee Item": 813,
            "Beedle's Airshop - First 100 Rupee Item": 937,
            "Beedle's Airshop - Second 100 Rupee Item": 938,
            "Beedle's Airshop - Third 100 Rupee Item": 939,
            "Beedle's Airshop - 50 Rupee Item": 940,
            "Beedle's Airshop - 1000 Rupee Item": 941,
        }
        ap_item_info = {}
        for location in self.multiworld.get_locations(self.player):
            if location.address is not None and location.item:
                # Check if this is a cross-world item (not for this player or not in our item table)
                from .Items import ITEM_TABLE
                is_own_item = (location.item.name in ITEM_TABLE and location.item.player == self.player)
                if not is_own_item:
                    # Find the flag_id for this location: a custom_flag_id for
                    # ordinary locations, or the namespaced storyflag encoding
                    # for Beedle's Airshop locations.
                    loc_code = location.address
                    flag_id = None
                    # NOTE: Beedle must be checked FIRST. _build_custom_flag_mapping()
                    # assigns a custom flag to ALL locations (Beedle included), so
                    # testing location_to_custom_flag first always matched and the
                    # 0x8000|storyflag branch was unreachable -- the game (shop.rs
                    # handle_shop_traps) looks Beedle items up by 0x8000|storyflag,
                    # so they never found their entry.
                    if location.name in BEEDLE_SOLD_OUT_STORYFLAGS:
                        flag_id = 0x8000 | BEEDLE_SOLD_OUT_STORYFLAGS[location.name]
                    elif loc_code in location_to_custom_flag:
                        flag_id = location_to_custom_flag[loc_code]
                    if flag_id is not None:
                        player_name = self.multiworld.get_player_name(location.item.player)
                        ap_item_info[flag_id] = {
                            "item": location.item.name,
                            "player": player_name,
                        }
        
        # Grass blades (blade mode): compact name lists. Each blade gets an index pair
        # [item_index, player_index] into the unique item and player name lists. The game
        # copies the names for the blade being picked up into one reserved name slot.
        # Blade number n is the same n the blade flags were assigned from.
        blade_index_by_location = getattr(self, "_blade_index_by_location", {})
        slot_data["blade_item_names"] = []
        slot_data["blade_player_names"] = []
        slot_data["blade_name_indexes"] = []
        slot_data["blade_game_item_ids"] = []
        if blade_index_by_location:
            if len(blade_index_by_location) > 16384:
                raise OptionError(
                    f"SSHD: {len(blade_index_by_location)} blade locations, the name index holds 16384."
                )
            by_address = {
                loc.address: loc for loc in self.multiworld.get_locations(self.player)
                if loc.address is not None
            }
            item_idx, player_idx = {}, {}
            pairs = []
            # The game's blade-name table holds this many unique item names and
            # player names (see ApBladeNames in ipc.rs / ap-ipc). Blades past the
            # limit get index 0xFFFF, which the game shows with the default name.
            BLADE_ITEM_NAME_TABLE_MAX = 1024
            BLADE_PLAYER_NAME_TABLE_MAX = 64
            blade_name_overflow = 0
            # Parallel to pairs: the game item ID each blade spawns when it is this
            # player's own item. Other players' items (and missing locations) use 0,
            # which the game treats as the Archipelago Item (216) placeholder.
            game_ids = []
            for loc_code, n in sorted(blade_index_by_location.items(), key=lambda kv: kv[1]):
                loc = by_address.get(loc_code)
                if loc is None or not loc.item:
                    pairs.append([0xFFFF, 0xFFFF])
                    game_ids.append(0)
                    continue
                pname = self.multiworld.get_player_name(loc.item.player)
                item_slot = item_idx.get(loc.item.name)
                if item_slot is None:
                    if len(item_idx) < BLADE_ITEM_NAME_TABLE_MAX:
                        item_slot = len(item_idx)
                        item_idx[loc.item.name] = item_slot
                    else:
                        item_slot = 0xFFFF
                        blade_name_overflow += 1
                player_slot = player_idx.get(pname)
                if player_slot is None:
                    if len(player_idx) < BLADE_PLAYER_NAME_TABLE_MAX:
                        player_slot = len(player_idx)
                        player_idx[pname] = player_slot
                    else:
                        player_slot = 0xFFFF
                        blade_name_overflow += 1
                pairs.append([item_slot, player_slot])
                if loc.item.player == self.player and loc.item.name in ITEM_TABLE:
                    game_ids.append(ITEM_TABLE[loc.item.name].original_id)
                else:
                    game_ids.append(0)
            if blade_name_overflow:
                print(f"[__init__.py] Blade names: {blade_name_overflow} name slot(s) past the table limit use the default name")
            slot_data["blade_item_names"] = list(item_idx.keys())
            slot_data["blade_player_names"] = list(player_idx.keys())
            slot_data["blade_name_indexes"] = pairs
            slot_data["blade_game_item_ids"] = game_ids

        slot_data["ap_item_info"] = ap_item_info

        # Item hint pools: seeded samples of progression/useful locations from the
        # whole multiworld (every game), one list each for gossip stones and Fi.
        # Sizes come from the item hint options. See _build_hint_pools().
        pools = self._build_hint_pools()
        slot_data["hint_pool_gossip"] = pools["gossip"]
        slot_data["hint_pool_fi"] = pools["fi"]
        # Gossip stones the player switched off, as indices into GOSSIP_STONE_ORDER.
        # The client never gives those stones a hint.
        slot_data["excluded_gossip_stones"] = [
            self.GOSSIP_STONE_ORDER.index(name)
            for name in sorted(self.options.excluded_hint_locations.value)
            if name in self.GOSSIP_STONE_ORDER
        ]
        print(f"[__init__.py] Added {len(pools['gossip'])} gossip and {len(pools['fi'])} Fi hint pool entries to slot_data")
        print(f"[__init__.py] Added {len(ap_item_info)} AP item info entries to slot_data")
        
        return slot_data

    # Gossip stone location names in stone-index order. The index is the stone's
    # param1 in data/patches/eventpatches.yaml ("Gossip Hint Stone N"), which the
    # client sends when a stone is read. Index 17 is Central Skyloft (flow in
    # 124-Town6, entered from start node 50).
    GOSSIP_STONE_ORDER = (
        "Upper Eldin Cave - West Gossip Stone Treasure",
        "Lower Eldin Cave - East Gossip Stone Treasure",
        "Volcano Summit - Gossip Stone Treasure between Small Thirsty Frogs",
        "Bamboo Island Interior - Gossip Stone Treasure behind Bamboo Pole",
        "Inside the Thunderhead - Gossip Stone Treasure near Bug Heaven",
        "Sealed Grounds - Gossip Stone Treasure Behind the Temple",
        "Eldin Volcano - Gossip Stone Treasure on Cliff West of Temple",
        "Deep Woods - Gossip Stone Treasure before Temple",
        "Thrill Digger Cave - Gossip Stone Treasure near Tubert the Thrill Digger Operator",
        "Lanayru Caves - Gossip Stone Treasure in Center",
        "Temple of Time - Gossip Stone Treasure near Robot",
        "Volcano Summit - Gossip Stone Treasure on Cliff near Waterfall",
        "Lumpy Pumpkin - Gossip Stone Treasure near Back Door",
        "Floria Waterfall - Gossip Stone Treasure near Bird Statue",
        "Lanayru Caves - Gossip Stone Treasure towards Lanayru Gorge",
        "Volcanic Island - Gossip Stone Treasure inside Island",
        "Shipyard - Gossip Stone Treasure after First Minecart Track",
        "Central Skyloft - Gossip Stone Treasure on Waterfall Island",
    )

    def _build_note_flags(self) -> list[dict]:
        """Assign a free custom flag to each progression/useful location in this world.

        Only flags the APWorld and the patcher don't use are free. Group 0 and
        group 1 flags are both candidates, skipping the Bird Statue reserve (0-31),
        flag number 0 ("no flag") and 127, and any flag already in the mapping.
        Each entry is {"flag_id", "location_id", "location", "item", "receiver"}.
        """
        used = set(self._custom_flag_mapping.keys()) | set(range(32))

        candidates: list[int] = []
        for flag in range(32, 1024):              # group 0 (bit 10 clear)
            if (flag & 0x7F) not in (0, 0x7F) and flag not in used:
                candidates.append(flag)
        for selector in range(4):                 # group 1 (bit 10 set)
            for space in (0, 1):                  # bit 9: scene space or dungeon space
                for number in range(1, 127):
                    flag = 0x400 | (selector << 7) | (space << 9) | number
                    if flag not in used:
                        candidates.append(flag)

        locations = sorted(
            (
                loc for loc in self.multiworld.get_locations(self.player)
                if loc.address is not None and loc.item is not None
                and (loc.item.classification & (IC.progression | IC.useful))
            ),
            key=lambda loc: loc.name,
        )
        if len(locations) > len(candidates):
            print(f"[__init__.py] WARNING: {len(locations)} note locations but only "
                  f"{len(candidates)} free custom flags; the extra notes won't be recorded.")
            locations = locations[:len(candidates)]

        return [
            {
                "flag_id": flag,
                "location_id": loc.address,
                "location": loc.name,
                "item": loc.item.name,
                "receiver": self.multiworld.get_player_name(loc.item.player),
            }
            for flag, loc in zip(candidates, locations)
        ]

    def _hint_split(self) -> tuple[int, int]:
        """Return (gossip stone hints, Fi hints) for this player.

        The total is the Item Hints option. When both sources are on, the hints
        are split evenly, with gossip stones taking the extra one on an odd count.
        With one source on, it gets them all. With both off, there are none.
        """
        total = int(self.options.item_hints.value)
        gossip_on = bool(self.options.item_hints_on_gossip_stones.value)
        fi_on = bool(self.options.item_hints_on_fi.value)
        if total <= 0 or not (gossip_on or fi_on):
            return 0, 0
        if gossip_on and fi_on:
            return (total + 1) // 2, total // 2
        return (total, 0) if gossip_on else (0, total)

    def _build_hint_pools(self) -> dict[str, list[dict[str, str]]]:
        """Return seeded samples of hintable locations for gossip stones and Fi.

        A location qualifies when its item is progression or useful, and the
        location is a real check (it has an address). Each entry is
        {"player": <slot name>, "player_id": ..., "location": ..., "location_id": ...},
        so the client can hint a location in any game. Gossip and Fi entries come
        from one sample, so no location is in both lists. The sample is seeded from
        the multiworld seed and this player's slot, so the same seed always gives
        the same pools.
        """
        import random

        gossip_n, fi_n = self._hint_split()
        if gossip_n + fi_n == 0:
            return {"gossip": [], "fi": []}

        # The server only accepts a hint for an item sent to us or a location in our
        # own world. So candidates are limited to those; anything else is refused.
        candidates = []
        for location in self.multiworld.get_locations():
            item = location.item
            if location.address is None or item is None:
                continue
            if location.player != self.player and item.player != self.player:
                continue
            if not (item.classification & (IC.progression | IC.useful)):
                continue
            candidates.append((location.player, location.name))
        candidates.sort()

        rng = random.Random(f"{self.multiworld.seed}-hint-pool-{self.player}")
        # Gossip hints come first, then Fi from the rest, so no location is in both.
        gossip_sample = rng.sample(candidates, min(gossip_n, len(candidates)))
        chosen = set(gossip_sample)
        fi_pool = [c for c in candidates if c not in chosen]
        fi_sample = rng.sample(fi_pool, min(fi_n, len(fi_pool)))
        sample = gossip_sample + fi_sample
        # Names are for display; the IDs are what the client hints with (player slot
        # number and location address).
        entries = [
            {
                "player": self.multiworld.get_player_name(player),
                "player_id": player,
                "location": name,
                "location_id": self.multiworld.get_location(name, player).address,
            }
            for player, name in sample
        ]
        return {"gossip": entries[:len(gossip_sample)], "fi": entries[len(gossip_sample):]}

    def modify_multidata(self, multidata: "MultiData") -> None:
        """Inject goddess chest scene flags computed in generate_output() into slot_data.

        generate_output() and write_multidata() (which calls fill_slot_data then modify_multidata)
        run concurrently in AP's thread pool. We use a threading.Event (initialized in pre_fill()
        before the thread pool starts) to synchronize: modify_multidata() waits until
        generate_output() signals that self._goddess_chest_data is ready.
        """
        from NetUtils import MultiData  # noqa: F401 (import for type only at runtime)
        # Wait for generate_output() to complete its goddess chest data computation.
        event = getattr(self, '_goddess_chest_event', None)
        if event is not None:
            if not event.wait(timeout=120):
                print("[__init__.py] [modify_multidata] WARNING: Timed out after 120s waiting for generate_output!")
        if hasattr(self, '_goddess_chest_data') and self._goddess_chest_data:
            slot_data = multidata["slot_data"].get(self.player)
            if slot_data is not None:
                if not isinstance(slot_data, dict):
                    slot_data = dict(slot_data)
                    multidata["slot_data"][self.player] = slot_data
                slot_data["goddess_chest_scene_flags"] = self._goddess_chest_data
                print(f"[__init__.py] [modify_multidata] Injected {len(self._goddess_chest_data)} goddess chest scene flag mappings into slot_data")

        goal_requirement_data = getattr(self, '_goal_requirement_data', None)
        if goal_requirement_data:
            slot_data = multidata["slot_data"].get(self.player)
            if slot_data is not None:
                if not isinstance(slot_data, dict):
                    slot_data = dict(slot_data)
                    multidata["slot_data"][self.player] = slot_data
                slot_data.update(goal_requirement_data)
                print("[__init__.py] [modify_multidata] Injected goal requirement payload into slot_data")

    def generate_output(self, output_directory: str) -> None:
        """
        Generate the .apsshd patch file.
        
        This integrates with sshd-rando to create romfs/exefs mod files.
        """
        import tempfile
        from shutil import rmtree, copytree
        
        # Create temporary directory for patch generation
        temp_dir = Path(tempfile.mkdtemp(prefix="sshd_ap_"))
        
        try:
            # Collect randomization data for JSON
            patch_data = {
                "seed": self.multiworld.seed,
                "player_name": self.player_name,
                "player_id": self.player,
                "locations": {},
                "items": {},
                "options": {},
            }
            
            # Map Archipelago locations to SSHD items
            for location in self.multiworld.get_locations(self.player):
                if location.address is not None and location.item:
                    # Get the SSHD item name from the Archipelago item
                    ap_item_name = location.item.name
                    
                    # Map to sshd-rando location/item names
                    patch_data["locations"][location.name] = {
                        "item": ap_item_name,
                        "player": location.item.player,
                        "is_local": location.item.player == self.player,
                    }
            
            # Store all items we need to be able to give
            for item_name, item_data in ITEM_TABLE.items():
                patch_data["items"][item_name] = {
                    "code": item_data.code,
                    "classification": item_data.classification.name,
                    "original_id": item_data.original_id,
                }
            
            # Add options
            for field in fields(self.options):
                option_name = field.name
                option_value = getattr(self.options, field.name)
                patch_data["options"][option_name] = option_value.value

            # Cache goal-requirement data for the client.
            from collections import Counter

            progression_item_counts: Counter[str] = Counter()
            for location in self.multiworld.get_locations(self.player):
                if location.item and location.item.player == self.player and location.item.classification == IC.progression:
                    progression_item_counts[location.item.name] += 1

            for item in self.multiworld.precollected_items.get(self.player, []):
                if item.classification == IC.progression:
                    progression_item_counts[item.name] += 1

            self._goal_requirement_data = {
                "option_require_triforce_pieces": self.options.require_triforce_pieces.value,
                "option_required_triforce_pieces": self.options.required_triforce_pieces.value,
                "option_dungeon_goal_requirement": self.options.dungeon_goal_requirement.value,
                "option_required_dungeon_count": self.options.required_dungeon_count.value,
                "option_dungeon_goal_count": self.options.dungeon_goal_count.value,
                "option_require_greg": self.options.require_greg.value,
                "option_require_tim": self.options.require_tim.value,
                "option_require_all_progression_items": self.options.require_all_progression_items.value,
                "goal_dungeon_location_codes": [
                    location.code
                    for location in LOCATION_TABLE.values()
                    if "Defeat Boss" in location.types
                ],
                "goal_progression_item_counts": dict(progression_item_counts),
            }
            
            # Try to generate sshd-rando patches if available
            romfs_path = None
            exefs_path = None
            
            # Determine if the user explicitly provided a valid extract path.
            # If so, we MUST generate complete patches — silent fallback to
            # lightweight (patcher_data.json only) is not acceptable.
            user_extract_path = self.options.extract_path.value
            has_valid_extract = False
            if user_extract_path:
                try:
                    _ep = Path(user_extract_path)
                    if (_ep / "romfs").exists() and (_ep / "exefs").exists():
                        has_valid_extract = True
                        print(f"[__init__.py] Valid extract path detected: {user_extract_path}")
                    else:
                        print(f"[__init__.py] WARNING: extract_path is set but romfs/exefs not found at: {user_extract_path}")
                except (OSError, ValueError) as e:
                    # extract_path was unusable as a filesystem path (too long,
                    # contains characters the OS rejects, etc). Treat it the same
                    # as "not provided" so generation still succeeds with a
                    # skeleton (patcher_data-only) patch instead of crashing.
                    _preview = user_extract_path if len(user_extract_path) <= 80 else user_extract_path[:80] + "..."
                    print(f"[__init__.py] WARNING: extract_path is not a usable path ({e!r}); ignoring it: {_preview!r}")
            
            if SSHD_RANDO_AVAILABLE:
                try:
                    print("[__init__.py] Generating sshd-rando patches...")
                    romfs_path, exefs_path = self._generate_sshd_patches(temp_dir, patch_data)
                    
                    if romfs_path and exefs_path:
                        print(f"[__init__.py] ✓ sshd-rando patches generated")
                        print(f"  romfs: {len(list(romfs_path.rglob('*')))} files")
                        print(f"  exefs: {len(list(exefs_path.rglob('*')))} files")
                        
                        # Patch logos with Archipelago branding
                        self._patch_archipelago_logos(romfs_path)
                    else:
                        if has_valid_extract:
                            raise Exception(
                                f"sshd-rando patch generation returned no paths, but extract_path "
                                f"'{user_extract_path}' is set and valid. Check logs above for errors."
                            )
                        print(f"[__init__.py] WARNING: sshd-rando generation returned no paths")
                        
                except FileNotFoundError as e:
                    if has_valid_extract:
                        raise Exception(
                            f"File not found during patch generation despite valid extract_path "
                            f"'{user_extract_path}': {e}"
                        ) from e
                    # Specific handling for missing extract files
                    error_msg = str(e)
                    if "sshd_extract" in error_msg or "ObjectPack.arc.LZ" in error_msg or "romfs" in error_msg:
                        print(f"\n" + "="*80)
                        print(f"ERROR: SSHD ROM files not found")
                        default_path = get_default_sshd_extract_path()
                        os_name = get_os_name()
                        print(f"="*80)
                        print(f"\nThe SSHD randomizer requires extracted ROM files to generate patches.")
                        print(f"\nTo fix this:")
                        print(f"1. Extract your SSHD ROM (romfs and exefs folders) using a tool like hactool")
                        print(f"2. Place the extracted files in:") 
                        print(f"   {default_path}/romfs")
                        print(f"   {default_path}/exefs")
                        print(f"   OR set 'extract_path' in your YAML to point to your extraction")
                        print(f"\nCurrent extract path: {self.options.extract_path.value or default_path}")
                        print(f"Missing file: {error_msg}")
                        print(f"\nPatch file will only contain item/location mappings (no visual/gameplay changes)")
                        print(f"="*80 + "\n")
                    else:
                        # Other file not found errors
                        import traceback
                        print(f"\nERROR: File not found while generating patches:")
                        print(f"Exception: {e}")
                        print(f"\nFull traceback:")
                        traceback.print_exc()
                        print("\nPatch file will only contain item/location mappings")
                        
                except Exception as e:
                    if has_valid_extract:
                        raise Exception(
                            f"Patch generation failed despite valid extract_path "
                            f"'{user_extract_path}': {e}"
                        ) from e
                    import traceback
                    print(f"\nERROR: Could not generate sshd-rando patches:")
                    print(f"Exception: {e}")
                    print(f"\nFull traceback:")
                    traceback.print_exc()
                    print("\nPatch file will only contain item/location mappings")
            elif has_valid_extract:
                raise Exception(
                    f"extract_path '{user_extract_path}' is set and valid, but sshd-rando-backend "
                    f"is not available. Cannot generate complete patches. Ensure the .apworld "
                    f"includes sshd-rando-backend or that the sshd-rando-backend/ directory "
                    f"exists alongside __init__.py."
                )
            else:
                print(f"Warning: sshd-rando-backend not available")
                print("Patch file will only contain item/location mappings")
            
            # Build patcher_data: all the information needed by the standalone
            # patcher to reproduce the romfs/exefs from the end user's own ROM.
            # This allows the host to generate the multiworld WITHOUT needing
            # the ROM, and lets end users patch locally.
            patcher_data = {
                "ap_settings": self._collect_archipelago_settings(),
                "multiworld_item_mapping": self._build_multiworld_item_mapping(),
                "custom_flag_mapping": {
                    str(k): v for k, v in
                    (self._custom_flag_mapping if hasattr(self, '_custom_flag_mapping')
                     else self._build_custom_flag_mapping()).items()
                },
                "seed": self.multiworld.seed,
                "sshdr_seed": getattr(self, '_sshdr_resolved_seed', f"AP{self.multiworld.seed}P{self.player}"),
                "ap_seed": int(self.multiworld.seed),
                "ap_slot_name": self.player_name,
                # Fi's dungeon goal text (None = goal disabled) and the AP-selected
                # required dungeons, so the standalone patcher matches generate-time patching.
                "ap_dungeon_goal_count": (
                    self.options.dungeon_goal_count.value
                    if self.options.dungeon_goal_requirement.value
                    else None
                ),
                "ap_required_dungeons": (
                    list(self._ap_required_dungeons)
                    if getattr(self, '_ap_required_dungeons', None) is not None
                    else None
                ),
            }
            
            # Create the .apsshd patch file
            patch_file_name = f"AP_{self.multiworld.seed}_P{self.player}_{self.player_name}.apsshd"
            patch_file_path = os.path.join(output_directory, patch_file_name)
            
            with zipfile.ZipFile(patch_file_path, "w", zipfile.ZIP_DEFLATED) as zip_file:
                # Write archipelago.json — required by the AP web host to
                # recognise this zip as a downloadable patch file.
                ap_manifest = {
                    "compatible_version": 5,
                    "version": 7,
                    "server": "",
                    "player": self.player,
                    "player_name": self.player_name,
                    "game": "Skyward Sword HD",
                    "patch_file_ending": ".apsshd",
                }
                zip_file.writestr("archipelago.json", json.dumps(ap_manifest))

                # Always write the manifest
                manifest = {
                    "game": "Skyward Sword HD",
                    "player": self.player_name,
                    "player_id": self.player,
                    "seed": self.multiworld.seed,
                    "version": WORLD_VERSION,
                    "has_rom_patches": bool(romfs_path and exefs_path),
                }
                zip_file.writestr("manifest.json", json.dumps(manifest, indent=2))
                
                # Write patch data (convert any sets to lists for JSON serialization)
                def convert_sets_to_lists(obj):
                    """Recursively convert sets to lists for JSON serialization."""
                    if isinstance(obj, set):
                        return list(obj)
                    elif isinstance(obj, dict):
                        return {k: convert_sets_to_lists(v) for k, v in obj.items()}
                    elif isinstance(obj, (list, tuple)):
                        return [convert_sets_to_lists(item) for item in obj]
                    else:
                        return obj
                
                serializable_patch_data = convert_sets_to_lists(patch_data)
                zip_file.writestr("patch_data.json", json.dumps(serializable_patch_data, indent=2))
                
                # Write patcher data for standalone patcher use
                serializable_patcher_data = convert_sets_to_lists(patcher_data)
                zip_file.writestr("patcher_data.json", json.dumps(serializable_patcher_data, indent=2))
                
                # Include romfs if generated (host had ROM available)
                if romfs_path and romfs_path.exists():
                    for root, dirs, files in os.walk(romfs_path):
                        for file in files:
                            file_path = Path(root) / file
                            arc_path = f"romfs/{file_path.relative_to(romfs_path)}"
                            zip_file.write(file_path, arc_path)
                
                # Include exefs if generated (host had ROM available)
                if exefs_path and exefs_path.exists():
                    for root, dirs, files in os.walk(exefs_path):
                        for file in files:
                            file_path = Path(root) / file
                            arc_path = f"exefs/{file_path.relative_to(exefs_path)}"
                            zip_file.write(file_path, arc_path)
                
                if not (romfs_path and exefs_path):
                    print(f"[__init__.py] .apsshd created WITHOUT rom patches (patcher_data.json included)")
                    print(f"[__init__.py] End users can generate patches using: ArchipelagoSSHDPatcher.exe {patch_file_name}")
            
        finally:
            # Clean up temp directory
            if temp_dir.exists():
                rmtree(temp_dir)
            # Always signal the event so modify_multidata() is never left waiting.
            # self._goddess_chest_data will have been set before this point (or not at all).
            if hasattr(self, '_goddess_chest_event'):
                self._goddess_chest_event.set()

    def _generate_sshd_patches(self, output_dir: Path, patch_data: dict) -> Tuple[Path, Path]:
        """
        Generate sshd-rando patches using the SSHDRWrapper.
        
        Returns:
            Tuple of (romfs_path, exefs_path) if generation succeeds, else (None, None)
        """
        try:
            # Collect Archipelago settings as a dictionary for the wrapper
            ap_settings = self._collect_archipelago_settings()

            world = getattr(self, '_sshd_world_cache', None)
            if world is not None:
                # Reuse the exact world generated in generate_early() so entrance
                # randomization (including random starting spawn) always matches
                # the logic graph Archipelago used for fill.
                print("[__init__.py] Reusing cached sshd-rando world from generate_early()")
                world.config.output_dir = output_dir
                actual_output_dir = output_dir
            else:
                # Use the same seed that was resolved in generate_early() so that
                # randomly-chosen starting items (e.g. tablets from random_starting_tablet_count)
                # are identical in both the precollect step and the ROM patching step.
                # Fall back to the AP-derived seed if generate_early() did not cache one.
                seed = getattr(self, '_sshdr_resolved_seed', None)
                if seed is None:
                    seed = f"AP{self.multiworld.seed}P{self.player}"
            
                # Use sshd-rando wrapper to generate the mod WITHOUT patches
                # We'll apply patches after overlaying Archipelago items
                print("[__init__.py] Calling SSHDRWrapper to generate mod (without patches)...")
                world, actual_output_dir = generate_sshd_rando_mod(
                    ap_settings, output_dir, seed=seed, apply_patches=False
                )
            
            # Extract starting items from the sshd-rando world
            # These items should be excluded from the Archipelago item pool
            # NOTE: If _sshd_starting_items was already set in generate_early(),
            # don't overwrite it with world.starting_item_pool.
            if not hasattr(self, '_sshd_starting_items') or not self._sshd_starting_items:
                starting_item_dict = {}
                for item, count in world.starting_item_pool.items():
                    starting_item_dict[item.name] = count
                self._sshd_starting_items = starting_item_dict
                
                if starting_item_dict:
                    print(f"[__init__.py] Starting items from sshd-rando:")
                    for item_name, count in starting_item_dict.items():
                        print(f"  {item_name} x{count}")
            else:
                # Starting items were already cached in generate_early().
                print(f"[__init__.py] Using cached starting items (already extracted in generate_early())")
            
            # Build multiworld item overlay mapping
            # Map Archipelago locations → SSHD locations → items
            print("[__init__.py] Building multiworld item overlay...")
            sshd_to_ap_item_mapping = self._build_multiworld_item_mapping()
            
            # Apply overlay to the generated world
            from .SSHDRWrapper import overlay_multiworld_items
            overlay_results = overlay_multiworld_items(world, sshd_to_ap_item_mapping)
            print(f"[__init__.py] Overlay results:")
            print(f"  Total locations: {overlay_results.get('total_locations', 0)}")
            print(f"  Replaced items: {overlay_results.get('replaced_items', 0)}")
            print(f"  Cross-world items: {overlay_results.get('cross_world_items', 0)}")
            print(f"  Unmapped locations: {overlay_results.get('unmapped_locations', 0)}")
            
            # CRITICAL: Inject custom flags for ALL 911 locations BEFORE patches are applied
            # This ensures sshd-rando patcher writes ALL custom flags into the game ROM
            # Use the SAME mapping we built in fill_slot_data() to ensure ROM matches client
            print("[__init__.py] Injecting custom flags for all Archipelago locations...")
            if not hasattr(self, '_custom_flag_mapping'):
                # Build the mapping if fill_slot_data() hasn't been called yet
                self._custom_flag_mapping = self._build_custom_flag_mapping()
            
            from .SSHDRWrapper import inject_custom_flags_into_world
            inject_custom_flags_into_world(world, self._custom_flag_mapping, self.multiworld, self.player)
            print(f"[__init__.py] ✓ Injected {len(self._custom_flag_mapping)} custom flags")

            # Seed + slot name stored in new save files and shown on file select
            world.ap_seed = int(self.multiworld.seed)
            world.ap_slot_name = self.player_name

            # Let Fi's text tell the player the dungeon goal count (None = goal disabled)
            world.ap_dungeon_goal_count = (
                self.options.dungeon_goal_count.value
                if self.options.dungeon_goal_requirement.value
                else None
            )
            
            # Sync required-dungeon flags so Fi's text matches AP's selection
            ap_required = getattr(self, '_ap_required_dungeons', None)
            if ap_required is not None:
                for name, dun in world.dungeons.items():
                    dun.required = name in ap_required
                print(f"[__init__.py] Synced required dungeons to AP selection: {ap_required}")
            
            # Apply patches with the overlaid items
            # This generates the romfs/exefs with Archipelago items in them
            print("[__init__.py] Applying patches with multiworld items...")
            try:
                # Import from sshd-rando via sys.path
                import sys
                from patches.allpatchhandler import AllPatchHandler
                from util.text import load_text_data
                
                # Place custom ArchipelagoItem OARC into cache before patches run
                assets_path = Path(__file__).parent / "assets"
                model_setting = ap_settings.get("archipelago_item_model", "archipelago_logo")
                patch_archipelago_item_oarc(None, assets_path, model_setting)
                # Always load Key Ring and Skeleton Key OARCs so the models are available
                # in any stage, regardless of whether these modes are active.
                patch_key_item_oarcs(assets_path)
                # Serialize patch generation: sshd-rando uses module-level global
                # state (text_table) that is not thread-safe. Archipelago runs
                # generate_output in parallel threads, so we must hold a lock
                # for the entire patch generation to prevent data corruption.
                with SSHDWorld._sshd_patch_lock:
                    load_text_data()
                    patch_handler = AllPatchHandler(world)
                    patch_handler.do_all_patches()
                print("[__init__.py] ✓ Patches applied successfully")
                
                # Extract the ACTUAL custom flag assignments from sshd-rando's world object
                # These are the flags that were written into the game ROM by the patcher
                print("[__init__.py] Extracting custom flag assignments from patched world...")
                sshd_custom_flag_names = extract_custom_flag_mapping(world)
                
                # Convert location names to location codes for the client
                # All real locations exist in the AP world (only Goddess Cubes excluded)
                self._actual_custom_flag_mapping = {}
                skipped_internal = 0
                for custom_flag_id, location_name in sshd_custom_flag_names.items():
                    try:
                        location = self.multiworld.get_location(location_name, self.player)
                        if location and location.address is not None:
                            self._actual_custom_flag_mapping[custom_flag_id] = location.address
                    except Exception as e:
                        # Only Goddess Cube locations should be missing
                        skipped_internal += 1
                
                print(f"[__init__.py] Stored {len(self._actual_custom_flag_mapping)} custom flag assignments for client")
                if skipped_internal:
                    print(f"[__init__.py] Skipped {skipped_internal} internal locations (Goddess Cubes)")
                
                # ---- Goddess chest scene flag extraction ----
                # Goddess chests don't use custom flags (writing to params2 would
                # corrupt their storyflag spawn gate).  Instead, the AP client
                # polls the vanilla set_sceneflag that the game engine sets when
                # the chest is opened.  The mapping custom_flag → [scene_index,
                # set_sceneflag] was collected by the stage patch handler during
                # handle_stage_patches.
                goddess_flags_raw = patch_handler.stage_patch_handler.goddess_chest_scene_flags
                if goddess_flags_raw:
                    goddess_chest_data: dict[str, list[int]] = {}
                    for flag_id, scene_flag_pair in goddess_flags_raw.items():
                        # Convert custom_flag -> AP location code using the ACTUAL
                        # mapping extracted from the patched ROM first. Intended
                        # mapping can drift when sshd-rando reassigns flags.
                        loc_code = None
                        if flag_id in self._actual_custom_flag_mapping:
                            loc_code = self._actual_custom_flag_mapping[flag_id]
                        elif flag_id in self._custom_flag_mapping:
                            loc_code = self._custom_flag_mapping[flag_id]

                        if loc_code is not None:
                            goddess_chest_data[str(loc_code)] = scene_flag_pair
                    # Store for inject via modify_multidata() which runs AFTER generate_output().
                    # Cannot use _slot_data_ref here: fill_slot_data() runs concurrently
                    # and the AP framework may serialize slot_data before we mutate it.
                    self._goddess_chest_data = goddess_chest_data
                    print(f"[__init__.py] Added {len(goddess_chest_data)} goddess chest scene flag mappings to slot_data")
                    for loc_code_str, (si, sf) in goddess_chest_data.items():
                        try:
                            loc = self.multiworld.get_location_by_id(int(loc_code_str), self.player)
                            loc_name = loc.name if loc else loc_code_str
                        except Exception:
                            loc_name = loc_code_str
                        print(f"[__init__.py]   GoddessChest loc={loc_code_str} ({loc_name}): scene={si}, chestflag={sf}")
                
                # VERIFICATION: Compare intended vs actual custom flag assignments
                # This detects mismatches that would cause AP item text to fail
                if hasattr(self, '_custom_flag_mapping') and self._actual_custom_flag_mapping:
                    intended = self._custom_flag_mapping  # flag_id -> location_code
                    actual_reverse = {loc_code: flag_id for flag_id, loc_code in self._actual_custom_flag_mapping.items()}
                    intended_reverse = {loc_code: flag_id for flag_id, loc_code in intended.items()}
                    
                    mismatches = 0
                    missing_from_rom = 0
                    for loc_code, intended_flag in intended_reverse.items():
                        if loc_code in actual_reverse:
                            actual_flag = actual_reverse[loc_code]
                            if intended_flag != actual_flag:
                                mismatches += 1
                                if mismatches <= 10:
                                    print(f"[__init__.py] ⚠ FLAG MISMATCH: location {loc_code} intended flag={intended_flag} but ROM has flag={actual_flag}")
                        else:
                            missing_from_rom += 1
                    
                    if mismatches == 0 and missing_from_rom <= 50:  # Goddess Cubes are expected missing
                        print(f"[__init__.py] ✓ Custom flag verification passed ({len(intended)} intended, {len(self._actual_custom_flag_mapping)} in ROM, {missing_from_rom} not in ROM)")
                    else:
                        print(f"[__init__.py] ⚠ Custom flag issues: {mismatches} mismatches, {missing_from_rom} missing from ROM")
                        if mismatches > 0:
                            print(f"[__init__.py] ⚠ AP item text may show fallback for {mismatches} locations!")
                
                # Verify files were created
                exefs_out = actual_output_dir / "exefs"
                if exefs_out.exists():
                    exefs_files = list(exefs_out.glob("*"))
                    print(f"[__init__.py] exefs contains {len(exefs_files)} files:")
                    for f in sorted(exefs_files):
                        print(f"  - {f.name}")
                else:
                    print(f"[__init__.py] ERROR: exefs directory not created!")
                    
            except Exception as e:
                print(f"[__init__.py] ERROR: Could not apply patches: {e}")
                import traceback
                traceback.print_exc()
                print(f"[__init__.py] This will result in incomplete exefs files!")
            
            # Verify output was created
            romfs_path = actual_output_dir / "romfs"
            exefs_path = actual_output_dir / "exefs"
            
            if romfs_path.exists() and exefs_path.exists():
                print(f"[__init__.py] ✓ Mod generated successfully with multiworld items")
                print(f"  romfs: {len(list(romfs_path.rglob('*')))} items")
                print(f"  exefs: {len(list(exefs_path.rglob('*')))} items")
                return romfs_path, exefs_path
            else:
                print(f"[__init__.py] WARNING: Some output files missing")
                print(f"  romfs exists: {romfs_path.exists()}")
                print(f"  exefs exists: {exefs_path.exists()}")
                return None, None
            
        except Exception as e:
            import traceback
            print(f"[__init__.py] ERROR: sshd-rando generation failed: {e}")
            traceback.print_exc()
            return None, None
    
    def _get_user_excluded_location_names(self) -> list:
        """
        Names of locations the player excluded via the standard Archipelago
        ``exclude_locations`` YAML option, limited to locations that are actually
        randomized for this player. Sorted so generation stays deterministic.
        """
        from .Locations import LOCATION_TABLE
        requested = self._user_excluded_set()
        excluded_types = self._get_excluded_item_types()
        names = []
        for name in sorted(requested):
            data = LOCATION_TABLE.get(name)
            if data is None or data.code is None:
                continue
            if any(t in excluded_types for t in data.types):
                continue  # not shuffled -> stays vanilla, nothing to exclude
            names.append(name)
        return names

    def _user_excluded_set(self) -> set:
        """Union of the player's `exclude_locations` and `excluded_locations` YAML options."""
        cached = getattr(self, "_user_excluded_cache", None)
        if cached is None:
            cached = set()
            for attr in ("exclude_locations", "excluded_locations"):
                opt = getattr(self.options, attr, None)
                if opt is not None:
                    cached |= set(opt.value)
            self._user_excluded_cache = cached
        return cached

    def _is_user_excluded(self, loc) -> bool:
        """True if the player excluded this location in their YAML. Locked
        (pre_fill) placements must never put progression items on these."""
        return loc.name in self._user_excluded_set()

    def _collect_archipelago_settings(self) -> dict:
        """
        Collect Archipelago options as a dictionary for sshd-rando wrapper.
        
        Maps Archipelago option values to sshd-rando setting names and values.
        """
        print("[__init__.py] Using Archipelago options")
        settings_dict = {}
        
        # Logic Settings
        logic_map = {0: "all_locations_reachable", 1: "beatable_only"}
        settings_dict["logic_rules"] = logic_map[self.options.logic_rules.value]
        
        item_pool_map = {0: "minimal", 1: "standard", 2: "extra", 3: "plentiful"}
        settings_dict["item_pool"] = item_pool_map[self.options.item_pool.value]
        
        # Completion Requirements
        # Required dungeons and the dungeon goal are independent: the backend always gets the
        # real required-dungeon count; the AP goal logic checks dungeon_goal_count at victory time.
        settings_dict["required_dungeons"] = str(self._effective_required_dungeon_count())
        settings_dict["required_dungeon_count"] = str(self.options.required_dungeon_count.value)
        settings_dict["dungeon_goal_count"] = str(self.options.dungeon_goal_count.value)
        settings_dict["required_triforce_pieces"] = str(self.options.required_triforce_pieces.value)
        settings_dict["require_triforce_pieces"] = "on" if self.options.require_triforce_pieces.value else "off"
        # Backend 'triforce_required' mirrors the Triforce Required toggle as-is. The number of pieces
        # the Temple of Hylia doors need is sent separately as 'triforce_door_pieces' (any N of the 3):
        # it follows Required Triforce Pieces when Require Triforce Pieces is on, otherwise all 3.
        settings_dict["triforce_required"] = "on" if self.options.triforce_required.value else "off"
        door_pieces = 3
        if self.options.require_triforce_pieces.value and self.options.required_triforce_pieces.value < 3:
            door_pieces = max(0, int(self.options.required_triforce_pieces.value))
        settings_dict["triforce_door_pieces"] = str(door_pieces)
        settings_dict["require_dungeons"] = "on" if self.options.dungeon_goal_requirement.value else "off"
        settings_dict["require_greg"] = "on" if self.options.require_greg.value else "off"
        settings_dict["require_tim"] = "on" if self.options.require_tim.value else "off"
        settings_dict["require_all_progression_items"] = "on" if self.options.require_all_progression_items.value else "off"
        settings_dict["demise_count"] = str(self.options.demise_count.value)
        # Boss and miniboss copy counts (read by create_boss_copy_patches in the patcher).
        for _copy_key in (
            "extra_ghirahim_skyview",
            "extra_ghirahim_fire_sanctuary",
            "extra_moldarach",
            "extra_stalfos_skyview_first_visit",
            "extra_stalfos_skyview_second_visit",
            "extra_stalfos_sky_keep",
            "extra_stalmaster_sky_keep",
            "extra_stalmaster_ancient_cistern",
            "extra_dark_lizalfos",
        ):
            settings_dict[_copy_key] = str(getattr(self.options, _copy_key).value)
        
        # Item textbox mode (backend setting item_textbox_mode, read by asmpatchhandler).
        textbox_mode_map = {
            0: "off",
            1: "rupees",
            2: "all_filler",
            3: "all_non_important",
            4: "all",
        }
        settings_dict["item_textbox_mode"] = textbox_mode_map[self.options.item_textbox_mode.value]

        # Set skip settings based on goal
        goal_value = self.options.goal.value
        if goal_value == 0:  # defeat_demise
            settings_dict["skip_demise"] = "off"
            settings_dict["skip_horde"] = "on" if self.options.skip_horde.value else "off"
            settings_dict["skip_g3"] = "on" if self.options.skip_ghirahim3.value else "off"
        elif goal_value == 1:  # defeat_ghirahim3
            settings_dict["skip_demise"] = "on"
            settings_dict["skip_g3"] = "off"
            settings_dict["skip_horde"] = "on" if self.options.skip_horde.value else "off"
        else:  # defeat_horde (2)
            settings_dict["skip_demise"] = "on"
            settings_dict["skip_g3"] = "on"
            settings_dict["skip_horde"] = "off"
        
        # Gate of Time
        got_sword_map = {
            0: "goddess_sword",
            1: "goddess_longsword",
            2: "goddess_white_sword",
            3: "master_sword",
            4: "true_master_sword"
        }
        settings_dict["got_sword_requirement"] = got_sword_map[self.options.gate_of_time_sword_requirement.value]
        
        # Shuffles
        settings_dict["gratitude_crystal_shuffle"] = "on" if self.options.gratitude_crystal_shuffle.value else "off"
        settings_dict["stamina_fruit_shuffle"] = "on" if self.options.stamina_fruit_shuffle.value else "off"
        settings_dict["pot_shuffle"] = "on" if self.options.pot_shuffle.value else "off"
        settings_dict["pumpkin_shuffle"] = "on" if self.options.pumpkin_shuffle.value else "off"
        settings_dict["barrel_shuffle"] = "on" if self.options.barrel_shuffle.value else "off"
        settings_dict["tree_shuffle"] = "on" if self.options.tree_shuffle.value else "off"
        settings_dict["sign_shuffle"] = "on" if self.options.sign_shuffle.value else "off"
        settings_dict["grass_shuffle"] = {0: "off", 1: "bundles", 2: "blades"}[self.options.grass_shuffle.value]
        settings_dict["npc_closet_shuffle"] = "randomized" if self.options.npc_closet_shuffle.value else "vanilla"
        settings_dict["hidden_item_shuffle"] = "on" if self.options.hidden_item_shuffle.value else "off"
        
        rupee_mode_map = {0: "vanilla", 1: "beginner", 2: "intermediate", 3: "advanced"}
        settings_dict["rupee_shuffle"] = rupee_mode_map[self.options.rupee_shuffle.value]
        
        settings_dict["goddess_chest_shuffle"] = "on" if self.options.goddess_chest_shuffle.value else "off"
        goddess_chest_unlock_map = {0: "locked_until_struck", 1: "unlocked_after_goddess_sword", 2: "unlocked_from_start"}
        settings_dict["goddess_chest_unlock"] = goddess_chest_unlock_map[self.options.goddess_chest_unlock.value]
        settings_dict["decouple_goddess_cubes_and_chests"] = "on" if self.options.decouple_goddess_cubes_and_chests.value else "off"
        settings_dict["trial_treasure_shuffle"] = str(self.options.trial_treasure_shuffle.value)
        settings_dict["tadtone_shuffle"] = "on" if self.options.tadtone_shuffle.value else "off"
        settings_dict["gossip_stone_treasure_shuffle"] = "on" if self.options.gossip_stone_treasure_shuffle.value else "off"
        
        # Keys & Maps
        key_mode_map = {0: "vanilla", 1: "own_dungeon", 2: "any_dungeon", 3: "own_region", 4: "overworld", 5: "anywhere", 6: "removed"}
        # AP's SmallKeyShuffle option only exposes 5 of the backend's 7 choices
        # (no own_dungeon / any_dungeon) and its value indices do NOT line up with
        # the backend's numbering — reusing key_mode_map here sent the wrong mode
        # for every value except vanilla. Map by name instead, since the AP option's
        # string names match the backend's option names exactly.
        settings_dict["small_keys"] = self.options.small_key_shuffle.current_key
        settings_dict["key_rings_in_pool"] = "on" if self.options.key_rings_in_pool.value else "off"
        settings_dict["skeleton_key_in_pool"] = "on" if self.options.skeleton_key_in_pool.value else "off"
        settings_dict["boss_keys"] = key_mode_map[self.options.boss_key_shuffle.value]
        
        map_mode_map = {0: "vanilla", 1: "own_dungeon_restricted", 2: "own_dungeon_unrestricted", 3: "any_dungeon", 4: "own_region", 5: "overworld", 6: "anywhere"}
        settings_dict["map_mode"] = map_mode_map[self.options.map_shuffle.value]
        
        # Entrance Randomization
        settings_dict["randomize_dungeons"] = "on" if self.options.randomize_dungeons.value else "off"
        settings_dict["randomize_trials"] = "on" if self.options.randomize_trials.value else "off"
        settings_dict["randomize_door_entrances"] = "on" if self.options.randomize_door_entrances.value else "off"
        settings_dict["decouple_double_doors"] = "on" if self.options.decouple_double_doors.value else "off"
        settings_dict["randomize_gate_of_time"] = "on" if self.options.randomize_gate_of_time.value else "off"
        settings_dict["randomize_interior_entrances"] = "on" if self.options.randomize_interior_entrances.value else "off"
        settings_dict["randomize_overworld_entrances"] = "on" if self.options.randomize_overworld_entrances.value else "off"
        settings_dict["decouple_entrances"] = "on" if self.options.decouple_entrances.value else "off"
        settings_dict["randomize_skykeep_layout"] = "on" if self.options.decouple_skykeep_layout.value else "off"
        
        # Music & Audio
        music_map = {0: "vanilla", 1: "shuffle_music", 2: "shuffle_music_limit_vanilla"}
        settings_dict["randomize_music"] = music_map.get(self.options.music_randomization.value, "vanilla")
        settings_dict["cutoff_game_over_music"] = "on" if self.options.cutoff_game_over_music.value else "off"
        
        # Advanced Randomization
        settings_dict["enable_back_in_time"] = "on" if self.options.enable_back_in_time.value else "off"
        settings_dict["underground_rupee_shuffle"] = "on" if self.options.underground_rupee_shuffle.value else "off"
        
        beedle_shop_map = {0: "vanilla", 1: "junk_only", 2: "randomized"}
        settings_dict["beedle_shop_shuffle"] = beedle_shop_map[self.options.beedle_shop_shuffle.value]
        
        settings_dict["random_bottle_contents"] = "on" if self.options.random_bottle_contents.value else "off"
        settings_dict["randomize_shop_prices"] = "on" if self.options.randomize_shop_prices.value else "off"
        
        ammo_map = {0: "scarce", 1: "vanilla", 2: "useful", 3: "plentiful"}
        settings_dict["ammo_availability"] = ammo_map[self.options.ammo_availability.value]
        
        boss_key_map = {0: "correct_orientation", 1: "vanilla_orientation", 2: "random_orientation"}
        settings_dict["boss_key_puzzles"] = boss_key_map[self.options.boss_key_puzzles.value]
        
        minigame_map = {0: "guaranteed_win", 1: "easy", 2: "vanilla", 3: "hard"}
        settings_dict["minigame_difficulty"] = minigame_map[self.options.minigame_difficulty.value]
        
        trap_mode_map = {0: "no_traps", 1: "trapish", 2: "trapsome", 3: "traps_o_plenty", 4: "traptacular"}
        settings_dict["trap_mode"] = trap_mode_map[self.options.trap_mode.value]
        
        trappable_map = {0: "major_items", 1: "non_major_items", 2: "any_items"}
        settings_dict["trappable_items"] = trappable_map[self.options.trappable_items.value]
        
        # Trap Types
        settings_dict["burn_traps"] = "on" if self.options.burn_traps.value else "off"
        settings_dict["curse_traps"] = "on" if self.options.curse_traps.value else "off"
        settings_dict["noise_traps"] = "on" if self.options.noise_traps.value else "off"
        settings_dict["groose_traps"] = "on" if self.options.groose_traps.value else "off"
        settings_dict["health_traps"] = "on" if self.options.health_traps.value else "off"
        settings_dict["teleport_traps"] = "on" if self.options.teleport_traps.value else "off"
        settings_dict["teleport_trap_duration"] = str(self.options.teleport_trap_duration.value)
        
        # Advanced Options
        settings_dict["full_wallet_upgrades"] = "on" if self.options.full_wallet_upgrades.value else "off"
        
        chest_type_map = {0: "off", 1: "only_dungeon_items", 2: "all_contents"}
        settings_dict["chest_type_matches_contents"] = chest_type_map[self.options.chest_type_matches_contents.value]
        
        settings_dict["small_keys_in_fancy_chests"] = "on" if self.options.small_keys_in_fancy_chests.value else "off"
        trial_obj_map = {0: "none", 1: "simple", 2: "advanced", 3: "full"}
        settings_dict["random_trial_object_positions"] = trial_obj_map[self.options.random_trial_object_positions.value]
        settings_dict["upgraded_skyward_strike"] = "on" if self.options.upgraded_skyward_strike.value else "off"
        settings_dict["faster_air_meter_depletion"] = "on" if self.options.faster_air_meter_depletion.value else "off"
        settings_dict["unlock_all_groosenator_destinations"] = "on" if self.options.unlock_all_groosenator_destinations.value else "off"
        settings_dict["allow_flying_at_night"] = "on" if self.options.allow_flying_at_night.value else "off"
        loftwing_start_map = {0: "off", 1: "on", 2: "random"}
        settings_dict["randomize_loftwing"] = loftwing_start_map[self.options.randomize_loftwing.value]
        settings_dict["bird_statues_give_items"] = "on" if self.options.bird_statues_give_items.value else "off"
        settings_dict["bird_statues_need_unlock"] = "on" if self.options.bird_statues_need_unlock.value else "off"
        settings_dict["start_with_region_bird_statues"] = "on" if self.options.start_with_region_bird_statues.value else "off"
        settings_dict["natural_night_connections"] = "on" if self.options.natural_night_connections.value else "off"
        settings_dict["peatrice_conversations"] = str(self.options.peatrice_conversations.value)
        
        # Quality of Life - Open Locations
        settings_dict["open_thunderhead"] = "on" if self.options.open_thunderhead.value else "off"
        
        floria_map = {0: "vanilla", 1: "yerbal", 2: "open"}
        settings_dict["open_lake_floria"] = floria_map[self.options.open_lake_floria.value]
        
        et_map = {0: "open", 1: "shuffle_eldin", 2: "shuffle_anywhere"}
        settings_dict["open_earth_temple"] = et_map[self.options.open_earth_temple.value]
        
        lmf_map = {0: "nodes", 1: "main_node", 2: "open"}
        settings_dict["open_lmf"] = lmf_map[self.options.open_lmf.value]
        
        settings_dict["open_batreaux_shed"] = "on" if self.options.open_batreaux_shed.value else "off"
        
        # Quality of Life - Skips
        settings_dict["skip_harp_playing"] = "on" if self.options.skip_harp_playing.value else "off"
        settings_dict["skip_misc_small_cutscenes"] = "on" if self.options.skip_misc_cutscenes.value else "off"
        
        # Quality of Life - Shortcuts
        settings_dict["shortcut_ios_bridge_complete"] = "on" if self.options.shortcut_ios_bridge_complete.value else "off"
        settings_dict["shortcut_spiral_log_to_btt"] = "on" if self.options.shortcut_spiral_log_to_btt.value else "off"
        settings_dict["shortcut_logs_near_machi"] = "on" if self.options.shortcut_logs_near_machi.value else "off"
        settings_dict["shortcut_faron_log_to_floria"] = "on" if self.options.shortcut_faron_log_to_floria.value else "off"
        settings_dict["shortcut_deep_woods_log_before_tightrope"] = "on" if self.options.shortcut_deep_woods_log_before_tightrope.value else "off"
        settings_dict["shortcut_deep_woods_log_before_temple"] = "on" if self.options.shortcut_deep_woods_log_before_temple.value else "off"
        settings_dict["shortcut_eldin_entrance_boulder"] = "on" if self.options.shortcut_eldin_entrance_boulder.value else "off"
        settings_dict["shortcut_eldin_ascent_boulder"] = "on" if self.options.shortcut_eldin_ascent_boulder.value else "off"
        settings_dict["shortcut_vs_flames"] = "on" if self.options.shortcut_vs_flames.value else "off"
        settings_dict["shortcut_lanayru_bars"] = "on" if self.options.shortcut_lanayru_bars.value else "off"
        settings_dict["shortcut_west_wall_minecart"] = "on" if self.options.shortcut_west_wall_minecart.value else "off"
        settings_dict["shortcut_sand_oasis_minecart"] = "on" if self.options.shortcut_sand_oasis_minecart.value else "off"
        settings_dict["shortcut_minecart_before_caves"] = "on" if self.options.shortcut_minecart_before_caves.value else "off"
        settings_dict["shortcut_skyview_boards"] = "on" if self.options.shortcut_skyview_boards.value else "off"
        settings_dict["shortcut_skyview_bars"] = "on" if self.options.shortcut_skyview_bars.value else "off"
        settings_dict["shortcut_earth_temple_bridge"] = "on" if self.options.shortcut_earth_temple_bridge.value else "off"
        settings_dict["shortcut_lmf_wind_gates"] = "on" if self.options.shortcut_lmf_wind_gates.value else "off"
        settings_dict["shortcut_lmf_boxes"] = "on" if self.options.shortcut_lmf_boxes.value else "off"
        settings_dict["shortcut_lmf_bars_to_west_side"] = "on" if self.options.shortcut_lmf_bars_to_west_side.value else "off"
        settings_dict["shortcut_ac_bridge"] = "on" if self.options.shortcut_ac_bridge.value else "off"
        settings_dict["shortcut_ac_water_vents"] = "on" if self.options.shortcut_ac_water_vents.value else "off"
        settings_dict["shortcut_sandship_windows"] = "on" if self.options.shortcut_sandship_windows.value else "off"
        settings_dict["shortcut_sandship_brig_bars"] = "on" if self.options.shortcut_sandship_brig_bars.value else "off"
        settings_dict["shortcut_fs_outside_bars"] = "on" if self.options.shortcut_fs_outside_bars.value else "off"
        settings_dict["shortcut_fs_lava_flow"] = "on" if self.options.shortcut_fs_lava_flow.value else "off"
        settings_dict["shortcut_sky_keep_svt_room_bars"] = "on" if self.options.shortcut_sky_keep_svt_room_bars.value else "off"
        settings_dict["shortcut_sky_keep_fs_room_lower_bars"] = "on" if self.options.shortcut_sky_keep_fs_room_lower_bars.value else "off"
        settings_dict["shortcut_sky_keep_fs_room_upper_bars"] = "on" if self.options.shortcut_sky_keep_fs_room_upper_bars.value else "off"
        
        # Logic Tricks
        settings_dict["logic_early_lake_floria"] = "on" if self.options.logic_early_lake_floria.value else "off"
        settings_dict["logic_beedles_island_cage_chest_dive"] = "on" if self.options.logic_beedles_island_cage_chest_dive.value else "off"
        settings_dict["logic_volcanic_island_dive"] = "on" if self.options.logic_volcanic_island_dive.value else "off"
        settings_dict["logic_east_island_dive"] = "on" if self.options.logic_east_island_dive.value else "off"
        settings_dict["logic_advanced_lizalfos_combat"] = "on" if self.options.logic_advanced_lizalfos_combat.value else "off"
        settings_dict["logic_long_ranged_skyward_strikes"] = "on" if self.options.logic_long_ranged_skyward_strikes.value else "off"
        settings_dict["logic_gravestone_jump"] = "on" if self.options.logic_gravestone_jump.value else "off"
        settings_dict["logic_waterfall_cave_jump"] = "on" if self.options.logic_waterfall_cave_jump.value else "off"
        settings_dict["logic_bird_nest_item_from_beedles_shop"] = "on" if self.options.logic_bird_nest_item_from_beedles_shop.value else "off"
        settings_dict["logic_beedles_shop_with_bombs"] = "on" if self.options.logic_beedles_shop_with_bombs.value else "off"
        settings_dict["logic_stuttersprint"] = "on" if self.options.logic_stuttersprint.value else "off"
        settings_dict["logic_precise_beetle"] = "on" if self.options.logic_precise_beetle.value else "off"
        settings_dict["logic_bomb_throws"] = "on" if self.options.logic_bomb_throws.value else "off"
        settings_dict["logic_precise_falls"] = "on" if self.options.logic_precise_falls.value else "off"
        settings_dict["logic_faron_woods_with_groosenator"] = "on" if self.options.logic_faron_woods_with_groosenator.value else "off"
        settings_dict["logic_itemless_first_timeshift_stone"] = "on" if self.options.logic_itemless_first_timeshift_stone.value else "off"
        settings_dict["logic_stamina_potion_through_sink_sand"] = "on" if self.options.logic_stamina_potion_through_sink_sand.value else "off"
        settings_dict["logic_brakeslide"] = "on" if self.options.logic_brakeslide.value else "off"
        settings_dict["logic_lanayru_mine_quick_bomb"] = "on" if self.options.logic_lanayru_mine_quick_bomb.value else "off"
        settings_dict["logic_tot_skip_brakeslide"] = "on" if self.options.logic_tot_skip_brakeslide.value else "off"
        settings_dict["logic_tot_slingshot"] = "on" if self.options.logic_tot_slingshot.value else "off"
        settings_dict["logic_fire_node_without_hook_beetle"] = "on" if self.options.logic_fire_node_without_hook_beetle.value else "off"
        settings_dict["logic_cactus_bomb_whip"] = "on" if self.options.logic_cactus_bomb_whip.value else "off"
        settings_dict["logic_skippers_fast_clawshots"] = "on" if self.options.logic_skippers_fast_clawshots.value else "off"
        settings_dict["logic_skyview_spider_roll"] = "on" if self.options.logic_skyview_spider_roll.value else "off"
        settings_dict["logic_skyview_coiled_rupee_jump"] = "on" if self.options.logic_skyview_coiled_rupee_jump.value else "off"
        settings_dict["logic_skyview_precise_slingshot"] = "on" if self.options.logic_skyview_precise_slingshot.value else "off"
        settings_dict["logic_et_keese_skyward_strike"] = "on" if self.options.logic_et_keese_skyward_strike.value else "off"
        settings_dict["logic_et_slope_stuttersprint"] = "on" if self.options.logic_et_slope_stuttersprint.value else "off"
        settings_dict["logic_et_bombless_scaldera"] = "on" if self.options.logic_et_bombless_scaldera.value else "off"
        settings_dict["logic_lmf_whip_switch"] = "on" if self.options.logic_lmf_whip_switch.value else "off"
        settings_dict["logic_lmf_ceiling_precise_slingshot"] = "on" if self.options.logic_lmf_ceiling_precise_slingshot.value else "off"
        settings_dict["logic_lmf_whip_armos_room_timeshift_stone"] = "on" if self.options.logic_lmf_whip_armos_room_timeshift_stone.value else "off"
        settings_dict["logic_lmf_minecart_jump"] = "on" if self.options.logic_lmf_minecart_jump.value else "off"
        settings_dict["logic_lmf_bellowsless_moldarach"] = "on" if self.options.logic_lmf_bellowsless_moldarach.value else "off"
        settings_dict["logic_ac_lever_jump_trick"] = "on" if self.options.logic_ac_lever_jump_trick.value else "off"
        settings_dict["logic_ac_chest_after_whip_hooks_jump"] = "on" if self.options.logic_ac_chest_after_whip_hooks_jump.value else "off"
        settings_dict["logic_sandship_jump_to_stern"] = "on" if self.options.logic_sandship_jump_to_stern.value else "off"
        settings_dict["logic_sandship_itemless_spume"] = "on" if self.options.logic_sandship_itemless_spume.value else "off"
        settings_dict["logic_sandship_no_combination_hint"] = "on" if self.options.logic_sandship_no_combination_hint.value else "off"
        settings_dict["logic_fs_pillar_jump"] = "on" if self.options.logic_fs_pillar_jump.value else "off"
        settings_dict["logic_fs_practice_sword_ghirahim_2"] = "on" if self.options.logic_fs_practice_sword_ghirahim_2.value else "off"
        settings_dict["logic_present_bow_switches"] = "on" if self.options.logic_present_bow_switches.value else "off"
        settings_dict["logic_skykeep_vineclip"] = "on" if self.options.logic_skykeep_vineclip.value else "off"
        
        # Cosmetics
        settings_dict["tunic_swap"] = "on" if self.options.tunic_swap.value else "off"
        settings_dict["lightning_skyward_strike"] = "on" if self.options.lightning_skyward_strike.value else "off"
        settings_dict["starry_skies"] = "on" if self.options.starry_skies.value else "off"
        settings_dict["remove_enemy_music"] = "on" if self.options.remove_enemy_music.value else "off"
        text_shuffle_map = {0: "off", 1: "baby", 2: "crazy", 3: "extreme", 4: "european_extreme", 5: "psychopath"}
        settings_dict["text_shuffle"] = text_shuffle_map.get(self.options.text_shuffle.value, "off")

        # These AP Choice options use the same names as the sshd-rando backend, so
        # pass the option name (current_key) rather than the int index. Without
        # these entries the backend silently keeps its defaults (e.g. english_us).
        settings_dict["language"] = self.options.language.current_key
        settings_dict["daytime_sky_color"] = self.options.daytime_sky_color.current_key
        settings_dict["nighttime_sky_color"] = self.options.nighttime_sky_color.current_key
        settings_dict["daytime_cloud_color"] = self.options.daytime_cloud_color.current_key
        settings_dict["nighttime_cloud_color"] = self.options.nighttime_cloud_color.current_key
        settings_dict["low_health_beeping_speed"] = self.options.low_health_beeping_speed.current_key
        
        # Extra Starting Inventory
        settings_dict["starting_hearts"] = str(self.options.starting_hearts.value)
        settings_dict["start_with_all_bugs"] = "on" if self.options.start_with_all_bugs.value else "off"
        settings_dict["start_with_all_treasures"] = "on" if self.options.start_with_all_treasures.value else "off"
        
        # Difficulty
        # damage_multiplier is a raw integer (0=invincible, 1=normal, 2=double, 4=quadruple, 80=OHKO)
        damage_map = {0: "0", 1: "1", 2: "2", 3: "4", 4: "80"}
        settings_dict["damage_multiplier"] = damage_map[self.options.damage_multiplier.value]
        settings_dict["spawn_hearts"] = "on"

        item_model_map = {0: "letter", 1: "archipelago_logo", 2: "unofficial_archipelago_logo"}
        settings_dict["archipelago_item_model"] = item_model_map.get(self.options.archipelago_item_model.value, "archipelago_logo")

        # === Cheat overrides ===
        # Infinite Health is handled at runtime by Rust (current_health <-
        # health_capacity) so we keep the selected damage multiplier intact.

        # Infinite Bugs: force start_with_all_bugs on (gives 99 at generation)
        if getattr(self.options, "cheat_infinite_bugs", None) and self.options.cheat_infinite_bugs.value:
            settings_dict["start_with_all_bugs"] = "on"
            print("[Cheats] Infinite Bugs enabled - start_with_all_bugs forced to 'on'")

        # Infinite Materials: force start_with_all_treasures on (gives 99 at generation)
        if getattr(self.options, "cheat_infinite_materials", None) and self.options.cheat_infinite_materials.value:
            settings_dict["start_with_all_treasures"] = "on"
            print("[Cheats] Infinite Materials enabled - start_with_all_treasures forced to 'on'")

        # Starting Inventory
        settings_dict["random_starting_tablet_count"] = str(self.options.starting_tablets.value)
        
        # Map AP option index to sshd-rando option name for starting_sword
        sword_index_to_name = {
            0: "no_sword", 1: "practice_sword", 2: "goddess_sword",
            3: "goddess_longsword", 4: "goddess_white_sword",
            5: "master_sword", 6: "true_master_sword",
        }
        settings_dict["starting_sword"] = sword_index_to_name.get(
            self.options.starting_sword.value, "goddess_sword"
        )
        settings_dict["random_starting_statues"] = "on" if self.options.random_starting_statues.value else "off"
        
        spawn_map = {0: "vanilla", 1: "anywhere"}
        settings_dict["random_starting_spawn"] = spawn_map[self.options.random_starting_spawn.value]
        
        settings_dict["limit_starting_spawn"] = "on" if self.options.limit_starting_spawn.value else "off"
        settings_dict["random_starting_item_count"] = str(self.options.random_starting_item_count.value)


        custom_items_value = self.options.custom_starting_items.value
        if isinstance(custom_items_value, dict):
            settings_dict["custom_starting_items"] = custom_items_value
        else:
            print(f"[__init__.py] WARNING: custom_starting_items must be a dictionary, got {type(custom_items_value)}")
            settings_dict["custom_starting_items"] = {}
        
        # Dungeon Settings
        settings_dict["dungeons_include_sky_keep"] = "on" if self._effective_include_sky_keep() else "off"
        settings_dict["empty_unrequired_dungeons"] = "on" if self.options.empty_unrequired_dungeons.value else "off"

        lanayru_caves_map = {0: "vanilla", 1: "overworld", 2: "anywhere", 3: "removed"}
        # When key_rings or skeleton_key mode is active, keep Lanayru Caves doors locked
        if self.options.key_rings_in_pool.value or self.options.skeleton_key_in_pool.value:
            settings_dict["lanayru_caves_keys"] = "vanilla"
        else:
            settings_dict["lanayru_caves_keys"] = lanayru_caves_map[self.options.lanayru_caves_keys.value]
        
        # Hints (disabled - Archipelago uses its own)
        settings_dict["path_hints"] = "0"
        settings_dict["barren_hints"] = "0"
        settings_dict["location_hints"] = "0"
        settings_dict["item_hints"] = "0"
        settings_dict["song_hints"] = "off"
        settings_dict["impa_sot_hint"] = "off"
        settings_dict["cryptic_hint_text"] = "off"
        settings_dict["always_hints"] = "off"
        settings_dict["hint_importance"] = "off"
        
        # Configuration
        settings_dict["extract_path"] = self.options.extract_path.value or str(get_default_sshd_extract_path())

        # Other mods to merge into the output (folder names inside the other_mods
        # folder). Purely a patching concern: it never affects logic or the seed.
        other_mods = []
        for mod_name in list(self.options.other_mods.value or []):
            mod_name = str(mod_name).strip()
            if mod_name and mod_name not in other_mods:
                other_mods.append(mod_name)
        settings_dict["other_mods"] = other_mods
        settings_dict["other_mods_path"] = (self.options.other_mods_path.value or "").strip()
        
        # Player-excluded locations (standard `exclude_locations` YAML option).
        # generate_early() and the sshd-rando wrapper both read this key; it was
        # never populated, so the exclusions were silently ignored.
        settings_dict["excluded_locations"] = self._get_user_excluded_location_names()

        return settings_dict

    
    def _build_custom_flag_mapping(self) -> dict:
        """
        Build a mapping from custom flag IDs to location codes.
        
        ALL locations need custom flags because any location could contain
        an Archipelago item for another player's world.
        
        Custom flags are assigned from the HIGH end of the pool (1015, 1014, ...)
        to avoid collisions with the sshd-rando patcher, which assigns non-AP
        locations from the LOW end (0, 1, 2, ...).
        
        Returns:
            Dict[int, int]: custom_flag_id -> location_code (Archipelago)
        """
        from .Locations import LOCATION_TABLE
        
        # Generate the same custom flag list as sshd-rando
        # Excludes flags where the lower 7 bits are all 1s (0x7F)
        # IMPORTANT: Do NOT reverse - pop() from the end gives high IDs (1015, 1014, ...)
        # The sshd-rando patcher assigns from the low end (0, 1, 2, ...) for non-AP locations,
        # so AP must use the high end to avoid flag ID collisions.
        # Custom flag IDs 0-31 are reserved for Bird Statue unlock flags (see
        # BIRD_STATUE_UNLOCK_FLAG_RESERVED_COUNT in the sshd-rando backend), so
        # neither the patcher nor AP may hand them out to locations.
        custom_flags = [i for i in range(32, 1024) if (i & 0x7F) != 0x7F]

        # Pots (Pot Shuffle, ~294 locations) overflow the 984 group 0 flags, so
        # they use the extended group 1 pool instead: bit 10 set, selector 0-3 in
        # bits 7-8 (scene indexes 26-29 in the save file), flag space bit 9 always
        # 0. Local ID 0 means "no flag" in the game's item handler, so IDs start
        # at 1: 4 * 127 - 1 = 507 IDs. The group 0 list above is untouched, so
        # seeds without pots keep byte-identical assignments. Keep these constants
        # in sync with CUSTOM_FLAG_GROUP1 / GROUP1_LOCAL_FLAGS in the sshd-rando
        # backend (patches/checkpatchhandler.py), item.rs, ap-ipc and SSHDClient.py.
        CUSTOM_FLAG_GROUP1 = 0x400
        # Scene-space IDs (bit 9 = 0) and dungeon-space IDs (bit 9 = 1) for save-file
        # scene indexes 26-29. The dungeon-space IDs come FIRST in the list: pop()
        # takes from the end, so seeds that fit in the original 507 scene-space IDs
        # keep byte-identical assignments and only overflow into dungeon space
        # (508 more IDs, added for barrel shuffle). Keep in sync with
        # GROUP1_LOCAL_FLAGS in the sshd-rando backend (patches/checkpatchhandler.py).
        group1_flags = [
            CUSTOM_FLAG_GROUP1 | i for i in range(512, 1024) if (i & 0x7F) != 0x7F
        ] + [
            CUSTOM_FLAG_GROUP1 | i for i in range(1, 512) if (i & 0x7F) != 0x7F
        ]
        
        custom_flag_to_location = {}
        # Grass patches use the group 2 pool (bit 11 set, scene/dungeon indexes 30-33).
        # Same 1015 local IDs as group 1, same order (dungeon space first).
        CUSTOM_FLAG_GROUP2 = 0x800
        group2_flags = [CUSTOM_FLAG_GROUP2 | (f & 0x3FF) for f in group1_flags]
        
        # Get ALL locations - every location needs a custom flag for Archipelago
        all_locations = []
        for location in self.multiworld.get_locations(self.player):
            if location.address is not None and location.name in LOCATION_TABLE:
                all_locations.append(location)
        
        # Sort locations consistently (by location code) to ensure deterministic assignment
        all_locations.sort(key=lambda loc: loc.address)

        pot_locations = [
            loc for loc in all_locations if any(t in LOCATION_TABLE[loc.name].types for t in ("Pots", "Pumpkins", "Barrels", "Trees", "Signs"))
        ]
        # Patch-mode grass ("Grass" type): one location per patch, group 2 pool.
        grass_locations = [
            loc for loc in all_locations
            if "Grass" in LOCATION_TABLE[loc.name].types and "Grass Blade" not in LOCATION_TABLE[loc.name].types
        ]
        # Blade-mode grass ("Grass Blade" type): one location per blade, 16-bit flags.
        blade_locations = [
            loc for loc in all_locations if "Grass Blade" in LOCATION_TABLE[loc.name].types
        ]
        other_locations = [
            loc for loc in all_locations if not any(t in LOCATION_TABLE[loc.name].types for t in ("Pots", "Pumpkins", "Barrels", "Trees", "Signs", "Grass", "Grass Blade"))
        ]
        
        # Fail early with a clear message instead of producing a seed where some
        # locations have no custom flag (every enabled location needs one).
        from Options import OptionError
        if len(other_locations) > len(custom_flags):
            raise OptionError(
                f"SSHD: {len(other_locations)} non-pot locations are enabled but "
                f"only {len(custom_flags)} custom flags exist. Turn off some "
                f"shuffles and generate again."
            )
        if len(pot_locations) > len(group1_flags):
            raise OptionError(
                f"SSHD: {len(pot_locations)} pot locations are enabled but only "
                f"{len(group1_flags)} extended custom flags exist."
            )

        if len(grass_locations) > len(group2_flags):
            raise OptionError(
                f"SSHD: {len(grass_locations)} grass locations are enabled but only "
                f"{len(group2_flags)} grass custom flags exist. Turn off grass shuffle "
                f"or use bundles mode and generate again."
            )

        # Blade flags (16-bit IDs: bit 15 = space, bits 7-14 = index, bits 0-6 = bit).
        # are taken by the group 0/1/2 IDs above and by the game, so blades use
        # indexes 34-255 (scene) and 34-252 (dungeon): 222*128 + 219*128 IDs.
        BLADE_FIRST_INDEX = 34
        BLADE_SCENE_INDEXES = 222
        BLADE_DUNGEON_INDEXES = 219
        BLADE_SCENE_FLAGS = BLADE_SCENE_INDEXES * 128
        BLADE_CAPACITY = (BLADE_SCENE_INDEXES + BLADE_DUNGEON_INDEXES) * 128
        if len(blade_locations) > BLADE_CAPACITY:
            raise OptionError(
                f"SSHD: {len(blade_locations)} grass blade locations are enabled but only "
                f"{BLADE_CAPACITY} blade flags exist. Turn off grass blade shuffle or some other shuffles."
            )
        self._blade_flag_to_location = {}
        self._blade_index_by_location = {}
        # Blades of one patch are contiguous in location-code order, so blade k of
        # patch p gets global blade number base_p + k - 1 (base_p = first blade's
        # number in this list). Numbers 0..BLADE_SCENE_FLAGS-1 are scene space,
        # the rest dungeon space.
        for n, location in enumerate(blade_locations):
            if n < BLADE_SCENE_FLAGS:
                space, local = 0, n
            else:
                space, local = 1, n - BLADE_SCENE_FLAGS
            flag16 = (space << 15) | ((BLADE_FIRST_INDEX + local // 128) << 7) | (local % 128)
            self._blade_flag_to_location[flag16] = location.address
            self._blade_index_by_location[location.address] = n

        # Assign custom flags sequentially: pots from the extended pool, everything
        # else from the original pool, each in location-code order.
        for location in other_locations:
            custom_flag_id = custom_flags.pop()
            custom_flag_to_location[custom_flag_id] = location.address
        for location in pot_locations:
            custom_flag_id = group1_flags.pop()
            custom_flag_to_location[custom_flag_id] = location.address
        for location in grass_locations:
            custom_flag_id = group2_flags.pop()
            custom_flag_to_location[custom_flag_id] = location.address
        # Blade flags are not in custom_flag_to_location: they are 16-bit IDs and
        # would collide with the 10-bit IDs above. They go in blade_flag_to_location.
        
        print(f"[__init__.py] Built custom flag mapping with {len(custom_flag_to_location)} flags for {len(all_locations)} locations ({len(pot_locations)} pots in extended group)")
        return custom_flag_to_location

    
    def _build_multiworld_item_mapping(self) -> dict:
        """
        Build a mapping from SSHD location names to Archipelago item names.
        
        Cross-world items (from other players' games) are replaced with Archipelago Item.
        PROTECTED LOCATIONS: Some critical locations should never be replaced with cross-world items.
        
        Returns:
            Dict[sshd_location_name: str] = ap_item_name: str
        """
        from .Locations import LOCATION_TABLE
        from .Items import ITEM_TABLE
        
        # Locations that should NEVER be replaced with cross-world items
        # These are critical for game progression or story
        PROTECTED_LOCATIONS = set()
        
        location_item_mapping = {}
        unmapped_locations = []
        cross_world_count = 0
        protected_count = 0
        
        # Iterate through all locations in the multiworld for this player
        for location in self.multiworld.get_locations(self.player):
            if location.address is None:
                # Location not relevant to SSHD (e.g., event location)
                continue
            
            # Find the SSHD location name from our LOCATION_TABLE
            # The location.name in Archipelago should match an SSHD location name
            if location.name in LOCATION_TABLE:
                sshd_location = LOCATION_TABLE[location.name]
                
                # Get the item that should be at this location
                if location.item:
                    ap_item_name = location.item.name
                    
                    # Check if this is a SSHD item for THIS player or a cross-world item
                    # We must check the player too, because another game may have
                    # an item with the same name (e.g. "Heart Container", "Progressive Sword").
                    if ap_item_name in ITEM_TABLE and location.item.player == self.player:
                        # SSHD item belonging to this player - use it directly
                        location_item_mapping[location.name] = ap_item_name
                    elif location.name in PROTECTED_LOCATIONS:
                        # Protected location - keep the SSHD item instead of replacing
                        # Get the original vanilla item for this location
                        location_item_mapping[location.name] = ap_item_name
                        print(f"[__init__.py] PROTECTED: '{ap_item_name}' at {location.name} (not replaced)")
                        protected_count += 1
                    else:
                        # Cross-world item - replace with Archipelago Item.
                        # Progression and useful items use a separate placeholder name so
                        # the overlay can mark the location; the chest then becomes a big
                        # blue chest instead of a small brown one.
                        if location.item.classification & (IC.progression | IC.useful):
                            location_item_mapping[location.name] = AP_BLUE_CHEST_PLACEHOLDER
                        else:
                            location_item_mapping[location.name] = "Archipelago Item"
                        print(f"[__init__.py] Note: Cross-world item '{ap_item_name}' at {location.name} -> {location_item_mapping[location.name]}")
                        cross_world_count += 1
                else:
                    # Location has no item - skip
                    unmapped_locations.append(location.name)
            else:
                # Location name not found in SSHD table
                unmapped_locations.append(location.name)
        
        if unmapped_locations:
            print(f"[__init__.py] Warning: {len(unmapped_locations)} locations not found in SSHD location table")
            if len(unmapped_locations) <= 5:
                for loc in unmapped_locations:
                    print(f"  - {loc}")
        
        print(f"[__init__.py] Built mapping with {len(location_item_mapping)} locations ({cross_world_count} cross-world, {protected_count} protected)")
        return location_item_mapping

    
    def _patch_archipelago_logos(self, output_dir: Path) -> None:
        """
        Patch the title and credits logos with Archipelago branding.
        
        This is called after sshd-rando patches are generated to replace
        the randomizer logo with Archipelago's custom logo.
        
        Args:
            output_dir: The romfs output directory (already includes 'romfs' in path)
        """
        try:
            # Get paths
            assets_path = Path(__file__).parent / "assets"
            # output_dir is already the romfs directory, don't add another "romfs"
            romfs_output = output_dir
            
            # Get source arc files from sshd-rando extract
            from filepathconstants import ROMFS_EXTRACT_PATH
            title2d_source = ROMFS_EXTRACT_PATH / "Layout" / "Title2D.arc"
            endroll_source = ROMFS_EXTRACT_PATH / "Layout" / "EndRoll.arc"
            
            # Check if the user wants the alternative logo
            use_alt_logo = bool(self.options.use_alternative_logo.value)
            
            # Call the patching function
            patch_archipelago_logo(romfs_output, assets_path, title2d_source, endroll_source, use_alt_logo)
            
        except Exception as e:
            print(f"Warning: Could not patch Archipelago logos: {e}")
            # Don't raise - logo patching is optional
