"""
Options for Skyward Sword HD Archipelago World.
"""

from dataclasses import dataclass

from Options import (
    Choice,
    DeathLink,
    DefaultOnToggle,
    FreeText,
    ItemDict,
    LocationSet,
    OptionGroup,
    OptionList,
    PerGameCommonOptions,
    Range,
    Toggle,
)


# === Core Logic Settings ===

class LogicRules(Choice):
    """
    Determines what logic the randomizer uses.
    All Locations Reachable: The randomizer ensures that all locations can be reached. If a location's item is required to beat the game, that item is placed where it can be obtained.
    Beatable Only: The randomizer only ensures the game is beatable. Some locations may be unreachable, and items required to reach those locations will not be placed at them.
    """
    display_name = "Logic Rules"
    option_all_locations_reachable = 0
    option_beatable_only = 1
    default = 0


class ItemPool(Choice):
    """
    Determines the size of the item pool.
    Minimal: Only essential items are included.
    Standard: Normal item pool with standard items.
    Extra: Extra items added for more variety.
    Plentiful: Maximum items for a more relaxed experience.
    """
    display_name = "Item Pool"
    option_minimal = 0
    option_standard = 1
    option_extra = 2
    option_plentiful = 3
    default = 1


# === Completion Requirements ===

class RequiredDungeonCount(Range):
    """
    Determines the number of dungeons that are required (the ones Fi lists).
    This is independent of Dungeon Goal Requirement / Dungeon Goal Count.
    Beating Sky Keep is NOT required.
    Lanayru Mining Facility is beaten when exiting to the Temple of Time.
    Other dungeons are beaten when the Goddess Crest is struck with a Skyward Strike.
    """
    display_name = "Required Dungeon Count"
    range_start = 0
    range_end = 7
    default = 2


class TriforceRequired(DefaultOnToggle):
    """
    If enabled, the three Triforces will be required to open the door to Hylia's Realm at the end.
    """
    display_name = "Triforce Required"


class RequireTriforcePieces(Toggle):
    """
    If enabled, the configured number of Triforce pieces must be collected
    before the goal boss counts for victory.
    """
    display_name = "Require Triforce Pieces"


class RequiredTriforcePieces(Range):
    """
    Number of Triforce pieces required when Require Triforce Pieces is enabled.
    """
    display_name = "Required Triforce Pieces"
    range_start = 0
    range_end = 3
    default = 3


class TriforceShuffle(Choice):
    """
    Choose where Triforces will appear in the game.
    Vanilla: Triforces are placed in their vanilla locations in Sky Keep.
    Sky Keep: Triforces are shuffled only within Sky Keep.
    Anywhere: Triforces are shuffled with all other valid locations in the game.
    """
    display_name = "Triforce Shuffle"
    option_vanilla = 0
    option_sky_keep = 1
    option_anywhere = 2
    default = 2


class GateOfTimeSwordRequirement(Choice):
    """
    Determines the sword needed to open the Gate of Time.
    """
    display_name = "Gate of Time Sword Requirement"
    option_goddess_sword = 0
    option_goddess_longsword = 1
    option_goddess_white_sword = 2
    option_master_sword = 3
    option_true_master_sword = 4
    default = 4


class GateOfTimeDungeonRequirements(Choice):
    """
    Enables dungeon requirements for opening the Gate of Time.
    Required: beating the required dungeons is necessary to open the Gate of Time.
    Unrequired: the Gate of Time can be opened without beating the required dungeons.
    """
    display_name = "Gate of Time Dungeon Requirements"
    option_required = 0
    option_unrequired = 1
    default = 0


class Imp2Skip(DefaultOnToggle):
    """
    If enabled, the requirement to defeat Imprisoned 2 at the end is skipped.
    """
    display_name = "Imp 2 Skip"


class Goal(Choice):
    """
    Determines what the victory condition is for completing the game.
    Defeat Demise: Beat the Horde, Ghirahim 3, and Demise (full endgame).
    Defeat Ghirahim 3: Beat the Horde and Ghirahim 3 (Demise fight is skipped).
    Defeat Horde: Beat the Horde (Ghirahim 3 and Demise are skipped).
    """
    display_name = "Goal"
    option_defeat_demise = 0
    option_defeat_ghirahim3 = 1
    option_defeat_horde = 2
    default = 0


class DungeonGoalRequirement(Toggle):
    """
    If enabled, a specific number of dungeons must be defeated before the goal boss counts.
    Configure the number using Dungeon Goal Count. Fi will tell you how many.
    """
    display_name = "Dungeon Goal Requirement"


class DungeonGoalCount(Range):
    """
    Number of dungeon bosses that must be defeated before the goal boss counts.
    Only used when Dungeon Goal Requirement is enabled.
    Independent of Required Dungeon Count.
    """
    display_name = "Dungeon Goal Count"
    range_start = 0
    range_end = 6
    default = 2


class RequireSkyviewTemple(Toggle):
    """
    If enabled, Skyview Temple is a required dungeon.
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Skyview Temple"


class RequireEarthTemple(Toggle):
    """
    If enabled, Earth Temple is a required dungeon.
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Earth Temple"


class RequireLanayruMiningFacility(Toggle):
    """
    If enabled, Lanayru Mining Facility is a required dungeon.
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Lanayru Mining Facility"


class RequireAncientCistern(Toggle):
    """
    If enabled, Ancient Cistern is a required dungeon.
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Ancient Cistern"


class RequireSandship(Toggle):
    """
    If enabled, Sandship is a required dungeon.
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Sandship"


class RequireFireSanctuary(Toggle):
    """
    If enabled, Fire Sanctuary is a required dungeon.
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Fire Sanctuary"


class RequireSkyKeep(Toggle):
    """
    If enabled, Sky Keep is a required dungeon (even if Include Sky Keep as a Dungeon is off).
    If any dungeon is chosen this way, only the chosen dungeons are required and
    Required Dungeon Count and Include Sky Keep as a Dungeon are ignored.
    """
    display_name = "Require Sky Keep"


class RequireGreg(Toggle):
    """
    If enabled, Greg the Green Rupee must be obtained before the goal boss counts.
    """
    display_name = "Require Greg"


class RequireTim(Toggle):
    """
    If enabled, Tim the Tumbleweed must be obtained before the goal boss counts.
    """
    display_name = "Require Tim"


class RequireAllProgressionItems(Toggle):
    """
    If enabled, all progression items in the item pool must be collected before the goal boss counts.
    """
    display_name = "Require All Progression Items"


class SkipHorde(Toggle):
    """
    If enabled, the requirement to defeat The Horde at the end is skipped.
    Note: This is ignored when Goal is set to Defeat Horde (the horde fight is always required).
    """
    display_name = "Skip Horde"


class SkipGhirahim3(Toggle):
    """
    If enabled, the requirement to defeat Ghirahim 3 at the end is skipped.
    Note: This is ignored when Goal is set to Defeat Ghirahim 3 or Defeat Horde.
    """
    display_name = "Skip Ghirahim 3"

class DemiseCount(Range):
    """
    The number of Demise bosses to fight in the final arena.
    Setting this higher than 1 spawns additional Demise bosses.
    """
    display_name = "Demise Count"
    range_start = 1
    range_end = 10
    default = 1


class ExtraGhirahimSkyview(Range):
    """
    Extra Ghirahim 1 fights in the Skyview Temple boss room.
    They despawn once the first Ghirahim is defeated.
    """
    display_name = "Extra Ghirahim (Skyview Temple)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraGhirahimFireSanctuary(Range):
    """
    Extra Ghirahim 2 fights in the Fire Sanctuary boss room.
    They despawn once the first Ghirahim is defeated.
    """
    display_name = "Extra Ghirahim (Fire Sanctuary)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraMoldarach(Range):
    """
    Extra Moldarach fights in the Lanayru Mining Facility boss room.
    They despawn once the first Moldarach is defeated.
    """
    display_name = "Extra Moldarach (Lanayru Mining Facility)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraStalfosSkyviewFirstVisit(Range):
    """
    Extra Stalfos in the Skyview Temple miniboss room on the first visit.
    """
    display_name = "Extra Stalfos (Skyview Temple, first visit)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraStalfosSkyviewSecondVisit(Range):
    """
    Extra Stalfos in the Skyview Temple boss room on the second visit.
    """
    display_name = "Extra Stalfos (Skyview Temple, second visit)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraStalfosSkyKeep(Range):
    """
    Extra Stalfos in the Sky Keep Courage room.
    """
    display_name = "Extra Stalfos (Sky Keep)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraStalmasterSkyKeep(Range):
    """
    Extra Stalmasters in the Sky Keep Courage room.
    """
    display_name = "Extra Stalmaster (Sky Keep)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraStalmasterAncientCistern(Range):
    """
    Extra Stalmasters in the Ancient Cistern miniboss room.
    """
    display_name = "Extra Stalmaster (Ancient Cistern)"
    range_start = 0
    range_end = 10
    default = 0


class ExtraDarkLizalfos(Range):
    """
    Extra Dark Lizalfos in the Fire Sanctuary room.
    """
    display_name = "Extra Dark Lizalfos (Fire Sanctuary)"
    range_start = 0
    range_end = 10
    default = 0


# === Randomization Settings ===

class GratitudeCrystalShuffle(Toggle):
    """Shuffle gratitude crystals into the item pool."""
    display_name = "Gratitude Crystal Shuffle"

class StaminaFruitShuffle(Toggle):
    """Shuffle stamina fruits into the item pool."""
    display_name = "Stamina Fruit Shuffle"

class NpcClosetShuffle(Toggle):
    """Shuffle NPC closets."""
    display_name = "NPC Closet Shuffle"

class PotShuffle(Toggle):
    """Shuffle pots. Breaking a pot can give a randomized item."""
    display_name = "Pot Shuffle"

class PumpkinShuffle(Toggle):
    """Shuffle pumpkins. Breaking a pumpkin in the Skyloft pumpkin patches or at Lumpy Pumpkin can give a randomized item."""
    display_name = "Pumpkin Shuffle"

class BarrelShuffle(Toggle):
    """Shuffle barrels. Breaking a barrel can give a randomized item. The exploding barrels in the Sand Sea are not included."""
    display_name = "Barrel Shuffle"

class TreeShuffle(Toggle):
    """Shuffle small trees (Bamboo). Cutting a small tree can give a randomized item."""
    display_name = "Small Tree Shuffle"

class SignShuffle(Toggle):
    """Shuffle signs (Kanban). Cutting a sign can give a randomized item. Once the item has been collected, the sign drops nothing."""
    display_name = "Sign Shuffle"

class GrassShuffle(Choice):
    """Shuffle grass. Cutting grass can give a randomized item.

    Off: Grass drops only vanilla items and nothing is sent to the server.
    Bundles: One item per grass patch. Each patch is one location.
    Blades: Every blade in every grass patch drops its own item and is its own location.
    Choose Random in the sshd-rando GUI to have it pick one of these when the YAML is generated."""
    display_name = "Grass Shuffle"
    option_off = 0
    option_bundles = 1
    option_blades = 2
    default = 0
    # Backward compatibility with the old on/off toggle
    alias_false = 0  # false -> off
    alias_true = 1   # true -> bundles

class HiddenItemShuffle(Toggle):
    """Shuffle hidden items."""
    display_name = "Hidden Item Shuffle"

class RupeeShuffle(Choice):
    """Shuffle rupees with varying difficulty."""
    display_name = "Rupee Shuffle"
    option_vanilla = 0
    option_beginner = 1
    option_intermediate = 2
    option_advanced = 3
    default = 0

class GoddessChestShuffle(Toggle):
    """Shuffle goddess chests."""
    display_name = "Goddess Chest Shuffle"

class GoddessChestUnlock(Choice):
    """Controls how goddess chests are unlocked.

    Locked Until Struck: Chests are activated by striking their goddess cube (vanilla).
    Unlocked After Goddess Sword: All goddess chests are activated once you obtain the Goddess Sword.
    Unlocked From Start: All goddess chests are activated from the start of the game."""
    display_name = "Goddess Chest Unlock"
    option_locked_until_struck = 0
    option_unlocked_after_goddess_sword = 1
    option_unlocked_from_start = 2
    default = 0

class DecoupleGoddessCubesAndChests(Toggle):
    """Decouple goddess cubes from goddess chests.

    When enabled, striking a goddess cube gives a randomized item (each cube becomes a location).
    If Goddess Chest Unlock is Locked Until Struck, striking a cube also still activates its chest.
    When disabled, cubes only activate their chest (or do nothing if chests are already unlocked)."""
    display_name = "Decouple Goddess Cubes and Chests"

class TrialTreasureShuffle(Range):
    """Number of trial treasures to shuffle (0-10)."""
    display_name = "Trial Treasure Shuffle"
    range_start = 0
    range_end = 10
    default = 0

class TadtoneShuffle(Toggle):
    """Shuffle tadtones."""
    display_name = "Tadtone Shuffle"

class GossipStoneTreasureShuffle(Toggle):
    """Shuffle gossip stone treasures."""
    display_name = "Gossip Stone Treasure Shuffle"

class SmallKeyShuffle(Choice):
    """Where small keys can appear."""
    display_name = "Small Keys In The Pool"
    option_vanilla = 0
    option_own_region = 1
    option_overworld = 2
    option_anywhere = 3
    option_removed = 4
    alias_keysy = 4  # Backward compatibility
    default = 1


class KeyRingsInPool(Toggle):
    """Replace dungeon small keys with one key ring per dungeon."""
    display_name = "Key Rings In The Pool"


class SkeletonKeyInPool(Toggle):
    """Replace all dungeon small keys with one skeleton key."""
    display_name = "Skeleton Key In The Pool"

class BossKeyShuffle(Choice):
    """Where boss keys can appear."""
    display_name = "Boss Key Shuffle"
    option_vanilla = 0
    option_own_dungeon = 1
    option_any_dungeon = 2
    option_own_region = 3
    option_overworld = 4
    option_anywhere = 5
    option_removed = 6
    alias_keysy = 6  # Backward compatibility
    default = 1

class MapShuffle(Choice):
    """Where dungeon maps can appear."""
    display_name = "Map Shuffle"
    option_vanilla = 0
    option_own_dungeon_restricted = 1
    option_own_dungeon_unrestricted = 2
    option_any_dungeon = 3
    option_own_region = 4
    option_overworld = 5
    option_anywhere = 6
    default = 0

class RandomizeEntrances(Toggle):
    """
    Randomize dungeon entrances and major area connections.
    """
    display_name = "Randomize Entrances"


class RandomizeDungeons(Toggle):
    """
    Randomize dungeon entrances only.
    """
    display_name = "Randomize Dungeons"


class RandomizeTrials(Toggle):
    """
    Randomize Silent Realm trial entrances.
    """
    display_name = "Randomize Trials"


class RandomizeDoorEntrances(Toggle):
    """
    Randomize door entrances (interior and overworld doors).
    """
    display_name = "Randomize Door Entrances"


class DecoupleSkykeepLayout(Toggle):
    """
    Randomize the layout/order of Sky Keep rooms.
    """
    display_name = "Randomize Sky Keep Layout"


class RandomizeInteriorEntrances(Toggle):
    """
    Randomize interior building entrances.
    """
    display_name = "Randomize Interior Entrances"


class RandomizeGateOfTime(Toggle):
    """
    Randomize the Gate of Time entrance.
    The Gate of Time connection (Sealed Grounds to Temple of Hylia) will be shuffled
    into the entrance pool. Requires Randomize Entrances to be enabled.
    """
    display_name = "Randomize Gate of Time"


class RandomizeOverworldEntrances(Toggle):
    """
    Randomize overworld region entrances.
    """
    display_name = "Randomize Overworld Entrances"


class DecoupleEntrances(Toggle):
    """
    Decouple forward and return entrances (entrances are no longer guaranteed to return you to where you came from).
    """
    display_name = "Decouple Entrances"


class DecopleDoubleDoors(Toggle):
    """
    Decouple left and right double doors so they can lead to different locations.
    """
    display_name = "Decouple Double Doors"


# === Starting Inventory ===

class StartingTablets(Range):
    """
    Number of tablets (Ruby, Amber, Emerald) to start with.
    """
    display_name = "Starting Tablets"
    range_start = 0
    range_end = 3
    default = 0


class StartingSword(Choice):
    """
    Which sword to start with.
    """
    display_name = "Starting Sword"
    option_no_sword = 0
    option_practice_sword = 1
    option_goddess_sword = 2
    option_goddess_longsword = 3
    option_goddess_white_sword = 4
    option_master_sword = 5
    option_true_master_sword = 6
    default = 1


class CustomStartingItems(ItemDict):
    """
    Add custom items to starting inventory as a YAML dictionary.
    Format: {"Item Name": count, "Another Item": count}
    Leave empty {} for no custom items.
    See Available_Starting_Items.yaml for all available items.
    """
    display_name = "Custom Starting Items"
    default = {}


class RandomStartingStatues(Toggle):
    """
    Randomize which bird statue is unlocked at the start for each surface region.
    Has no effect on which statues are unlocked when Bird Statues Need to be Unlocked is enabled (use Start with a Bird Statue in Each Region instead).
    """
    display_name = "Random Starting Statues"


class RandomStartingSpawn(Choice):
    """
    Randomize where you start the game.
    """
    display_name = "Randomize Starting Spawn"
    option_vanilla = 0
    option_anywhere = 1
    default = 0


class LimitStartingSpawn(Toggle):
    """
    If enabled with Randomize Starting Spawn, limit spawn to regions where you have starting tablets.
    """
    display_name = "Limit Starting Spawn"


class RandomStartingItemCount(Range):
    """
    Number of additional random items to start with from the item pool.
    """
    display_name = "Random Starting Item Count"
    range_start = 0
    range_end = 6
    default = 0


class PeatriceConversations(Range):
    """
    How many times you need to talk to Peatrice before she calls you darling and you can start Peater's quest.
    """
    display_name = "Peatrice Conversations"
    range_start = 0
    range_end = 6
    default = 0


# === Quality of Life ===

class OpenLakeFloria(Choice):
    """
    Controls the Lake Floria gate.
    Vanilla: You must climb the Great Tree, talk to Yerbal, and open the gates with the Goddess Sword.
    Yerbal: You must climb the Great Tree and talk to Yerbal to enter Lake Floria.
    Open: The Lake Floria gates are open from the start.
    """
    display_name = "Open Lake Floria Gate"
    option_vanilla = 0
    option_yerbal = 1
    option_open = 2
    default = 2


class OpenThunderhead(DefaultOnToggle):
    """
    If enabled, the Thunderhead is open from the start.
    """
    display_name = "Open Thunderhead"


class OpenEarthTemple(Choice):
    """
    Controls the Earth Temple door.
    Open: The Earth Temple door is open from the start.
    Shuffle Eldin: Collect all Earth Temple Key Pieces, shuffled within the Eldin Volcano region.
    Shuffle Anywhere: Collect all Earth Temple Key Pieces, shuffled anywhere.
    """
    display_name = "Open Earth Temple"
    option_open = 0
    option_shuffle_eldin = 1
    option_shuffle_anywhere = 2
    default = 0


class OpenLmf(Choice):
    """
    Controls the Lanayru Mining Facility.
    Nodes: You must activate each of the 3 nodes and the main node to raise the facility.
    Main Node: You must activate the main node to raise the facility.
    Open: The Lanayru Mining Facility is raised from the start.
    """
    display_name = "Open Lanayru Mining Facility"
    option_nodes = 0
    option_main_node = 1
    option_open = 2
    default = 2


class OpenBatraeuxShed(Toggle):
    """
    If enabled, Batreaux's Shed is open from the start.
    """
    display_name = "Open Batreaux Shed"


class SkipSkykeepDoorCutscene(DefaultOnToggle):
    """
    If enabled, skip the Sky Keep door opening cutscene.
    """
    display_name = "Skip Sky Keep Door Cutscene"


class SkipHarpPlaying(Toggle):
    """Skip harp playing mini-games."""
    display_name = "Skip Harp Playing"


class SkipMiscCutscenes(Toggle):
    """Skip miscellaneous small cutscenes."""
    display_name = "Skip Misc Cutscenes"


# === Difficulty Settings ===

class NoSpoilerLog(Toggle):
    """
    If enabled, no spoiler log will be generated.
    """
    display_name = "No Spoiler Log"


class EmptyUnreachableLocations(Toggle):
    """
    If enabled, locations that are unreachable will contain junk items.
    """
    display_name = "Empty Unreachable Locations"


class DamageMultiplier(Choice):
    """
    Multiplier for damage taken.
    """
    display_name = "Damage Multiplier"
    option_half = 0
    option_normal = 1
    option_double = 2
    option_quadruple = 3
    option_ohko = 4
    default = 1


# === Item Pool Settings ===

class AddJunkItems(Toggle):
    """
    If enabled, add extra junk items to the item pool (rupees, treasures, etc.).
    """
    display_name = "Add Junk Items"


class JunkItemRate(Range):
    """
    Percentage of junk items to add to the pool (if Add Junk Items is enabled).
    """
    display_name = "Junk Item Rate"
    range_start = 0
    range_end = 100
    default = 50


class ProgressiveItems(DefaultOnToggle):
    """
    If enabled, items with multiple tiers (Sword, Beetle, Bow, etc.) will be progressive.
    """
    display_name = "Progressive Items"


class MusicRandomization(Choice):
    """
    Randomize background music throughout the game.
    
    - Vanilla: No music shuffling
    - Shuffled: Background music randomly shuffled
    - Shuffled (Limit Vanilla): Minimize unchanged tracks
    """
    display_name = "Music Randomization"
    option_vanilla = 0
    option_shuffled = 1
    option_shuffled_limit_vanilla = 2
    default = 0


class CutoffGameOverMusic(Toggle):
    """
    If music randomization places a very long song as the game over music,
    this will cut it off after a reasonable duration instead of playing the entire song.
    """
    display_name = "Cutoff Game Over Music"


# === Advanced Randomization ===

class EnableBackInTime(Toggle):
    """
    If enabled, the Back in Time (BiT) glitch can be performed from the Wii version.
    """
    display_name = "Enable Back in Time (BiT)"


class UndergroundRupeeShufle(Toggle):
    """
    If enabled, rupees found in the underground will be shuffled.
    """
    display_name = "Underground Rupee Shuffle"


class BeedleShopShuffle(Choice):
    """
    Controls what items appear in Beedle's Airshop.
    
    Vanilla: Beedle sells his normal items (not randomized).
    Junk Only: Beedle locations are randomized but only contain junk/filler items.
    Randomized: Beedle locations are fully randomized with any items.
    
    NOTE: Items belonging to other players in multiworld cannot currently be
    detected when purchased from Beedle. In 'randomized' and 'junk_only'
    modes, only your own items will appear at Beedle locations.
    """
    display_name = "Beedle's Airshop Shuffle"
    option_vanilla = 0
    option_junk_only = 1
    option_randomized = 2
    default = 2
    # Backward compatibility with old boolean format
    alias_false = 0  # false -> vanilla
    alias_true = 2   # true -> randomized


class RandomBottleContents(Toggle):
    """
    If enabled, bottle contents will be randomized instead of following the vanilla layout.
    """
    display_name = "Random Bottle Contents"


class RandomizeShopPrices(Toggle):
    """
    If enabled, all shop prices will be randomized.
    """
    display_name = "Randomize Shop Prices"


class AmmoAvailability(Choice):
    """
    Determines how ammo is distributed in the game.
    """
    display_name = "Ammo Availability"
    option_scarce = 0
    option_vanilla = 1
    option_useful = 2
    option_plentiful = 3
    default = 3


class BossKeyPuzzles(Choice):
    """
    Determines boss key puzzle orientation when attempting to open boss doors.
    """
    display_name = "Boss Key Puzzles"
    option_correct_orientation = 0
    option_vanilla_orientation = 1
    option_random_orientation = 2
    default = 1


class MinigameDifficulty(Choice):
    """
    Determines the difficulty of minigames.
    """
    display_name = "Minigame Difficulty"
    option_guaranteed_win = 0
    option_easy = 1
    option_vanilla = 2
    option_hard = 3
    default = 1


class TrapMode(Choice):
    """
    Determines how many items are replaced with traps.
    """
    display_name = "Trap Mode"
    option_no_traps = 0
    option_trapish = 1
    option_trapsome = 2
    option_traps_o_plenty = 3
    option_traptacular = 4
    default = 0


class TrappableItems(Choice):
    """
    Determines which items can be trapped.
    """
    display_name = "Trappable Items"
    option_major_items = 0
    option_non_major_items = 1
    option_any_items = 2
    default = 0


# === Trap Types ===

class BurnTraps(DefaultOnToggle):
    """
    If enabled, traps that set you on fire can appear.
    """
    display_name = "Burn Traps"


class CurseTraps(DefaultOnToggle):
    """
    If enabled, traps that curse you (prevent item usage) can appear.
    """
    display_name = "Curse Traps"


class NoiseTraps(DefaultOnToggle):
    """
    If enabled, traps that create excessive noise can appear.
    """
    display_name = "Noise Traps"


class GrooseTraps(Toggle):
    """
    If enabled, traps that spawn Groose can appear (not in Silent Realms).
    """
    display_name = "Groose Traps"


class HealthTraps(Toggle):
    """
    If enabled, traps that reduce health to 1 can appear.
    """
    display_name = "Health Traps"


class TeleportTraps(Toggle):
    """
    If enabled, traps that teleport you to a random stage you have previously visited can appear.
    The teleport happens once you close the textbox.
    """
    display_name = "Teleport Traps"


class TeleportTrapDuration(Range):
    """
    How many seconds you stay in the teleported-to stage before being teleported back.
    0 means you are never teleported back.
    """
    display_name = "Teleport Trap Duration (Seconds)"
    range_start = 0
    range_end = 60
    default = 0


# === Advanced Options ===

class FullWalletUpgrades(Toggle):
    """
    If enabled, all wallet upgrades are available for purchase.
    """
    display_name = "Full Wallet Upgrades"


class ChestTypeMatchesContents(Choice):
    """
    Determines whether chest appearance matches their contents.
    """
    display_name = "Chest Type Matches Contents"
    option_off = 0
    option_only_dungeon_items = 1
    option_all_contents = 2
    default = 2


class RandomTrialObjectPositions(Choice):
    """
    Controls whether and how object positions in Silent Realm trials are randomized.
    """
    display_name = "Random Trial Object Positions"
    option_none = 0
    option_simple = 1
    option_advanced = 2
    option_full = 3
    default = 0


class UpgradedSkywardStrike(DefaultOnToggle):
    """
    If enabled, Skyward Strike will have upgrades available.
    """
    display_name = "Upgraded Skyward Strike"


class FasterAirMeterDepletion(Toggle):
    """
    If enabled, the air meter depletes faster when swimming.
    """
    display_name = "Faster Air Meter Depletion"


class UnlockAllGroosenatorDestinations(Toggle):
    """
    If enabled, all Groosenator destinations are unlocked from the start.
    """
    display_name = "Unlock All Groosenator Destinations"


class SmallKeysInFancyChests(Toggle):
    """
    If enabled with Chest Type Matches Contents, small keys will appear in fancy chests instead of blue chests.
    """
    display_name = "Small Keys in Fancy Chests"


class AllowFlyingAtNight(Toggle):
    """
    If enabled, you can call your Loftwing and fly in The Sky at night.
    """
    display_name = "Allow Flying at Night"


class RandomizeLoftwing(Choice):
    """
    Controls whether Loftwing is unlocked at game start (storyflag 27).
    Off: Start with Loftwing unlocked.
    On: Loftwing is not unlocked at start and is randomized into the item pool.
    Random: Randomly choose Off or On during seed generation.
    """
    display_name = "Start with Loftwing"
    option_off = 0
    option_on = 1
    default = "random"


class BirdStatuesGiveItems(Toggle):
    """
    If enabled, every Bird Statue becomes a check. Unlocking a Bird Statue for the first time gives an item.
    This does not gate the statues: unless Bird Statues Need to be Unlocked is also enabled, every statue can still be dropped down to as normal.
    """
    display_name = "Bird Statues Give Items"


class BirdStatuesNeedUnlock(Toggle):
    """
    If enabled, each Bird Statue has its own unlock item that is added to the item pool, including the Sealed Grounds, Volcano Entrance and Lanayru Mine Entry statues.
    Until its unlock item is obtained you cannot drop down to that statue from the sky, but you can still use it to fly up to the sky.
    No statue is unlocked for free: the only ones you start with are the ones given by Start with a Bird Statue in Each Region.
    """
    display_name = "Bird Statues Need to be Unlocked"


class StartWithRegionBirdStatues(Toggle):
    """
    Only has an effect when Bird Statues Need to be Unlocked is enabled.
    If enabled, you start with exactly one unlocked Bird Statue in each of Faron, Eldin and Lanayru.
    Those statues are removed from the item pool.
    If disabled, no Bird Statue is unlocked at the start.
    """
    display_name = "Start with a Bird Statue in Each Region"


class NaturalNightConnections(DefaultOnToggle):
    """
    If enabled, nighttime-only checks are only accessible via natural night connections in the overworld.
    """
    display_name = "Require Natural Night Connections"


class DungeonsIncludeSkyKeep(Toggle):
    """
    If enabled, Sky Keep can be selected as a required dungeon.
    """
    display_name = "Include Sky Keep as a Dungeon"


class EmptyUnrequiredDungeons(DefaultOnToggle):
    """
    If enabled, unrequired dungeons will be barren (empty of progression items).
    """
    display_name = "Barren Unrequired Dungeons"


class LanaryuCavesKeys(Choice):
    """
    Separate control for small keys in the Lanayru Caves.
    """
    display_name = "Lanayru Caves Small Keys"
    option_vanilla = 0
    option_overworld = 1
    option_anywhere = 2
    option_removed = 3
    default = 3


# === Quality of Life Shortcuts ===

class ShortcutIosBridgeComplete(Toggle):
    """
    If enabled, the Isle of Songs bridge puzzle is solved from the start.
    """
    display_name = "Isle of Songs Bridge Complete"


class ShortcutSpiralLogToBtt(Toggle):
    """
    If enabled, the log between Sealed Grounds Spiral and Behind the Temple is pushed down.
    """
    display_name = "Sealed Spiral Log to Behind the Temple"


class ShortcutLogNearMachi(Toggle):
    """
    If enabled, logs near Faron Woods entry are pushed down.
    """
    display_name = "Faron Woods Logs near Entry"


class ShortcutFaronLogToFloria(Toggle):
    """
    If enabled, the log from Faron Woods to after Lake Floria is pushed down.
    """
    display_name = "Faron Woods Log to Lake Floria"


class ShortcutDeepWoodsLogBeforeTightrope(Toggle):
    """
    If enabled, the log before Deep Woods tightrope is pushed down.
    """
    display_name = "Deep Woods Log before Tightrope"


class ShortcutDeepWoodsLogBeforeTemple(Toggle):
    """
    If enabled, the log before Deep Woods temple is pushed down.
    """
    display_name = "Deep Woods Log before Temple"


class ShortcutEldinEntranceBoulder(Toggle):
    """
    If enabled, the boulder at Eldin Volcano entrance is blown up.
    """
    display_name = "Eldin Volcano Entrance Boulder"


class ShortcutEldinAscentBoulder(Toggle):
    """
    If enabled, the boulder near Volcano Ascent is blown up.
    """
    display_name = "Eldin Volcano Boulder near Ascent"


class ShortcutVsFlames(Toggle):
    """
    If enabled, flames in Volcano Summit are removed.
    """
    display_name = "Volcano Summit Flames"


class ShortcutLanayruBars(Toggle):
    """
    If enabled, bars separating Lanayru Desert from Stone Cache are raised.
    """
    display_name = "Lanayru Desert Bars near Stone Cache"


class ShortcutWestWallMinecart(Toggle):
    """
    If enabled, minecart on West Wall is pushed down.
    """
    display_name = "Lanayru Desert Minecart on West Wall"


class ShortcutSandOasisMinecart(Toggle):
    """
    If enabled, minecart in Sand Oasis is pushed down.
    """
    display_name = "Lanayru Desert Minecart in Sand Oasis"


class ShortcutMinecartBeforeCaves(Toggle):
    """
    If enabled, minecart before Lanayru Caves is pushed down.
    """
    display_name = "Lanayru Desert Minecart before Caves"


class ShortcutSkyviewBoards(Toggle):
    """
    If enabled, wooden boards in Skyview Temple are destroyed.
    """
    display_name = "Skyview Temple Boarded Shortcut"


class ShortcutSkyviewBars(Toggle):
    """
    If enabled, bars before Skyview Temple boss door are raised.
    """
    display_name = "Skyview Temple Bars before Boss Door"


class ShortcutEarthTempleBridge(Toggle):
    """
    If enabled, the bridge in Earth Temple main room is raised.
    """
    display_name = "Earth Temple Pegs Bridge"


class ShortcutLmfWindGates(Toggle):
    """
    If enabled, wind gates in Lanayru Mining Facility hub are raised.
    """
    display_name = "Lanayru Mining Facility Wind Gates"


class ShortcutLmfBoxes(Toggle):
    """
    If enabled, pushable boxes in Lanayru Mining Facility are pushed.
    """
    display_name = "Lanayru Mining Facility Pushable Boxes"


class ShortcutLmfBarsToWestSide(Toggle):
    """
    If enabled, bars to west side in Lanayru Mining Facility are raised.
    """
    display_name = "Lanayru Mining Facility Bars to West Side"


class ShortcutAcBridge(Toggle):
    """
    If enabled, the bridge to basement in Ancient Cistern is extended.
    """
    display_name = "Ancient Cistern Bridge to Basement"


class ShortcutAcWaterVents(Toggle):
    """
    If enabled, water vents in Ancient Cistern are opened.
    """
    display_name = "Ancient Cistern Water Vents"


class ShortcutSandshipWindows(Toggle):
    """
    If enabled, windows below life boat in Sandship are opened.
    """
    display_name = "Sandship Windows below Life Boat"


class ShortcutSandshipBrigBars(Toggle):
    """
    If enabled, bars before brig in Sandship are raised.
    """
    display_name = "Sandship Bars before Brig"


class ShortcutFsOutsideBars(Toggle):
    """
    If enabled, bars between outdoor bridges in Fire Sanctuary are raised.
    """
    display_name = "Fire Sanctuary Bars between Outdoor Bridges"


class ShortcutFsLavaFlow(Toggle):
    """
    If enabled, lava river at end of Fire Sanctuary is flowing.
    """
    display_name = "Fire Sanctuary Skip Lava Flow"


class ShortcutSkyKeepSvtRoomBars(Toggle):
    """
    If enabled, bars in Skyview Temple room in Sky Keep are raised.
    """
    display_name = "Sky Keep Bars in Skyview Temple Room"


class ShortcutSkyKeepFsRoomLowerBars(Toggle):
    """
    If enabled, lower bars in Fire Sanctuary room in Sky Keep are raised.
    """
    display_name = "Sky Keep Lower Bars in Fire Sanctuary Room"


class ShortcutSkyKeepFsRoomUpperBars(Toggle):
    """
    If enabled, upper bars in Fire Sanctuary room in Sky Keep are raised.
    """
    display_name = "Sky Keep Upper Bars in Fire Sanctuary Room"


# === Logic Tricks/Advanced Options ===

class LogicEarlyLakeFloria(Toggle):
    """
    If enabled, you may need to enter Lake Floria using jumpslash tricks.
    """
    display_name = "Early Lake Floria Jumpslash"


class LogicBeedlesIslandCageChestDive(Toggle):
    """
    If enabled, you may need to skydive into cage on Beedle's Island.
    """
    display_name = "Beedle's Island Cage Chest Dive"


class LogicVolcanicIslandDive(Toggle):
    """
    If enabled, you may need to skydive onto Volcanic Island.
    """
    display_name = "Volcanic Island Dive"


class LogicEastIslandDive(Toggle):
    """
    If enabled, you may need to skydive onto archway inside Thunderhead.
    """
    display_name = "Inside the Thunderhead East Island Dive"


class LogicAdvancedLizalfosCombat(Toggle):
    """
    If enabled, you may need to defeat Lizalfos with bombs or bow only.
    """
    display_name = "Advanced Lizalfos Combat"


class LogicLongRangedSkywardStrikes(Toggle):
    """
    If enabled, you may need to perform long-ranged Skyward Strikes.
    """
    display_name = "Long Ranged Skyward Strikes"


class LogicGravestoneJump(Toggle):
    """
    If enabled, you may need to jump on gravestones to reach Batreaux's door.
    """
    display_name = "Gravestone Jump"


class LogicWaterfallCaveJump(Toggle):
    """
    If enabled, you may need to dive and skydive to enter Waterfall Cave.
    """
    display_name = "Waterfall Cave Jump"


class LogicBirdNestItemFromBeedlesShop(Toggle):
    """
    If enabled, you may need to access Bird's Nest using Beedle's Airshop.
    """
    display_name = "Bird's Nest from Beedle's Airshop"


class LogicBeedlesShopWithBombs(Toggle):
    """
    If enabled, you may need to use bomb explosions to hit Beedle's shop bell.
    """
    display_name = "Beedle's Airshop with Bombs"


class LogicStutterSprint(Toggle):
    """
    If enabled, you may need to use stuttersprint to cross quicksand or slopes.
    """
    display_name = "Stutter Sprinting"


class LogicPreciseBeetle(Toggle):
    """
    If enabled, you may need to precisely control Beetle for distant checks.
    """
    display_name = "Precise Beetle Flying"


class LogicPreciseBombThrows(Toggle):
    """
    If enabled, you may need to time bomb throws for switches or targets.
    """
    display_name = "Precise Bomb Throws"


class LogicPreciseFalls(Toggle):
    """
    If enabled, you may need to make precise adjustments when falling from a high place
    to avoid or take less damage (e.g. landing on the frog's head when diving into the
    frog's mouth in Fire Sanctuary).
    """
    display_name = "Precise Falls"


class LogicFaronWoodsWithGroosenator(Toggle):
    """
    If enabled, you may need to use Groosenator to unlock Flooded Faron Woods statues.
    """
    display_name = "Faron Woods with Groosenator"


class LogicItemlessFirstTimeshift(Toggle):
    """
    If enabled, you may need to activate first Lanayru Mine timeshift stone without items.
    """
    display_name = "Itemless First Timeshift Stone"


class LogicStaminaPotionThroughSinkSand(Toggle):
    """
    If enabled, you may need to use stamina potion to traverse sink sand.
    """
    display_name = "Stamina Potion through Sink Sand"


class LogicBrakeslide(Toggle):
    """
    If enabled, you may need to use brakeslide glitch.
    """
    display_name = "Brakesliding"


class LogicLanayruMineQuickBomb(Toggle):
    """
    If enabled, you may need to use Bomb Bag in Lanayru Mine.
    """
    display_name = "Lanayru Mine Quick Bomb"


class LogicTotSkipBrakeslide(Toggle):
    """
    If enabled, you may need to brakeslide to reach east Lanayru Desert from Temple of Time.
    """
    display_name = "Temple of Time Skip Brakeslide"


class LogicTotSlingshot(Toggle):
    """
    If enabled, you may need to use Slingshot to activate Temple of Time timeshift stone.
    """
    display_name = "Temple of Time Precise Slingshot"


class LogicFireNodeWithoutHookBeetle(Toggle):
    """
    If enabled, you may need to activate Fire Node without Hook Beetle.
    """
    display_name = "Activate Fire Node without Hook Beetle"


class LogicCactusBombWhip(Toggle):
    """
    If enabled, you may need to use Whip to pick bombs from cacti.
    """
    display_name = "Whip Bomb Flowers off Cacti"


class LogicSkippersRetreatFastClawshots(Toggle):
    """
    If enabled, you may need to use Clawshots to stun Deku Baba in Skipper's Retreat.
    """
    display_name = "Skipper's Retreat Fast Clawshots"


class LogicSkyviewSpiderRoll(Toggle):
    """
    If enabled, you may need to roll next to Skultullas in Skyview Temple.
    """
    display_name = "Skyview Temple Spider Roll"


class LogicSkyviewCoiledRupeeJump(Toggle):
    """
    If enabled, you may need to jump-slash for Coiled Branch rupee in Skyview Temple.
    """
    display_name = "Skyview Coiled Rupee Jump"


class LogicSkyviewPreciseSlingshot(Toggle):
    """
    If enabled, you may need to use Slingshot to hit crystal in Skyview Temple.
    """
    display_name = "Skyview Temple Precise Slingshot"


class LogicEarthTempleKeeseSkywardStrike(Toggle):
    """
    If enabled, you may need to use long-range Skyward Strike on Keese in Earth Temple.
    """
    display_name = "Earth Temple Keese Skyward Strike"


class LogicEarthTempleSlopeStuttersprint(Toggle):
    """
    If enabled, you may need to use stuttersprint on Earth Temple slope.
    """
    display_name = "Earth Temple Slope Stuttersprint"


class LogicEarthTempleBomblessScaldera(Toggle):
    """
    If enabled, you may need to defeat Scaldera without Bomb Bag.
    """
    display_name = "Earth Temple Bomb Flower Scaldera"


class LogicLmfWhipSwitch(Toggle):
    """
    If enabled, you may need to use Whip to flip lever in Lanayru Mining Facility.
    """
    display_name = "Lanayru Mining Facility Whip Switch"


class LogicLmfCeilingPreciseSlingshot(Toggle):
    """
    If enabled, you may need to use Slingshot to hit timeshift stone in Lanayru Mining Facility.
    """
    display_name = "Lanayru Mining Facility Precise Slingshot"


class LogicLmfWhipTimeshiftStone(Toggle):
    """
    If enabled, you may need to use Whip to hit timeshift stone in Lanayru Mining Facility.
    """
    display_name = "Lanayru Mining Facility Whip Timeshift Stone"


class LogicLmfMinecartJump(Toggle):
    """
    If enabled, you may need to jump onto minecart in Lanayru Mining Facility.
    """
    display_name = "Lanayru Mining Facility Ride on Minecart"


class LogicLmfBellowslessMoldarach(Toggle):
    """
    If enabled, you may need to defeat Moldarach without Gust Bellows.
    """
    display_name = "Lanayru Mining Facility Moldarach without Gust Bellows"


class LogicAcLeverJumpTrick(Toggle):
    """
    If enabled, you may need to jump down to flip waterfall lever in Ancient Cistern.
    """
    display_name = "Ancient Cistern Lever Jump"


class LogicAcChestAfterWhipHooksJump(Toggle):
    """
    If enabled, you may need to jump for chest in Ancient Cistern.
    """
    display_name = "Ancient Cistern Chest after Whip Hooks Jump"


class LogicSandshipJumpToStern(Toggle):
    """
    If enabled, you may need to sidehop to Sandship stern.
    """
    display_name = "Sandship Jump to Stern"


class LogicSandshipItemlessSpume(Toggle):
    """
    If enabled, you may need to get past Spume in Sandship without items.
    """
    display_name = "Sandship Itemless Spume"


class LogicSandshipNoCombinationHint(Toggle):
    """
    If enabled, you may need to open Sandship combination lock without hint.
    """
    display_name = "Sandship No Combination Hint"


class LogicFsPillarJump(Toggle):
    """
    If enabled, you may need to jump around pillars on broken bridge in Fire Sanctuary.
    """
    display_name = "Fire Sanctuary Pillar Jump"


class LogicFsPracticeSwordGhirahim2(Toggle):
    """
    If enabled, you may need to defeat Ghirahim 2 with Practice Sword.
    """
    display_name = "Fire Sanctuary Ghirahim 2 with Practice Sword"


class LogicPresentBowSwitches(Toggle):
    """
    If enabled, you may need to hit Bow switches in present with barbed wire.
    """
    display_name = "Present Bow Switch Shots"


class LogicSkyKeepVineClip(Toggle):
    """
    If enabled, you may need to clip through vines in Sky Keep.
    """
    display_name = "Sky Keep Vine Clip"


# === Cosmetic Options ===

class TunicSwap(Toggle):
    """
    If enabled, Link wears his Skyloft outfit instead of green knight uniform.
    """
    display_name = "Tunic Swap"


class LightningSkywardStrike(Toggle):
    """
    If enabled, Skyward strikes have lightning effects at all times.
    """
    display_name = "Lightning Skyward Strike"


class StarrySky(Toggle):
    """
    If enabled, stars appear in the sky during day and night.
    """
    display_name = "Starry Skies"


class RemoveEnemyMusic(Toggle):
    """
    If enabled, enemy drums won't interrupt background music.
    """
    display_name = "Remove Enemy Music"


class TextShuffle(Choice):
    """
    Shuffles in-game text for a chaotic experience. All non-Latin languages are excluded.
    - Off: All text is normal.
    - Baby: English text is shuffled, but shop text and important functional text is left intact.
    - Crazy: All English text is shuffled in sentences/paragraphs to maintain some readability.
    - Extreme: All English text is fully shuffled.
    - European Extreme: Text from all Latin-script languages is shuffled in sentences/paragraphs.
    - Psychopath: Text from all Latin-script languages is fully shuffled.
    """
    display_name = "Text Shuffle"
    option_off = 0
    option_baby = 1
    option_crazy = 2
    option_extreme = 3
    option_european_extreme = 4
    option_psychopath = 5
    default = 0


class UseAlternativeLogo(Toggle):
    """
    If enabled, the alternative Archipelago logo is used on the title screen
    and credits instead of the default Archipelago logo.
    """
    display_name = "Use Alternative Logo"


class ArchipelagoItemModel(Choice):
    """
    Controls which 3D model is used for items from other Archipelago worlds.
    - Letter: Uses the vanilla Cawlin's Letter model.
    - Archipelago Logo: Uses a custom Archipelago logo model.
    - Unofficial Archipelago Logo: Uses a custom unofficial Archipelago logo model.
    """
    display_name = "Archipelago Item Model"
    option_letter = 0
    option_archipelago_logo = 1
    option_unofficial_archipelago_logo = 2
    default = 1


class ItemTextboxMode(Choice):
    """
    Which items skip their textbox (and pop up above Link's head instead).
    Off: Every item shows its textbox.
    Rupees: Only Rupees skip their textbox.
    All Filler Items: Filler items, including Rupees, skip their textbox.
    All Non-Important: Only progression, key and progressive items show a textbox.
    All: No items show a textbox. This may cause issues.
    """
    display_name = "Item Textbox Mode"
    option_off = 0
    option_rupees = 1
    option_all_filler = 2
    option_all_non_important = 3
    option_all = 4
    default = 2


class SpawnHearts(Toggle):
    """
    If enabled, hearts can spawn from defeated enemies, broken pots/barrels,
    cut grass, and digging spots.
    If disabled, hearts will not spawn from any of these sources.
    """
    display_name = "Spawn Hearts"
    default = 1


class Language(Choice):
    """
    Sets the in-game language used for the randomized game.
    - Dutch: Incomplete.
    - English (GB): Complete.
    - English (US): Complete.
    - French (FR): Incomplete.
    - French (US): Incomplete.
    - German: Mostly complete.
    - Italian: Incomplete.
    - Spanish (ES): Incomplete.
    - Spanish (US): Incomplete.
    """
    display_name = "In-Game Language"
    option_dutch = 0
    option_english_gb = 1
    option_english_us = 2
    option_french_fr = 3
    option_french_us = 4
    option_german = 5
    option_italian = 6
    option_spanish_es = 7
    option_spanish_us = 8
    default = 2


class DaytimeSkyColor(Choice):
    """
    Sets the color of the daytime sky.
    """
    display_name = "Daytime Sky Color"
    option_default = 0
    option_blue = 1
    option_green = 2
    option_yellow = 3
    option_orange = 4
    option_red = 5
    option_purple = 6
    option_pink = 7
    option_white = 8
    option_black = 9
    option_grey = 10
    option_rainbow = 11
    default = 0


class NighttimeSkyColor(Choice):
    """
    Sets the color of the nighttime sky.
    """
    display_name = "Nighttime Sky Color"
    option_default = 0
    option_blue = 1
    option_green = 2
    option_yellow = 3
    option_orange = 4
    option_red = 5
    option_purple = 6
    option_pink = 7
    option_white = 8
    option_black = 9
    option_grey = 10
    option_rainbow = 11
    default = 0


class DaytimeCloudColor(Choice):
    """
    Sets the color of the daytime clouds.
    """
    display_name = "Daytime Cloud Color"
    option_default = 0
    option_blue = 1
    option_green = 2
    option_yellow = 3
    option_orange = 4
    option_red = 5
    option_purple = 6
    option_pink = 7
    option_white = 8
    option_black = 9
    option_grey = 10
    option_rainbow = 11
    default = 0


class NighttimeCloudColor(Choice):
    """
    Sets the color of the nighttime clouds.
    """
    display_name = "Nighttime Cloud Color"
    option_default = 0
    option_blue = 1
    option_green = 2
    option_yellow = 3
    option_orange = 4
    option_red = 5
    option_purple = 6
    option_pink = 7
    option_white = 8
    option_black = 9
    option_grey = 10
    option_rainbow = 11
    default = 0


class LowHealthBeepingSpeed(Choice):
    """
    Controls the speed of the low health beep sound.
    - Very Fast: Beeps every time Link flashes red.
    - Fast: Beeps frequently.
    - Normal: Default beeping speed.
    - Slow: Beeps infrequently.
    - Very Slow: Beeps rarely.
    - No Beeping: Disables the beep sound but keeps the flashing.
    - No Beeping or Flashing: Disables both the beep and the low health flash.
    """
    display_name = "Low Health Beeping Speed"
    option_very_fast = 0
    option_fast = 1
    option_normal = 2
    option_slow = 3
    option_very_slow = 4
    option_no_beeping = 5
    option_no_beeping_or_flashing = 6
    default = 2


# === Extra Starting Inventory ===

class StartingHearts(Range):
    """
    Number of hearts to start with.
    """
    display_name = "Starting Hearts"
    range_start = 6
    range_end = 18
    default = 6


class StartWithAllBugs(Toggle):
    """
    If enabled, start with 99 of each bug.
    """
    display_name = "Start with All Bugs"


class StartWithAllTreasures(Toggle):
    """
    If enabled, start with 99 of each treasure.
    """
    display_name = "Start with All Treasures"


class RandomizeSailcloth(DefaultOnToggle):
    """
    If enabled, the Sailcloth is shuffled into the item pool like any other major item.
    The Sailcloth is required to use sky pillars, bird statues (for loftwing), the
    Groosenator, and air vents outside of Skyloft.
    If disabled, the Sailcloth is always granted at the start of the game.
    """
    display_name = "Randomize Sailcloth"


class ExtractPath(FreeText):
    """
    Path to the extracted SSHD romfs folder.
    Defaults to:
    - Windows: C:\\ProgramData\\Archipelago\\sshd_extract
    - Linux: ~/.local/share/Archipelago/sshd_extract
    - macOS: ~/Library/Application Support/Archipelago/sshd_extract
    
    This folder must contain the extracted romfs files from your SSHD ROM.
    """
    display_name = "Extract Path"
    default = ""


class SshdrSeed(FreeText):
    """
    The seed to use for randomization. If not specified, a random seed will be generated.
    Use word-based seeds like 'AirStrongholdPlantSkipper' or leave blank for random.
    """
    display_name = "SSHD-Rando Seed"
    default = ""


class OtherMods(OptionList):
    """
    Names of other mods to merge into the randomizer output, as a YAML list.
    Each entry is the name of a folder inside your other_mods folder that contains
    that mod's romfs folder. The sshd-rando GUI fills this in for you when you
    tick mods in its Advanced tab and generate a YAML.
    Mods that modify the exefs folder are not supported.
    This feature is EXPERIMENTAL. Mods that edit the same files as each other
    (and that can't be combined) will cause patching to fail.
    """
    display_name = "Other Mods"
    default = []


class OtherModsPath(FreeText):
    """
    Folder that contains the mod folders listed in Other Mods.
    Leave blank to use the other_mods folder next to your extract path
    (e.g. C:\\ProgramData\\Archipelago\\other_mods on Windows).
    The sshd-rando GUI fills this in with its own other_mods folder.
    """
    display_name = "Other Mods Path"
    default = ""

# === Cheats ===

class CheatInfiniteHealth(Toggle):
    """
    When enabled, Link's current health is continuously refilled to max health.
    Damage multiplier remains unchanged.
    """
    display_name = "Infinite Health"


class CheatInfiniteStamina(Toggle):
    """
    When enabled, the stamina gauge is kept full at all times via memory writes.
    You will never run out of stamina while sprinting, climbing, or spin-attacking.
    """
    display_name = "Infinite Stamina"


class CheatInfiniteAmmo(Toggle):
    """
    When enabled, Arrow, Bomb, and Deku Seed counters are kept at their maximums.
    You will never run out of ammunition.
    """
    display_name = "Infinite Arrows/Bombs/Seeds"


class CheatInfiniteBugs(Toggle):
    """
    When enabled, the 'Start with All Bugs' setting is forced on,
    giving you 99 of every bug from the start of the game.
    The client also keeps your bug-ownership flags set each tick.
    """
    display_name = "Infinite Bugs"


class CheatInfiniteMaterials(Toggle):
    """
    When enabled, the 'Start with All Treasures' setting is forced on,
    giving you 99 of every treasure/material from the start of the game.
    The client also keeps your treasure-ownership flags set each tick.
    """
    display_name = "Infinite Materials"


class CheatInfiniteShield(Toggle):
    """
    When enabled, shield durability is kept at its maximum value.
    Your equipped shield will never break.
    """
    display_name = "Infinite Shield Durability"


class CheatInfiniteSkywardStrike(Toggle):
    """
    When enabled, the Skyward Strike active timer is kept charged.
    Once charged, your sword stays charged indefinitely.
    """
    display_name = "Infinite Skyward Strike Time"


class CheatInfiniteRupees(Toggle):
    """
    When enabled, the rupee counter is kept at the maximum value for your wallet.
    You will always have enough rupees for any purchase.
    """
    display_name = "Infinite Rupees"


class CheatMoonJump(Toggle):
    """
    When enabled, pressing Y gives Link a large upward velocity boost.
    Hold Y to fly upward freely.
    """
    display_name = "Moon Jump"


class CheatHovercraft(Toggle):
    """
    When enabled, Link's airborne vertical speed is clamped to sustain hover.
    Useful for controlled floating movement without full moon-jump ascent.
    """
    display_name = "Hovercraft"


class CheatInfiniteBeetle(Toggle):
    """
    When enabled, the Beetle's flight timer is set to a very large value
    via an ARM64 code patch. The Beetle will fly indefinitely without
    returning automatically.
    NOTE: This patches game code; may require a game restart to take effect.
    """
    display_name = "Infinite Beetle Flying Time"


class CheatInfiniteLoftwing(Toggle):
    """
    When enabled, the Loftwing's spiral charge counter is kept at the
    maximum (3 charges) at all times.
    """
    display_name = "Infinite Loftwing Charges"


class CheatNoElectricStun(Toggle):
    """
    When enabled, the electric shock/stun effect is neutralised every tick.
    Technoblin electricity (and any other source) will still deal normal
    knockback damage, but the prolonged paralysis animation is removed.
    """
    display_name = "No Electric Stun"


class CheatNoEnemyDamage(Toggle):
    """
    When enabled, enemies can no longer damage or knock back Link.
    The hit reaction (stagger, knockback, and health loss) is cancelled
    outright as soon as it starts, rather than simply refilling health
    afterward like Infinite Health does.
    """
    display_name = "No Enemy Damage"


class CheatNoTornadoSpawn(Toggle):
    """
    When enabled, tornadoes no longer spawn in the sky.
    Tornadoes already on screen are not removed.
    """
    display_name = "Tornadoes Don't Spawn"


class CheatInfiniteSilentRealmTime(Toggle):
    """
    When enabled, the Silent Realm trial timer never runs out.
    The timer is frozen while a trial is running, so it never reaches zero and the siren never chases you.
    """
    display_name = "Infinite Silent Realm Time"


class CheatSpeedMultiplier(Range):
    """
    Multiplies Link's forward movement speed.
    10 = normal (1.0x), 20 = double (2.0x), etc.
    Values above 30 (3.0x) may cause collision issues.
    """
    display_name = "Speed Multiplier (x10)"
    range_start = 10
    range_end = 50
    default = 10


# === Hints ===
# Only item hints are configurable. Path, barren, location, song, Impa, cryptic,
# always and importance options were removed; sshd-rando forces those off in
# __init__.py. Placement is split into Fi / gossip stone toggles, as in the GUI.

class ItemHints(Range):
    """How many item hints to generate, split between gossip stones and Fi."""
    display_name = "Item Hints"
    range_start = 0
    range_end = 50
    default = 10


class ItemHintsOnFi(Toggle):
    """If enabled, item hints can be placed on Fi."""
    display_name = "Item Hints on Fi"


class ItemHintsOnGossipStones(DefaultOnToggle):
    """If enabled, item hints can be placed on gossip stones."""
    display_name = "Item Hints on Gossip Stones"


class ExcludedHintLocations(LocationSet):
    """
    Gossip stones listed here will never give a hint. Fi is not affected.
    Like sshd-rando's excluded hint locations, this lists the stones themselves.
    """
    display_name = "Excluded Hint Locations"


# === Archipelago-specific ===

class SSHDDeathLink(DeathLink):
    """
    When you die, everyone dies. Of course the reverse is true too.
    """


class SSHDBreathLink(Toggle):
    """
    When your stamina runs out, everyone's stamina runs out (and vice versa).
    Think Death Link, but for stamina exhaustion instead of dying.
    """
    display_name = "Breath Link"


class ExcludedLocations(LocationSet):
    """
    Alias of Archipelago's standard `exclude_locations`, accepted so YAMLs using the
    sshd-rando config.yaml spelling work. Listed locations can only receive
    filler/trap items, exactly like `exclude_locations`. Both options are merged.
    """
    display_name = "Excluded Locations"


@dataclass
class SSHDOptions(PerGameCommonOptions):
    """
    All options for Skyward Sword HD.
    """
    # Core Logic
    logic_rules: LogicRules
    item_pool: ItemPool
    excluded_locations: ExcludedLocations
    
    # Completion
    required_dungeon_count: RequiredDungeonCount
    triforce_required: TriforceRequired
    require_triforce_pieces: RequireTriforcePieces
    required_triforce_pieces: RequiredTriforcePieces
    dungeon_goal_requirement: DungeonGoalRequirement
    dungeon_goal_count: DungeonGoalCount
    require_skyview_temple: RequireSkyviewTemple
    require_earth_temple: RequireEarthTemple
    require_lanayru_mining_facility: RequireLanayruMiningFacility
    require_ancient_cistern: RequireAncientCistern
    require_sandship: RequireSandship
    require_fire_sanctuary: RequireFireSanctuary
    require_sky_keep: RequireSkyKeep
    require_greg: RequireGreg
    require_tim: RequireTim
    require_all_progression_items: RequireAllProgressionItems
    triforce_shuffle: TriforceShuffle
    gate_of_time_sword_requirement: GateOfTimeSwordRequirement
    gate_of_time_dungeon_requirements: GateOfTimeDungeonRequirements
    imp2_skip: Imp2Skip
    goal: Goal
    skip_horde: SkipHorde
    skip_ghirahim3: SkipGhirahim3
    demise_count: DemiseCount
    extra_ghirahim_skyview: ExtraGhirahimSkyview
    extra_ghirahim_fire_sanctuary: ExtraGhirahimFireSanctuary
    extra_moldarach: ExtraMoldarach
    extra_stalfos_skyview_first_visit: ExtraStalfosSkyviewFirstVisit
    extra_stalfos_skyview_second_visit: ExtraStalfosSkyviewSecondVisit
    extra_stalfos_sky_keep: ExtraStalfosSkyKeep
    extra_stalmaster_sky_keep: ExtraStalmasterSkyKeep
    extra_stalmaster_ancient_cistern: ExtraStalmasterAncientCistern
    extra_dark_lizalfos: ExtraDarkLizalfos
    
    # Randomization
    gratitude_crystal_shuffle: GratitudeCrystalShuffle
    stamina_fruit_shuffle: StaminaFruitShuffle
    npc_closet_shuffle: NpcClosetShuffle
    pot_shuffle: PotShuffle
    pumpkin_shuffle: PumpkinShuffle
    barrel_shuffle: BarrelShuffle
    tree_shuffle: TreeShuffle
    sign_shuffle: SignShuffle
    grass_shuffle: GrassShuffle
    hidden_item_shuffle: HiddenItemShuffle
    rupee_shuffle: RupeeShuffle
    goddess_chest_shuffle: GoddessChestShuffle
    goddess_chest_unlock: GoddessChestUnlock
    decouple_goddess_cubes_and_chests: DecoupleGoddessCubesAndChests
    trial_treasure_shuffle: TrialTreasureShuffle
    tadtone_shuffle: TadtoneShuffle
    gossip_stone_treasure_shuffle: GossipStoneTreasureShuffle
    small_key_shuffle: SmallKeyShuffle
    key_rings_in_pool: KeyRingsInPool
    skeleton_key_in_pool: SkeletonKeyInPool
    boss_key_shuffle: BossKeyShuffle
    map_shuffle: MapShuffle
    randomize_entrances: RandomizeEntrances
    randomize_dungeons: RandomizeDungeons
    randomize_trials: RandomizeTrials
    randomize_door_entrances: RandomizeDoorEntrances
    decouple_skykeep_layout: DecoupleSkykeepLayout
    randomize_gate_of_time: RandomizeGateOfTime
    randomize_interior_entrances: RandomizeInteriorEntrances
    randomize_overworld_entrances: RandomizeOverworldEntrances
    decouple_entrances: DecoupleEntrances
    decouple_double_doors: DecopleDoubleDoors
    music_randomization: MusicRandomization
    cutoff_game_over_music: CutoffGameOverMusic
    
    # Advanced Randomization
    enable_back_in_time: EnableBackInTime
    underground_rupee_shuffle: UndergroundRupeeShufle
    beedle_shop_shuffle: BeedleShopShuffle
    random_bottle_contents: RandomBottleContents
    randomize_shop_prices: RandomizeShopPrices
    ammo_availability: AmmoAvailability
    boss_key_puzzles: BossKeyPuzzles
    minigame_difficulty: MinigameDifficulty
    trap_mode: TrapMode
    trappable_items: TrappableItems
    
    # Trap Types
    burn_traps: BurnTraps
    curse_traps: CurseTraps
    noise_traps: NoiseTraps
    groose_traps: GrooseTraps
    health_traps: HealthTraps
    teleport_traps: TeleportTraps
    teleport_trap_duration: TeleportTrapDuration
    
    # Advanced Options
    full_wallet_upgrades: FullWalletUpgrades
    chest_type_matches_contents: ChestTypeMatchesContents
    small_keys_in_fancy_chests: SmallKeysInFancyChests
    random_trial_object_positions: RandomTrialObjectPositions
    upgraded_skyward_strike: UpgradedSkywardStrike
    faster_air_meter_depletion: FasterAirMeterDepletion
    unlock_all_groosenator_destinations: UnlockAllGroosenatorDestinations
    allow_flying_at_night: AllowFlyingAtNight
    randomize_loftwing: RandomizeLoftwing
    bird_statues_give_items: BirdStatuesGiveItems
    bird_statues_need_unlock: BirdStatuesNeedUnlock
    start_with_region_bird_statues: StartWithRegionBirdStatues
    natural_night_connections: NaturalNightConnections
    dungeons_include_sky_keep: DungeonsIncludeSkyKeep
    empty_unrequired_dungeons: EmptyUnrequiredDungeons
    lanayru_caves_keys: LanaryuCavesKeys
    
    # Quality of Life Shortcuts
    shortcut_ios_bridge_complete: ShortcutIosBridgeComplete
    shortcut_spiral_log_to_btt: ShortcutSpiralLogToBtt
    shortcut_logs_near_machi: ShortcutLogNearMachi
    shortcut_faron_log_to_floria: ShortcutFaronLogToFloria
    shortcut_deep_woods_log_before_tightrope: ShortcutDeepWoodsLogBeforeTightrope
    shortcut_deep_woods_log_before_temple: ShortcutDeepWoodsLogBeforeTemple
    shortcut_eldin_entrance_boulder: ShortcutEldinEntranceBoulder
    shortcut_eldin_ascent_boulder: ShortcutEldinAscentBoulder
    shortcut_vs_flames: ShortcutVsFlames
    shortcut_lanayru_bars: ShortcutLanayruBars
    shortcut_west_wall_minecart: ShortcutWestWallMinecart
    shortcut_sand_oasis_minecart: ShortcutSandOasisMinecart
    shortcut_minecart_before_caves: ShortcutMinecartBeforeCaves
    shortcut_skyview_boards: ShortcutSkyviewBoards
    shortcut_skyview_bars: ShortcutSkyviewBars
    shortcut_earth_temple_bridge: ShortcutEarthTempleBridge
    shortcut_lmf_wind_gates: ShortcutLmfWindGates
    shortcut_lmf_boxes: ShortcutLmfBoxes
    shortcut_lmf_bars_to_west_side: ShortcutLmfBarsToWestSide
    shortcut_ac_bridge: ShortcutAcBridge
    shortcut_ac_water_vents: ShortcutAcWaterVents
    shortcut_sandship_windows: ShortcutSandshipWindows
    shortcut_sandship_brig_bars: ShortcutSandshipBrigBars
    shortcut_fs_outside_bars: ShortcutFsOutsideBars
    shortcut_fs_lava_flow: ShortcutFsLavaFlow
    shortcut_sky_keep_svt_room_bars: ShortcutSkyKeepSvtRoomBars
    shortcut_sky_keep_fs_room_lower_bars: ShortcutSkyKeepFsRoomLowerBars
    shortcut_sky_keep_fs_room_upper_bars: ShortcutSkyKeepFsRoomUpperBars
    
    # Quality of Life - Open Locations
    open_lake_floria: OpenLakeFloria
    open_thunderhead: OpenThunderhead
    open_earth_temple: OpenEarthTemple
    open_lmf: OpenLmf
    open_batreaux_shed: OpenBatraeuxShed
    skip_skykeep_door_cutscene: SkipSkykeepDoorCutscene
    skip_harp_playing: SkipHarpPlaying
    skip_misc_cutscenes: SkipMiscCutscenes
    
    # Logic Tricks
    logic_early_lake_floria: LogicEarlyLakeFloria
    logic_beedles_island_cage_chest_dive: LogicBeedlesIslandCageChestDive
    logic_volcanic_island_dive: LogicVolcanicIslandDive
    logic_east_island_dive: LogicEastIslandDive
    logic_advanced_lizalfos_combat: LogicAdvancedLizalfosCombat
    logic_long_ranged_skyward_strikes: LogicLongRangedSkywardStrikes
    logic_gravestone_jump: LogicGravestoneJump
    logic_waterfall_cave_jump: LogicWaterfallCaveJump
    logic_bird_nest_item_from_beedles_shop: LogicBirdNestItemFromBeedlesShop
    logic_beedles_shop_with_bombs: LogicBeedlesShopWithBombs
    logic_stuttersprint: LogicStutterSprint
    logic_precise_beetle: LogicPreciseBeetle
    logic_bomb_throws: LogicPreciseBombThrows
    logic_precise_falls: LogicPreciseFalls
    logic_faron_woods_with_groosenator: LogicFaronWoodsWithGroosenator
    logic_itemless_first_timeshift_stone: LogicItemlessFirstTimeshift
    logic_stamina_potion_through_sink_sand: LogicStaminaPotionThroughSinkSand
    logic_brakeslide: LogicBrakeslide
    logic_lanayru_mine_quick_bomb: LogicLanayruMineQuickBomb
    logic_tot_skip_brakeslide: LogicTotSkipBrakeslide
    logic_tot_slingshot: LogicTotSlingshot
    logic_fire_node_without_hook_beetle: LogicFireNodeWithoutHookBeetle
    logic_cactus_bomb_whip: LogicCactusBombWhip
    logic_skippers_fast_clawshots: LogicSkippersRetreatFastClawshots
    logic_skyview_spider_roll: LogicSkyviewSpiderRoll
    logic_skyview_coiled_rupee_jump: LogicSkyviewCoiledRupeeJump
    logic_skyview_precise_slingshot: LogicSkyviewPreciseSlingshot
    logic_et_keese_skyward_strike: LogicEarthTempleKeeseSkywardStrike
    logic_et_slope_stuttersprint: LogicEarthTempleSlopeStuttersprint
    logic_et_bombless_scaldera: LogicEarthTempleBomblessScaldera
    logic_lmf_whip_switch: LogicLmfWhipSwitch
    logic_lmf_ceiling_precise_slingshot: LogicLmfCeilingPreciseSlingshot
    logic_lmf_whip_armos_room_timeshift_stone: LogicLmfWhipTimeshiftStone
    logic_lmf_minecart_jump: LogicLmfMinecartJump
    logic_lmf_bellowsless_moldarach: LogicLmfBellowslessMoldarach
    logic_ac_lever_jump_trick: LogicAcLeverJumpTrick
    logic_ac_chest_after_whip_hooks_jump: LogicAcChestAfterWhipHooksJump
    logic_sandship_jump_to_stern: LogicSandshipJumpToStern
    logic_sandship_itemless_spume: LogicSandshipItemlessSpume
    logic_sandship_no_combination_hint: LogicSandshipNoCombinationHint
    logic_fs_pillar_jump: LogicFsPillarJump
    logic_fs_practice_sword_ghirahim_2: LogicFsPracticeSwordGhirahim2
    logic_present_bow_switches: LogicPresentBowSwitches
    logic_skykeep_vineclip: LogicSkyKeepVineClip
    
    # Cosmetics
    tunic_swap: TunicSwap
    lightning_skyward_strike: LightningSkywardStrike
    starry_skies: StarrySky
    remove_enemy_music: RemoveEnemyMusic
    text_shuffle: TextShuffle
    use_alternative_logo: UseAlternativeLogo
    archipelago_item_model: ArchipelagoItemModel
    spawn_hearts: SpawnHearts
    item_textbox_mode: ItemTextboxMode
    language: Language
    daytime_sky_color: DaytimeSkyColor
    nighttime_sky_color: NighttimeSkyColor
    daytime_cloud_color: DaytimeCloudColor
    nighttime_cloud_color: NighttimeCloudColor
    low_health_beeping_speed: LowHealthBeepingSpeed
    
    # Extra Starting Inventory
    starting_hearts: StartingHearts
    start_with_all_bugs: StartWithAllBugs
    start_with_all_treasures: StartWithAllTreasures
    randomize_sailcloth: RandomizeSailcloth
    
    # Original Starting Inventory
    starting_tablets: StartingTablets
    starting_sword: StartingSword
    random_starting_statues: RandomStartingStatues
    random_starting_spawn: RandomStartingSpawn
    limit_starting_spawn: LimitStartingSpawn
    random_starting_item_count: RandomStartingItemCount
    peatrice_conversations: PeatriceConversations
    custom_starting_items: CustomStartingItems
    
    # Difficulty
    no_spoiler_log: NoSpoilerLog
    empty_unreachable_locations: EmptyUnreachableLocations
    damage_multiplier: DamageMultiplier
    
    # Item Pool
    add_junk_items: AddJunkItems
    junk_item_rate: JunkItemRate
    progressive_items: ProgressiveItems
    
    # Configuration
    extract_path: ExtractPath
    sshdr_seed: SshdrSeed
    other_mods: OtherMods
    other_mods_path: OtherModsPath
    
    # Cheats
    cheat_infinite_health: CheatInfiniteHealth
    cheat_infinite_stamina: CheatInfiniteStamina
    cheat_infinite_ammo: CheatInfiniteAmmo
    cheat_infinite_bugs: CheatInfiniteBugs
    cheat_infinite_materials: CheatInfiniteMaterials
    cheat_infinite_shield: CheatInfiniteShield
    cheat_infinite_skyward_strike: CheatInfiniteSkywardStrike
    cheat_infinite_rupees: CheatInfiniteRupees
    cheat_moon_jump: CheatMoonJump
    cheat_hovercraft: CheatHovercraft
    cheat_infinite_beetle: CheatInfiniteBeetle
    cheat_infinite_loftwing: CheatInfiniteLoftwing
    cheat_no_electric_stun: CheatNoElectricStun
    cheat_no_enemy_damage: CheatNoEnemyDamage
    cheat_no_tornado_spawn: CheatNoTornadoSpawn
    cheat_infinite_silent_realm_time: CheatInfiniteSilentRealmTime
    cheat_speed_multiplier: CheatSpeedMultiplier
    
    # Archipelago
    death_link: SSHDDeathLink
    breath_link: SSHDBreathLink

    # Hints
    item_hints: ItemHints
    item_hints_on_fi: ItemHintsOnFi
    item_hints_on_gossip_stones: ItemHintsOnGossipStones
    excluded_hint_locations: ExcludedHintLocations


sshd_option_groups = [
    OptionGroup("Completion Requirements", [
        Goal,
        RequiredDungeonCount,
        TriforceRequired,
        RequireTriforcePieces,
        RequiredTriforcePieces,
        DungeonGoalRequirement,
        DungeonGoalCount,
        RequireSkyviewTemple,
        RequireEarthTemple,
        RequireLanayruMiningFacility,
        RequireAncientCistern,
        RequireSandship,
        RequireFireSanctuary,
        RequireSkyKeep,
        RequireGreg,
        RequireTim,
        RequireAllProgressionItems,
        TriforceShuffle,
        GateOfTimeSwordRequirement,
        GateOfTimeDungeonRequirements,
        Imp2Skip,
        SkipHorde,
        SkipGhirahim3,
    ]),
    OptionGroup("Item Randomization", [
        GratitudeCrystalShuffle,
        StaminaFruitShuffle,
        NpcClosetShuffle,
        PotShuffle,
        PumpkinShuffle,
        BarrelShuffle,
        GrassShuffle,
        HiddenItemShuffle,
        RupeeShuffle,
        GoddessChestShuffle,
        GoddessChestUnlock,
        DecoupleGoddessCubesAndChests,
        TrialTreasureShuffle,
        TadtoneShuffle,
        GossipStoneTreasureShuffle,
        SmallKeyShuffle,
        KeyRingsInPool,
        SkeletonKeyInPool,
        BossKeyShuffle,
        MapShuffle,
    ]),
    OptionGroup("Entrance Randomization", [
        RandomizeEntrances,
        RandomizeDungeons,
        RandomizeTrials,
        RandomizeDoorEntrances,
        DecoupleSkykeepLayout,
        RandomizeGateOfTime,
        RandomizeInteriorEntrances,
        RandomizeOverworldEntrances,
        DecoupleEntrances,
        DecopleDoubleDoors,
    ]),
    OptionGroup("Starting Inventory", [
        StartingSword,
        StartingTablets,
        StartingHearts,
        CustomStartingItems,
        StartWithAllBugs,
        StartWithAllTreasures,
        RandomStartingStatues,
        RandomStartingSpawn,
        LimitStartingSpawn,
        RandomStartingItemCount,
    ]),
    OptionGroup("Item Pool & Traps", [
        ItemPool,
        ProgressiveItems,
        AddJunkItems,
        JunkItemRate,
        TrapMode,
        TrappableItems,
        BurnTraps,
        CurseTraps,
        NoiseTraps,
        GrooseTraps,
        HealthTraps,
        TeleportTraps,
        TeleportTrapDuration,
    ]),
    OptionGroup("Quality of Life", [
        OpenThunderhead,
        OpenLakeFloria,
        OpenEarthTemple,
        OpenLmf,
        OpenBatraeuxShed,
        SkipSkykeepDoorCutscene,
        SkipHarpPlaying,
        SkipMiscCutscenes,
        PeatriceConversations,
    ]),
    OptionGroup("Quality of Life Shortcuts", [
        ShortcutIosBridgeComplete,
        ShortcutSpiralLogToBtt,
        ShortcutLogNearMachi,
        ShortcutFaronLogToFloria,
        ShortcutDeepWoodsLogBeforeTightrope,
        ShortcutDeepWoodsLogBeforeTemple,
        ShortcutEldinEntranceBoulder,
        ShortcutEldinAscentBoulder,
        ShortcutVsFlames,
        ShortcutLanayruBars,
        ShortcutWestWallMinecart,
        ShortcutSandOasisMinecart,
        ShortcutMinecartBeforeCaves,
        ShortcutSkyviewBoards,
        ShortcutSkyviewBars,
        ShortcutEarthTempleBridge,
        ShortcutLmfWindGates,
        ShortcutLmfBoxes,
        ShortcutLmfBarsToWestSide,
        ShortcutAcBridge,
        ShortcutAcWaterVents,
        ShortcutSandshipWindows,
        ShortcutSandshipBrigBars,
        ShortcutFsOutsideBars,
        ShortcutFsLavaFlow,
        ShortcutSkyKeepSvtRoomBars,
        ShortcutSkyKeepFsRoomLowerBars,
        ShortcutSkyKeepFsRoomUpperBars,
    ], start_collapsed=True),
    OptionGroup("Difficulty & Game Settings", [
        LogicRules,
        DamageMultiplier,
        MinigameDifficulty,
        NoSpoilerLog,
        EmptyUnreachableLocations,
        AmmoAvailability,
        DungeonsIncludeSkyKeep,
        EmptyUnrequiredDungeons,
        LanaryuCavesKeys,
        NaturalNightConnections,
    ]),
    OptionGroup("Advanced Game Options", [
        BossKeyPuzzles,
        ChestTypeMatchesContents,
        SmallKeysInFancyChests,
        FullWalletUpgrades,
        UpgradedSkywardStrike,
        FasterAirMeterDepletion,
        UnlockAllGroosenatorDestinations,
        AllowFlyingAtNight,
        RandomizeLoftwing,
        BirdStatuesGiveItems,
        BirdStatuesNeedUnlock,
        StartWithRegionBirdStatues,
        RandomTrialObjectPositions,
        EnableBackInTime,
        UndergroundRupeeShufle,
        BeedleShopShuffle,
        RandomBottleContents,
        RandomizeShopPrices,
    ]),
    OptionGroup("Logic Tricks", [
        LogicEarlyLakeFloria,
        LogicBeedlesIslandCageChestDive,
        LogicVolcanicIslandDive,
        LogicEastIslandDive,
        LogicAdvancedLizalfosCombat,
        LogicLongRangedSkywardStrikes,
        LogicGravestoneJump,
        LogicWaterfallCaveJump,
        LogicBirdNestItemFromBeedlesShop,
        LogicBeedlesShopWithBombs,
        LogicStutterSprint,
        LogicPreciseBeetle,
        LogicPreciseBombThrows,
        LogicPreciseFalls,
        LogicFaronWoodsWithGroosenator,
        LogicItemlessFirstTimeshift,
        LogicStaminaPotionThroughSinkSand,
        LogicBrakeslide,
        LogicLanayruMineQuickBomb,
        LogicTotSkipBrakeslide,
        LogicTotSlingshot,
        LogicFireNodeWithoutHookBeetle,
        LogicCactusBombWhip,
        LogicSkippersRetreatFastClawshots,
        LogicSkyviewSpiderRoll,
        LogicSkyviewCoiledRupeeJump,
        LogicSkyviewPreciseSlingshot,
        LogicEarthTempleKeeseSkywardStrike,
        LogicEarthTempleSlopeStuttersprint,
        LogicEarthTempleBomblessScaldera,
        LogicLmfWhipSwitch,
        LogicLmfCeilingPreciseSlingshot,
        LogicLmfWhipTimeshiftStone,
        LogicLmfMinecartJump,
        LogicLmfBellowslessMoldarach,
        LogicAcLeverJumpTrick,
        LogicAcChestAfterWhipHooksJump,
        LogicSandshipJumpToStern,
        LogicSandshipItemlessSpume,
        LogicSandshipNoCombinationHint,
        LogicFsPillarJump,
        LogicFsPracticeSwordGhirahim2,
        LogicPresentBowSwitches,
        LogicSkyKeepVineClip,
    ], start_collapsed=True),
    OptionGroup("Music & Cosmetics", [
        MusicRandomization,
        CutoffGameOverMusic,
        TunicSwap,
        LightningSkywardStrike,
        StarrySky,
        RemoveEnemyMusic,
        UseAlternativeLogo,
        ArchipelagoItemModel,
        Language,
        DaytimeSkyColor,
        NighttimeSkyColor,
        DaytimeCloudColor,
        NighttimeCloudColor,
        LowHealthBeepingSpeed,
    ]),
    OptionGroup("Gameplay Settings", [
        SpawnHearts,
        ItemTextboxMode,
    ]),
    OptionGroup("Cheats", [
        CheatInfiniteHealth,
        CheatInfiniteStamina,
        CheatInfiniteAmmo,
        CheatInfiniteBugs,
        CheatInfiniteMaterials,
        CheatInfiniteShield,
        CheatInfiniteSkywardStrike,
        CheatInfiniteRupees,
        CheatMoonJump,
        CheatHovercraft,
        CheatInfiniteBeetle,
        CheatInfiniteLoftwing,
        CheatNoElectricStun,
        CheatNoEnemyDamage,
        CheatNoTornadoSpawn,
        CheatInfiniteSilentRealmTime,
        CheatSpeedMultiplier,
    ], start_collapsed=True),
    OptionGroup("Archipelago", [
        SSHDDeathLink,
        SSHDBreathLink,
    ]),
    OptionGroup("Boss and Miniboss Copies", [
        ExtraGhirahimSkyview,
        ExtraGhirahimFireSanctuary,
        ExtraMoldarach,
        ExtraStalfosSkyviewFirstVisit,
        ExtraStalfosSkyviewSecondVisit,
        ExtraStalfosSkyKeep,
        ExtraStalmasterSkyKeep,
        ExtraStalmasterAncientCistern,
        ExtraDarkLizalfos,
    ], start_collapsed=True),
    OptionGroup("Hints", [
        ItemHints,
        ItemHintsOnFi,
        ItemHintsOnGossipStones,
        ExcludedHintLocations,
    ]),
    OptionGroup("Configuration", [
        ExtractPath,
        SshdrSeed,
        OtherMods,
        OtherModsPath,
    ]),
]
