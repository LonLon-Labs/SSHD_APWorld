import random
import struct
import tempfile
import time

from io import BytesIO
from pathlib import Path
from collections import Counter
from lz4.block import compress, decompress

from constants.asmconstants import *
from constants.itemconstants import (
    ALL_BIRD_STATUE_UNLOCK_ITEMS,
    ITEM_ITEMFLAGS,
    ITEM_STORYFLAGS,
    ITEM_DUNGEONFLAGS,
    ITEM_COUNTS,
    PROGRESSIVE_POUCH,
)
from constants.itemnames import *
from constants.musicconstants import VANILLA_MUSIC_DATA
from filepathconstants import (
    ASM_ADDITIONS_DIFFS_PATH,
    ASM_PATCHES_DIFFS_PATH,
    ASM_SDK_DIFFS_PATH,
    MAIN_NSO_FILE_PATH,
    SDK_FILE_PATH,
    STARTFLAGS_FILE_PATH,
    SUBSDK1_FILE_PATH,
    BIRD_STATUE_DATA_PATH,
)

from gui.dialogs.dialog_header import print_progress_text, update_progress_value

from logic.world import World

from patches.asmpatchhelper import NsoOffsets, SegmentHeader
from patches.conditionalpatchhandler import ConditionalPatchHandler

from sslib.fs_helpers import write_bytes, write_str, write_u32, write_u8
from sslib.utils import write_bytes_create_dirs
from sslib.yaml import yaml_load, yaml_write


# Adds a patch to nnSdk to route all vfprintf calls to the debug output
# These will be printed to the console on yuzu
# Only prints that start with "> " will be printed to the console on yuzu
# This variable disables this functionality if desired (mainly just leftover
# from when this would print *everything* to the console ^^')
ASM_DEBUG_PRINT = True


class ASMPatchHandler:
    def __init__(self, asm_output_path: Path) -> None:
        self.asm_output_path = asm_output_path
        self.main_nso_output_path = self.asm_output_path / "main"
        self.subsdk8_nso_path = self.asm_output_path / "subsdk8"
        self.sdk_nso_path = self.asm_output_path / "sdk"
        self.shop_data: dict = {}

    def compress(self, data: bytes) -> bytes:
        # Uses the lz4 compression.
        return compress(data)[4:]  # trims lz4 junk off the start

    def decompress(self, data: bytes, size: int) -> bytes:
        # Uses the lz4 decompression.
        return decompress(data, size)

    # Packed (compressed) sizes of .text, .rodata and .data, from the NSO header.
    # Use these instead of the gaps between segment offsets: when a segment shrinks,
    # the gap keeps stale bytes that LZ4 rejects.
    def get_packed_sizes(self, nso_bytes: bytes) -> tuple[int, int, int]:
        return struct.unpack_from("<3I", nso_bytes, COMPRESSED_SEGMENT_NSO_OFFSET)

    def read_packed(self, nso_bytes: bytes, header, packed_size: int) -> bytes:
        start = header.get_file_offset()
        return nso_bytes[start : start + packed_size]

    def get_segments(self, nso):
        size = SegmentHeader.SEGMENT_HEADER_SIZE
        nso.seek(0x10)  # Start of .text SegmentHeader
        text_header = SegmentHeader.bytes_to_segment_header(nso.read(size))
        rodata_header = SegmentHeader.bytes_to_segment_header(nso.read(size))
        data_header = SegmentHeader.bytes_to_segment_header(nso.read(size))

        return text_header, rodata_header, data_header

    def patch_asm(
        self,
        world: World,
        onlyif_handler: ConditionalPatchHandler,
        nso_path: Path,
        asm_diffs_path: Path,
        output_path: Path,
        offsets: NsoOffsets,
        extra_diffs_path: Path | None = None,
    ):
        # Get asm patch diffs.
        asm_patch_diff_paths = tuple(asm_diffs_path.glob("*-diff.yaml"))

        if extra_diffs_path is not None:
            asm_patch_diff_paths += tuple(extra_diffs_path.glob("*-diff.yaml"))

        # Get segment headers.
        nso = BytesIO(nso_path.read_bytes())
        text_header, rodata_header, data_header = self.get_segments(nso)

        nso_bytes = nso.getvalue()
        packed_sizes = self.get_packed_sizes(nso_bytes)
        compressed_text = self.read_packed(nso_bytes, text_header, packed_sizes[0])
        compressed_rodata = self.read_packed(nso_bytes, rodata_header, packed_sizes[1])
        compressed_data = self.read_packed(nso_bytes, data_header, packed_sizes[2])

        # Decompress them.
        text_segment = BytesIO(
            self.decompress(compressed_text, text_header.get_decompressed_size())
        )
        rodata_segment = BytesIO(
            self.decompress(compressed_rodata, rodata_header.get_decompressed_size())
        )
        data_segment = BytesIO(
            self.decompress(compressed_data, data_header.get_decompressed_size())
        )

        for diff_file_name in asm_patch_diff_paths:
            binary_diffs = yaml_load(diff_file_name)

            # Write patch data for each segment.
            for relative_offset, data in binary_diffs.items():
                if type(relative_offset) is not int:
                    if onlyif_handler.evaluate_onlyif(relative_offset):
                        for relative_offset, data2 in data.items():
                            self.write_patch(
                                relative_offset,
                                offsets,
                                text_segment,
                                rodata_segment,
                                data_segment,
                                data2,
                            )
                else:
                    self.write_patch(
                        relative_offset,
                        offsets,
                        text_segment,
                        rodata_segment,
                        data_segment,
                        data,
                    )

                # print(f"data {bytes(data)}")

        # Get new decompressed sizes
        new_text_decompressed_size = len(text_segment.getvalue())
        new_rodata_decompressed_size = len(rodata_segment.getvalue())
        new_data_decompressed_size = len(data_segment.getvalue())

        # Update decompressed sizes in NSO header if segments grew.
        # DecompressedSize is at offset +8 within each segment header.
        if new_text_decompressed_size > text_header.get_decompressed_size():
            write_u32(
                nso,
                SegmentHeader.SEGMENT_HEADER_SIZE + 8,
                new_text_decompressed_size,
                is_little_endian=True,
            )
        if new_rodata_decompressed_size > rodata_header.get_decompressed_size():
            write_u32(
                nso,
                SegmentHeader.SEGMENT_HEADER_SIZE * 2 + 8,
                new_rodata_decompressed_size,
                is_little_endian=True,
            )
        if new_data_decompressed_size > data_header.get_decompressed_size():
            write_u32(
                nso,
                SegmentHeader.SEGMENT_HEADER_SIZE * 3 + 8,
                new_data_decompressed_size,
                is_little_endian=True,
            )

        new_compressed_text = self.compress(text_segment.getvalue())
        new_compressed_rodata = self.compress(rodata_segment.getvalue())
        new_compressed_data = self.compress(data_segment.getvalue())

        new_text_size_diff = len(new_compressed_text) - len(compressed_text)
        new_rodata_size_diff = len(new_compressed_rodata) - len(compressed_rodata)
        new_data_size_diff = len(new_compressed_data) - len(compressed_data)

        # Update NSO header.
        #
        # Each segment size can change due to the compression.
        # If the new size is smaller, don't bother updating it - there's no point.
        if new_text_size_diff > 0:
            # Update rodata and data file offsets in their segment headers.
            write_u32(
                nso,
                SegmentHeader.SEGMENT_HEADER_SIZE * 2,
                rodata_header.get_file_offset() + new_text_size_diff,
                is_little_endian=True,
            )
            write_u32(
                nso,
                SegmentHeader.SEGMENT_HEADER_SIZE * 3,
                data_header.get_file_offset() + new_text_size_diff,
                is_little_endian=True,
            )

            # Update the local segment headers in case the rodata size is different too.
            text_header, rodata_header, data_header = self.get_segments(nso)

        if new_rodata_size_diff > 0:
            # Update data file offset in its segment header.
            write_u32(
                nso,
                SegmentHeader.SEGMENT_HEADER_SIZE * 3,
                data_header.get_file_offset() + new_rodata_size_diff,
                is_little_endian=True,
            )

        # Update segment headers one final time before writing them.
        text_header, rodata_header, data_header = self.get_segments(nso)

        write_bytes(nso, text_header.get_file_offset(), new_compressed_text)
        write_bytes(nso, rodata_header.get_file_offset(), new_compressed_rodata)
        write_bytes(nso, data_header.get_file_offset(), new_compressed_data)

        # Update compressed sizes (each is 4 bytes).
        write_u32(
            nso,
            COMPRESSED_SEGMENT_NSO_OFFSET,
            len(new_compressed_text),
            is_little_endian=True,
        )
        write_u32(
            nso,
            COMPRESSED_SEGMENT_NSO_OFFSET + 4,
            len(new_compressed_rodata),
            is_little_endian=True,
        )
        write_u32(
            nso,
            COMPRESSED_SEGMENT_NSO_OFFSET + 8,
            len(new_compressed_data),
            is_little_endian=True,
        )

        # Patch nso flags to tell consoles not to check the segment hashes.
        # See https://switchbrew.org/wiki/NSO#Flags for more info.
        write_u8(nso, NSO_FLAGS_OFFSET, 0x7, is_little_endian=True)

        write_bytes_create_dirs(output_path, nso.getvalue())

    def write_patch(
        self, relative_offset, offsets, text_segment, rodata_segment, data_segment, data
    ) -> None:
        # Convert negative values to unsigned bytes (e.g., -1 -> 0xFF)
        # In Python, bytes() requires 0-255, but YAML may contain signed values
        normalized_data = []
        for byte_val in data:
            if byte_val < 0:
                # Convert signed byte to unsigned (e.g., -1 -> 255)
                normalized_data.append(byte_val & 0xFF)
            else:
                normalized_data.append(byte_val)
        
        if relative_offset < offsets.get_rodata_offset():
            file_offset = relative_offset - offsets.get_text_offset()
            write_bytes(text_segment, file_offset, bytes(normalized_data))
        elif relative_offset < offsets.get_data_offset():
            file_offset = relative_offset - offsets.get_rodata_offset()
            write_bytes(rodata_segment, file_offset, bytes(normalized_data))
        else:
            file_offset = relative_offset - offsets.get_data_offset()
            write_bytes(data_segment, file_offset, bytes(normalized_data))

    # Applies both asm patches and additions.
    def patch_all_asm(self, world: World, onlyif_handler: ConditionalPatchHandler):
        asm_patching_start_time = time.process_time()

        # Always copy/patch sdk file - it's required for the game to run
        print_progress_text("Setting up SDK file")
        if ASM_DEBUG_PRINT:
            print_progress_text("Applying SDK asm patches")
            self.patch_asm(
                world,
                onlyif_handler,
                SDK_FILE_PATH,
                ASM_SDK_DIFFS_PATH,
                self.sdk_nso_path,
                SDK_NSO_OFFSETS,
            )

            print(
                f"Patching sdk.nso took {(time.process_time() - asm_patching_start_time)} seconds"
            )
        else:
            # Copy unpatched SDK file when debug printing is disabled
            # (SDK doesn't usually need patches for Archipelago)
            write_bytes_create_dirs(self.sdk_nso_path, SDK_FILE_PATH.read_bytes())

        start_main_patching_time = time.process_time()
        temp_dir = tempfile.TemporaryDirectory()

        # Apply main patches
        # Keeps the temporary directory only within this with block.
        with temp_dir as temp_dir_name:
            temp_dir_name = Path(temp_dir_name)

            print_progress_text("Creating shop shuffle patches")
            shop_shuffle_diff_file_path = temp_dir_name / "shop-shuffle-diff.yaml"
            self.create_shop_data_patch(
                ASM_PATCHES_DIFFS_PATH / shop_shuffle_diff_file_path
            )

            print_progress_text("Creating damage multiplier patch")
            damage_multiplier_diff_file_path = (
                temp_dir_name / "damage-multiplier-diff.yaml"
            )
            self.create_damage_multiplier_patch(
                ASM_PATCHES_DIFFS_PATH / damage_multiplier_diff_file_path, world
            )

            print_progress_text("Creating grass shuffle patches")
            grass_shuffle_diff_file_path = temp_dir_name / "grass-shuffle-diff.yaml"
            self.create_grass_shuffle_patch(grass_shuffle_diff_file_path, world)

            print_progress_text("Creating bird statue unlock patch")
            bird_statue_unlock_diff_file_path = (
                temp_dir_name / "bird-statue-unlock-diff.yaml"
            )
            self.create_bird_statue_unlock_patch(
                ASM_PATCHES_DIFFS_PATH / bird_statue_unlock_diff_file_path, world
            )

            print_progress_text("Applying asm patches")
            self.patch_asm(
                world,
                onlyif_handler,
                MAIN_NSO_FILE_PATH,
                ASM_PATCHES_DIFFS_PATH,
                self.main_nso_output_path,
                MAIN_NSO_OFFSETS,
                extra_diffs_path=temp_dir_name,
            )

        update_progress_value(93)
        print(
            f"Patching main.nso took {(time.process_time() - start_main_patching_time)} seconds"
        )
        start_subsdk8_patching_time = time.process_time()

        temp_dir = tempfile.TemporaryDirectory()

        # Apply subsdk8 patches
        # Keeps the temporary directory only within this with block.
        with temp_dir as temp_dir_name:
            temp_dir_name = Path(temp_dir_name)

            update_progress_value(94)
            print_progress_text("Creating startflag additions")
            startflags_diff_file_path = temp_dir_name / "startflags-diff.yaml"
            self.create_startflag_patches(
                startflags_diff_file_path, world, onlyif_handler
            )

            update_progress_value(95)
            print("Initializing global variables")
            global_variables_diff_file_path = (
                temp_dir_name / "global-variables-diff.yaml"
            )
            self.init_global_variables(global_variables_diff_file_path, world)

            print_progress_text("Creating starting entrance additions")
            staring_entrance_diff_file_path = (
                temp_dir_name / "starting-entrance-diff.yaml"
            )
            self.create_starting_entrance_patch(staring_entrance_diff_file_path, world)

            update_progress_value(96)
            print_progress_text("Creating music patches")
            music_diff_file_path = temp_dir_name / "music-diff.yaml"
            self.create_music_patch(music_diff_file_path, world)

            update_progress_value(97)
            print_progress_text("Applying asm additions")
            self.patch_asm(
                world,
                onlyif_handler,
                SUBSDK1_FILE_PATH,
                ASM_ADDITIONS_DIFFS_PATH,
                self.subsdk8_nso_path,
                SUBSDK_NSO_OFFSETS,
                extra_diffs_path=temp_dir_name,
            )

        self.patch_grass_guards(world, onlyif_handler)

        asm_patching_end_time = time.process_time()
        print(
            f"Patching subsdk8.nso took {(asm_patching_end_time - start_subsdk8_patching_time)} seconds"
        )
        print(
            f"Total asm patching took {(asm_patching_end_time - asm_patching_start_time)} seconds"
        )

    # Grass sanity guards (subsdk8 .text). The stock check compares a masked grass node
    # pointer against 0x08000000 (movz w11 #0x08000000 / cmp). That only matches the memory
    # layout of emulators like Ryujinx, so on Lichii and hardware valid grass nodes are
    # rejected and the grass list is dropped. The replacement compares the node pointer
    # against its live anchor register instead. Both replacements are the ones from the
    # working console build (build_console_test.py, split_module console_grass=True).
    GRASS_GUARD_PATCHES = (
        (
            struct.pack("<3I", 0x92659D0A, 0x52A1000B, 0xEB0B015F),
            struct.pack("<3I", 0x927DF12A, 0xCA0A010A, 0xF260895F),
        ),
        (
            struct.pack("<3I", 0x92659D49, 0x52A1000B, 0xEB0B013F),
            struct.pack("<3I", 0x927DF12B, 0xCA0B014B, 0xF260897F),
        ),
    )

    def patch_grass_guards(self, world: World, onlyif_handler: ConditionalPatchHandler):
        # Only matters when grass shuffle (blades) is on.
        try:
            if int(world.setting("grass_shuffle").value_index()) == 0:
                return
        except Exception:
            return

        nso_bytes = self.subsdk8_nso_path.read_bytes()
        nso = BytesIO(nso_bytes)
        text_header, _, _ = self.get_segments(nso)
        packed_text_size = self.get_packed_sizes(nso_bytes)[0]
        compressed_text = self.read_packed(nso_bytes, text_header, packed_text_size)
        text = self.decompress(compressed_text, text_header.get_decompressed_size())

        base = SUBSDK_NSO_OFFSETS.get_text_offset()
        diffs: dict[int, list[int]] = {}

        for original, replacement in self.GRASS_GUARD_PATCHES:
            hits = []
            start = 0
            while (found := text.find(original, start)) != -1:
                hits.append(found)
                start = found + 1

            if len(hits) == 1:
                diffs[base + hits[0]] = list(replacement)
            elif len(hits) == 0 and text.find(replacement) != -1:
                print_progress_text("Grass guard already patched")
            else:
                print(
                    f"[GRASS] WARNING: expected one grass guard, found {len(hits)}. "
                    "Grass sanity will not work on Lichii/hardware for this build."
                )
                return

        if not diffs:
            return

        print_progress_text("Patching grass sanity guards")
        with tempfile.TemporaryDirectory() as temp_dir_name:
            temp_dir_name = Path(temp_dir_name)
            yaml_write(temp_dir_name / "grass-guard-diff.yaml", diffs)
            self.patch_asm(
                world,
                onlyif_handler,
                self.subsdk8_nso_path,
                temp_dir_name,
                self.subsdk8_nso_path,
                SUBSDK_NSO_OFFSETS,
            )

    def create_starting_entrance_patch(self, output_path: Path, world: World):
        try:
            spawn_info = world.get_entrance(
                "Link's Spawn -> Knight Academy"
            ).replaces.spawn_info[0]
        except:
            spawn_info = world.get_entrance(
                "Link's Spawn -> Knight Academy"
            ).spawn_info[0]

        # print(spawn_info)

        stage_name: str = spawn_info["stage"]
        layer: int = spawn_info["layer"]
        room: int = spawn_info["room"]
        entrance: int = spawn_info["entrance"]

        spawn_data = BytesIO()
        write_str(spawn_data, 0, stage_name, 8)
        write_u8(spawn_data, 8, room)
        write_u8(spawn_data, 9, layer)
        write_u8(spawn_data, 10, entrance)
        write_u8(spawn_data, 11, 0)  # night

        # print(spawn_info)
        # print(spawn_data.getvalue())

        # Convert startflags_data into a list of bytes.
        spawn_data_bytes = spawn_data.getvalue()
        assert len(spawn_data_bytes) == 12

        spawn_data_dict = {
            SUBSDK_WARP_TO_START_OFFSET: list(
                struct.unpack("B" * len(spawn_data_bytes), spawn_data_bytes)
            )
        }

        yaml_write(output_path, spawn_data_dict)

        # Write the starting entrance binary to a non-temp file.
        # yaml_write(Path("./test-starting-entrance.yaml"), spawn_data_dict)

    def create_startflag_patches(
        self, output_path: Path, world: World, onlyif_handler: ConditionalPatchHandler
    ):
        startflags = dict(yaml_load(STARTFLAGS_FILE_PATH))

        storyflags = startflags["Storyflags"]
        sceneflags = startflags["Sceneflags"]
        itemflags = startflags["Itemflags"]
        dungeonflags = startflags["Dungeonflags"]
        start_counts = Counter()

        # Handle starting bugs and treasures
        additional_starting_items = {}

        if world.setting("start_with_all_bugs") == "on":
            for bug in BUG_NAMES:
                additional_starting_items[world.get_item(bug)] = 99

        if world.setting("start_with_all_treasures") == "on":
            for treasure in TREASURE_NAMES:
                additional_starting_items[world.get_item(treasure)] = 99

        # Get flag data from starting item pool
        for item, count in (
            world.starting_item_pool.items() | additional_starting_items.items()
        ):
            item_name = item.name

            if itemflag_data := ITEM_ITEMFLAGS.get(item_name, False):
                if type(itemflag_data) == list:
                    for item_count in range(0, count):
                        itemflags.append(itemflag_data[item_count])
                elif type(itemflag_data) == tuple:
                    for flag in itemflag_data:
                        itemflags.append(flag)
                else:
                    itemflags.append(itemflag_data)

            if storyflag_data := ITEM_STORYFLAGS.get(item_name, False):
                if type(storyflag_data) == list:
                    for item_count in range(count):
                        storyflags.append(storyflag_data[item_count])
                elif type(storyflag_data) == tuple:
                    for flag in storyflag_data:
                        storyflags.append(flag)
                else:
                    storyflags.append(storyflag_data)

            if dungeonflag_data := ITEM_DUNGEONFLAGS.get(item_name, False):
                scene, flag = dungeonflag_data
                if scene not in dungeonflags:
                    dungeonflags[scene] = []
                dungeonflags[scene].append(flag)

            if start_count_data := ITEM_COUNTS.get(item_name, False):
                counter, amount, maximum = start_count_data
                final_count = min(maximum, count)
                if item_name == PROGRESSIVE_POUCH:
                    final_count -= 1
                start_counts[counter] += amount * final_count

        # Set flags for random starting statues
        bird_statue_data = yaml_load(BIRD_STATUE_DATA_PATH)
        bird_statue_unlock_flags: list[int] = []
        faron_starting_statue = world.get_entrance(
            "Faron Region Entrance -> Sealed Grounds Statue"
        ).connected_area.name
        eldin_starting_statue = world.get_entrance(
            "Eldin Region Entrance -> Volcano Entrance Statue"
        ).connected_area.name
        lanayru_starting_statue = world.get_entrance(
            "Lanayru Region Entrance -> Lanayru Mine Entry Statue"
        ).connected_area.name
        for statue in (
            faron_starting_statue,
            eldin_starting_statue,
            lanayru_starting_statue,
        ):
            flag = bird_statue_data[statue]["flag"]
            if bird_statue_data[statue]["flag_space"] == "Story":
                storyflags.append(flag)
            else:
                scene = bird_statue_data[statue]["flag_space"]
                if scene not in sceneflags:
                    sceneflags[scene] = []
                sceneflags[scene].append(flag)

        # With "Bird Statues Need to be Unlocked", the landing map reads a separate
        # unlock flag per statue (see create_bird_statue_unlock_patch). Only set the
        # flags for the unlock items we actually start with (i.e. the ones chosen by
        # "Start with a Bird Statue in Each Region"). No statue is forced open: the
        # region's starting statue is not unlocked for free.
        if world.setting("bird_statues_need_unlock") == "on":
            unlock_item_names = list(ALL_BIRD_STATUE_UNLOCK_ITEMS)
            unlocked_names: set[str] = set()
            for item, count in world.starting_item_pool.items():
                if count > 0 and item.name in unlock_item_names:
                    unlocked_names.add(item.name)
            bird_statue_unlock_flags = sorted(
                unlock_item_names.index(name) for name in unlocked_names
            )
        # Each section is delimited by 0xFFFF
        startflags_data = BytesIO()

        # Storyflags
        for flag in self._get_flags(storyflags, onlyif_handler):
            startflags_data.write(struct.pack("<H", flag))

        startflags_data.write(bytes.fromhex("FFFF"))

        # Sceneflags
        for scene in sceneflags:
            for flag in self._get_flags(sceneflags[scene], onlyif_handler):
                startflags_data.write(
                    struct.pack("<BB", SCENE_NAME_TO_SCENE_INDEX[scene], flag)
                )

        # Bird Statue unlock flags live in scene 6's flag space
        for flag in bird_statue_unlock_flags:
            startflags_data.write(struct.pack("<BB", 6, flag))

        startflags_data.write(bytes.fromhex("FFFF"))

        # Itemflags
        itemflags.sort()  # Forces Hylian Shield to always be the top slot of the pouch wheel

        for flag in self._get_flags(itemflags, onlyif_handler):
            startflags_data.write(struct.pack("<H", flag))

        startflags_data.write(bytes.fromhex("FFFF"))

        # Dungeonflags
        for scene in dungeonflags:
            for flag in self._get_flags(dungeonflags[scene], onlyif_handler):
                startflags_data.write(
                    struct.pack("<BB", SCENE_NAME_TO_SCENE_INDEX[scene], flag)
                )

        startflags_data.write(bytes.fromhex("FFFF"))

        start_counts_data = BytesIO()

        # Start counts
        for counter, amount in start_counts.items():
            start_counts_data.write(struct.pack("<HH", counter, amount))

        start_counts_data.write(bytes.fromhex("FFFFFFFF"))

        # Convert startflags_data into a list of bytes.
        startflags_data_bytes = startflags_data.getvalue()
        startflags_data_dict = {
            SUBSDK_STARTFLAG_OFFSET: list(
                struct.unpack("B" * len(startflags_data_bytes), startflags_data_bytes)
            )
        }

        # Same with start_counts_data
        start_counts_data_bytes = start_counts_data.getvalue()
        start_counts_data_dict = {
            SUBSDK_START_COUNTS_OFFSET: list(
                struct.unpack(
                    "B" * len(start_counts_data_bytes), start_counts_data_bytes
                )
            )
        }

        startflags_data_dict.update(start_counts_data_dict)

        yaml_write(output_path, startflags_data_dict)

        # Write the startflag binary to a non-temp file.
        # yaml_write(Path("./test-startflags.yaml"), startflags_data_dict)

        # If this fails, the rust struct size will need increasing
        assert len(startflags_data_bytes) < MAX_STARTFLAGS

    def init_global_variables(self, output_path: Path, world: World):

        daytime_sky_color_index = world.setting_map.settings[
            "daytime_sky_color"
        ].current_option_index
        nighttime_sky_color_index = world.setting_map.settings[
            "nighttime_sky_color"
        ].current_option_index
        daytime_cloud_color_index = world.setting_map.settings[
            "daytime_cloud_color"
        ].current_option_index
        nighttime_cloud_color_index = world.setting_map.settings[
            "nighttime_cloud_color"
        ].current_option_index

        skip_harp_playing = world.setting("skip_harp_playing").value_index()
        cutoff_game_over_music = world.setting("cutoff_game_over_music").value_index()
        archipelago_item_model = world.setting("archipelago_item_model").value_index()
        goddess_chest_unlock = world.setting("goddess_chest_unlock")
        if goddess_chest_unlock == "unlocked_after_goddess_sword":
            goddess_chest_unlock_mode = 1
        elif goddess_chest_unlock == "unlocked_from_start":
            goddess_chest_unlock_mode = 2
        else:
            goddess_chest_unlock_mode = 0

        sky_keep_goal = world.get_dungeon("Sky Keep").goal_location
        if sky_keep_goal == None:
            sky_keep_beaten_sceneflag = -1
        elif sky_keep_goal.name.endswith("Din"):
            sky_keep_beaten_sceneflag = 61
        elif sky_keep_goal.name.endswith("Nayru"):
            sky_keep_beaten_sceneflag = 62
        elif sky_keep_goal.name.endswith("Farore"):
            sky_keep_beaten_sceneflag = 64

        # Temple of Hylia door: when only 1 or 2 Triforce pieces are needed, the game opens the door
        # itself (flag::handle_triforce_door_flag). 0 = nothing to do (vanilla all-3 or no requirement).
        triforce_door_dynamic = 0
        if world.setting("triforce_required") == "on":
            try:
                _door_pieces = world.setting("triforce_door_pieces").value_as_number()
            except (TypeError, ValueError):
                _door_pieces = 3
            if _door_pieces in (1, 2):
                triforce_door_dynamic = _door_pieces

        # Teleport Trap duration (seconds, 0 = never return). Written into the
        # repurposed padding byte at index 7 of RANDOMIZER_SETTINGS, which must match
        # `teleport_trap_duration` in settings.rs. Clamped to the option's 0-60 range.
        try:
            _teleport_duration = world.setting("teleport_trap_duration").value_as_number()
        except (TypeError, ValueError):
            _teleport_duration = 0
        _teleport_duration = max(0, min(60, _teleport_duration))

        # Item textbox mode (RandomizerSettings.item_textbox_mode, byte 50 of
        # RANDOMIZER_SETTINGS, see item.rs): 0 = Off, 1 = Rupees, 2 = All Filler Items,
        # 3 = All Non-Important, 4 = All. The Archipelago backend defaults to
        # All Filler Items unless the world provides an item_textbox_mode setting.
        try:
            _textbox_mode = int(world.setting("item_textbox_mode").value_index())
        except Exception:
            _textbox_mode = 2
        _textbox_mode = max(0, min(4, _textbox_mode))

        # Grass shuffle on/off (RandomizerSettings.grass_shuffle, byte 51 of RANDOMIZER_SETTINGS
        # at 0x712E54B6F3, see item.rs grass_shuffle_on and grass.asm F/E). 0 = every grass hook
        # takes the vanilla path.
        try:
            _grass_shuffle_flag = 1 if int(world.setting("grass_shuffle").value_index()) != 0 else 0
        except Exception:
            _grass_shuffle_flag = 0

        init_rw_globals_dict = {
            0x712E54B6BC: [
                daytime_sky_color_index,
                nighttime_sky_color_index,
                daytime_cloud_color_index,
                nighttime_cloud_color_index,
            ],  # SKY_CLOUD_COLORS
            0x712E54B6C0: [
                skip_harp_playing,
                sky_keep_beaten_sceneflag,
                cutoff_game_over_music,
                archipelago_item_model,
                goddess_chest_unlock_mode,
                1 if world.setting("bird_statues_need_unlock") == "on" else 0,
                triforce_door_dynamic,
                _teleport_duration,
            ]
            + list(struct.pack("<Q", int(getattr(world, "ap_seed", 0) or 0) & 0xFFFFFFFFFFFFFFFF))
            + list(
                (str(getattr(world, "ap_slot_name", "") or "")[:16] + "\0" * 17)[:17]
                .encode("utf-16-le")
            )
            + [_textbox_mode, _grass_shuffle_flag],  # RANDOMIZER_SETTINGS (+8: ap_seed u64, +16: ap_slot_name [u16; 17], +50: item_textbox_mode, +51: grass_shuffle)
            0x712E5FF020: [
                0xFF,
                0xFF,
                0xFF,
                0xFF,
            ],  # NEXT_TRAP_ID
            0x712E5FF024: [
                0xFF,
                0xFF,
                0xFF,
                0xFF,
            ],  # TRAP_ID
            0x712E5FF028: [
                0x00,
                0x00,
                0x00,
                0x00,
            ],  # TRAP_DURATION
            0x712E5FF02C: [
                random.randint(0, 0xFF),
                random.randint(0, 0xFF),
                random.randint(0, 0xFF),
                random.randint(0, 0xFF),
            ],  # RNG_SEED
            0x712E5FF034: [
                0x00,
                0x00,
                0x00,
                0x00,
            ],  # COLOR_CHANGE_DELAY
            0x712E5FF058: [0x00] * 16,  # BOSS_RUSH_SCENEFLAG_BKP
            0x712E5FF068: [0x00] * 16,  # BOSS_RUSH_DUNGEONFLAG_BKP
            0x712E5FF078: [
                0xFF,
                0xFF,
            ],  # BOSS_RUSH_CURRENT_SCENEINDEX
            0x712E5FF07A: [
                0x00,
                0x0,
            ],  # BOSS_RUSH_STORYFLAG_STATES
        }

        # Write crest custom flags (defaults to 0x3FF = no flag per slot)
        flags = getattr(self, 'crest_custom_flags', [0x3FF, 0x3FF, 0x3FF])
        init_rw_globals_dict[SUBSDK_CREST_CUSTOM_FLAGS_OFFSET] = [
            flags[0] & 0xFF, (flags[0] >> 8) & 0xFF,
            flags[1] & 0xFF, (flags[1] >> 8) & 0xFF,
            flags[2] & 0xFF, (flags[2] >> 8) & 0xFF,
        ]  # CREST_CUSTOM_FLAGS

        # Silent realm "Collect all Tears Reward" custom flags (4 x u16, indexed S000,
        # S100, S200, S300; 0x3FF = no flag). Read by
        # archipelago_silent_realm_tear_fix in item.rs. Sits right after
        # CREST_CUSTOM_FLAGS (see symbols.yaml).
        trial_flags = getattr(self, "trial_reward_custom_flags", [0x3FF] * 4)
        trial_flags = list(trial_flags) + [0x3FF] * (4 - len(trial_flags))
        init_rw_globals_dict[SUBSDK_CREST_CUSTOM_FLAGS_OFFSET + 8] = [
            byte
            for trial_flag in trial_flags[:4]
            for byte in (trial_flag & 0xFF, (trial_flag >> 8) & 0xFF)
        ]  # TRIAL_REWARD_CUSTOM_FLAGS

        # Decoupled Goddess Cubes: per-cube AP custom flag (u16, 0x3FF = none, so the
        # game ignores the slot) and the item id handed out when the cube is struck.
        # Padded to 32 entries each to match the GODDESS_CUBE_* statics.
        cube_flags, cube_item_ids = getattr(
            self, "goddess_cube_arrays", ([0x3FF] * 27, [0] * 27)
        )
        cube_flags = list(cube_flags) + [0x3FF] * (32 - len(cube_flags))
        cube_item_ids = list(cube_item_ids) + [0] * (32 - len(cube_item_ids))
        flag_bytes: list[int] = []
        for cube_flag in cube_flags:
            flag_bytes += [cube_flag & 0xFF, (cube_flag >> 8) & 0xFF]
        # Addresses match GODDESS_CUBE_* in symbols.yaml. They sit next to
        # RANDOMIZER_SETTINGS (a region these patches already write and the game
        # already reads). The magic word is only written when at least one cube
        # has an item, so the game ignores the tables on every other seed.
        if any(cube_flag != 0x3FF for cube_flag in cube_flags):
            init_rw_globals_dict[0x712E54B700] = list(b"CUBE")  # GODDESS_CUBE_MAGIC
        init_rw_globals_dict[0x712E54B710] = flag_bytes  # GODDESS_CUBE_CUSTOM_FLAGS
        init_rw_globals_dict[0x712E54B750] = [
            byte
            for item_id in cube_item_ids
            for byte in (item_id & 0xFF, (item_id >> 8) & 0xFF)
        ]  # GODDESS_CUBE_ITEM_IDS (32 x u16, little endian)

        # Bird Statues Give Items: same layout as the Goddess Cube tables, placed right
        # after them in the patcher-written config area (see symbols.yaml). The magic
        # word is only written when at least one statue has an item.
        statue_flags, statue_item_ids = getattr(
            self, "bird_statue_arrays", ([0x3FF] * 26, [0] * 26)
        )
        statue_flags = list(statue_flags) + [0x3FF] * (32 - len(statue_flags))
        # Mark each region's starting statue (bit 15). Its flag is preset at game
        # start, so the game only gives its item once the player walks up to the
        # statue instead of the moment they drop into the region. The statue data
        # keys are in the same order as BIRD_STATUE_LOCATION_NAMES / item.rs.
        bird_statue_names = list(yaml_load(BIRD_STATUE_DATA_PATH).keys())
        for starting_entrance in (
            "Faron Region Entrance -> Sealed Grounds Statue",
            "Eldin Region Entrance -> Volcano Entrance Statue",
            "Lanayru Region Entrance -> Lanayru Mine Entry Statue",
        ):
            starting_statue = world.get_entrance(starting_entrance).connected_area.name
            if starting_statue in bird_statue_names:
                statue_index = bird_statue_names.index(starting_statue)
                if statue_flags[statue_index] != 0x3FF:
                    statue_flags[statue_index] |= 0x8000  # BIRD_STATUE_STARTING_BIT
        statue_item_ids = list(statue_item_ids) + [0] * (32 - len(statue_item_ids))
        statue_flag_bytes: list[int] = []
        for statue_flag in statue_flags:
            statue_flag_bytes += [statue_flag & 0xFF, (statue_flag >> 8) & 0xFF]
        if any(statue_flag != 0x3FF for statue_flag in statue_flags):
            init_rw_globals_dict[0x712E54B790] = list(b"BIRD")  # BIRD_STATUE_MAGIC
        init_rw_globals_dict[0x712E54B7A0] = statue_flag_bytes  # BIRD_STATUE_CUSTOM_FLAGS
        init_rw_globals_dict[0x712E54B7E0] = [
            byte
            for item_id in statue_item_ids
            for byte in (item_id & 0xFF, (item_id >> 8) & 0xFF)
        ]  # BIRD_STATUE_ITEM_IDS (32 x u16, little endian)

        # Pumpkin Shuffle: position-keyed table directly after the Bird Statue tables
        # (PUMPKIN_TABLE_MAGIC / _COUNT / _ENTRIES in symbols.yaml, one contiguous
        # block). The pumpkin actor's params are wiped at runtime, so the game finds
        # each pumpkin's item by its X/Z position instead. Nothing is written (magic
        # stays zero, so the game ignores it) when no pumpkin has an item.
        pumpkin_entries = getattr(self, "pumpkin_entries", [])
        if pumpkin_entries:
            # Must match PUMPKIN_TABLE_MAX in item.rs / symbols.yaml (12 bytes each)
            assert len(pumpkin_entries) <= 96, "Too many pumpkin table entries"
            pumpkin_table = bytearray(b"PUMP")
            pumpkin_table += struct.pack("<I", len(pumpkin_entries))
            for px_bits, pz_bits, item_word, custom_flag in pumpkin_entries:
                pumpkin_table += struct.pack(
                    "<IIHH", px_bits, pz_bits, item_word, custom_flag
                )
            init_rw_globals_dict[0x712E54B820] = list(pumpkin_table)  # PUMPKIN_TABLE_*

        # Big Pot Shuffle: same position-keyed layout as the pumpkin table, placed right
        # after it (BIG_POT_TABLE_MAGIC 0x712E54BCB0 / _COUNT 0x712E54BCB4 / _ENTRIES
        # 0x712E54BCB8 in symbols.yaml, one contiguous block). All big pots have
        # identical params, so the game finds each pot's item by its X/Z position.
        # Nothing is written (magic stays zero) when no big pot has an item.
        big_pot_entries = getattr(self, "big_pot_entries", [])
        if big_pot_entries:
            # Must match BIG_POT_TABLE_MAX in item.rs / symbols.yaml (12 bytes each)
            assert len(big_pot_entries) <= 16, "Too many big pot table entries"
            big_pot_table = bytearray(b"BGPT")  # 0x54504742 little endian
            big_pot_table += struct.pack("<I", len(big_pot_entries))
            for px_bits, pz_bits, item_word, custom_flag in big_pot_entries:
                big_pot_table += struct.pack(
                    "<IIHH", px_bits, pz_bits, item_word, custom_flag
                )
            init_rw_globals_dict[0x712E54BCB0] = list(big_pot_table)  # BIG_POT_TABLE_*

        # Barrel Shuffle: same position-keyed layout as the pumpkin table, at
        # BARREL_TABLE_MAGIC 0x712E54E000 / _COUNT 0x712E54E004 / _ENTRIES 0x712E54E008
        # in symbols.yaml (after RANDOM_MUSIC_DATA; the gap after the big pot table is
        # too small). Barrel params are unusable, so the game finds each barrel's item
        # by its X/Z position. Nothing is written (magic stays zero) when no barrel has
        # an item.
        barrel_entries = getattr(self, "barrel_entries", [])
        if barrel_entries:
            # Must match BARREL_TABLE_MAX in item.rs / symbols.yaml (12 bytes each)
            assert len(barrel_entries) <= 192, "Too many barrel table entries"
            barrel_table = bytearray(b"RBRL")  # 0x4C524252 little endian
            barrel_table += struct.pack("<I", len(barrel_entries))
            for px_bits, pz_bits, item_word, custom_flag in barrel_entries:
                barrel_table += struct.pack(
                    "<IIHH", px_bits, pz_bits, item_word, custom_flag
                )
            init_rw_globals_dict[0x712E54E000] = list(barrel_table)  # BARREL_TABLE_*

        # Small tree (Bamboo) Shuffle: same position-keyed layout, directly after the
        # barrel table (BAMBOO_TABLE_MAGIC 0x712E54E910 / _COUNT 0x712E54E914 /
        # _ENTRIES 0x712E54E918 in symbols.yaml). Nothing is written (magic stays zero)
        # when no tree has an item.
        bamboo_entries = getattr(self, "bamboo_entries", [])
        print(f"[BAMB] writing tree table: {len(bamboo_entries)} entries")
        if bamboo_entries:
            # Must match BAMBOO_TABLE_MAX in item.rs / symbols.yaml (12 bytes each)
            assert len(bamboo_entries) <= 96, "Too many tree table entries"
            bamboo_table = bytearray(b"BAMB")  # 0x424D4142 little endian
            bamboo_table += struct.pack("<I", len(bamboo_entries))
            for px_bits, pz_bits, item_word, custom_flag in bamboo_entries:
                bamboo_table += struct.pack(
                    "<IIHH", px_bits, pz_bits, item_word, custom_flag
                )
            init_rw_globals_dict[0x712E54E910] = list(bamboo_table)  # BAMBOO_TABLE_*

        # Sign (KanbanS) Shuffle: same position-keyed layout, directly after the bamboo table
        # (SIGN_TABLE_MAGIC 0x712E54EDA0 / _COUNT 0x712E54EDA4 / _ENTRIES 0x712E54EDA8 in
        # symbols.yaml). Nothing is written (magic stays zero) when no sign has an item.
        sign_entries = getattr(self, "sign_entries", [])
        print(f"[SIGN] writing sign table: {len(sign_entries)} entries")
        if sign_entries:
            # Must match SIGN_TABLE_MAX in item.rs / symbols.yaml (12 bytes each)
            assert len(sign_entries) <= 96, "Too many sign table entries"
            sign_table = bytearray(b"SIGN")  # 0x4E474953 little endian
            sign_table += struct.pack("<I", len(sign_entries))
            for px_bits, pz_bits, item_word, custom_flag in sign_entries:
                sign_table += struct.pack(
                    "<IIHH", px_bits, pz_bits, item_word, custom_flag
                )
            init_rw_globals_dict[0x712E54EDA0] = list(sign_table)  # SIGN_TABLE_*

        # Freestanding Item shuffle: stage name + position keyed table at
        # FREESTANDING_TABLE_MAGIC / _COUNT / _ENTRIES (symbols.yaml). Each entry is 20 bytes:
        # stage name (8, zero padded), X bits, Z bits, item word, flag. Nothing is written
        # (magic stays zero) when no freestanding item has an AP check.
        freestanding_entries = getattr(self, "freestanding_entries", [])
        if freestanding_entries:
            # 512 = FREESTANDING_TABLE_MAX in stagepatchhandler.py (24-byte entries)
            assert len(freestanding_entries) <= 512, "Too many freestanding table entries"
            freestanding_table = bytearray(b"FSTD")  # 0x44545346 little endian
            freestanding_table += struct.pack("<I", len(freestanding_entries))
            for stage_bytes, room, layer, px_bits, pz_bits, item_word, flag in freestanding_entries:
                freestanding_table += struct.pack(
                    "<8sBBHIIHH", stage_bytes, room, layer, 0, px_bits, pz_bits, item_word, flag
                )
            init_rw_globals_dict[0x712E54F240] = list(freestanding_table)  # FREESTANDING_TABLE_*

        # Pot shuffle: position keyed table at POT_TABLE_MAGIC / _COUNT / _ENTRIES. Entries
        # are 12 bytes, same layout as the pumpkin table. Nothing is written when no pot has
        # an AP check (magic stays zero, so the game keeps the vanilla drop).
        pot_entries = getattr(self, "pot_entries", [])
        if pot_entries:
            assert len(pot_entries) <= 512, "Too many pot table entries"
            pot_table = bytearray(b"POTS")  # 0x53544F50 little endian
            pot_table += struct.pack("<I", len(pot_entries))
            for stage_bytes, room, layer, px_bits, pz_bits, item_word, custom_flag in pot_entries:
                pot_table += struct.pack(
                    "<8sBBHIIHH", stage_bytes, room, layer, 0, px_bits, pz_bits, item_word, custom_flag
                )
            init_rw_globals_dict[0x712E553000] = list(pot_table)  # POT_TABLE_*

        # Grass blade importance bitmap at BLADE_IMPORTANT_MAGIC / _BITS. Written only when at
        # least one blade placeholder is important; without it the game treats every blade's
        # placeholder as filler-free (progression class) for the mode (see blade_is_important).
        blade_bits = getattr(self, "blade_important_bits", None)
        if blade_bits is not None and any(blade_bits):
            init_rw_globals_dict[0x712E557000] = list(b"BLDI")  # BLADE_IMPORTANT_MAGIC
            init_rw_globals_dict[0x712E557004] = list(bytes(blade_bits))  # BLADE_IMPORTANT_BITS

        # Apply additional symbol initializers provided by stage patch setup.
        global_symbol_values: dict[str, int] = getattr(self, "global_symbol_values", {})
        if "EXTRA_DEMISE_COUNT" in global_symbol_values:
            init_rw_globals_dict[0x712E5FF07F] = [
                global_symbol_values["EXTRA_DEMISE_COUNT"] & 0xFF
            ]

        yaml_write(output_path, init_rw_globals_dict)

        # Write the global variables binary to a non-temp file.
        # yaml_write(Path("./test-global-variables.yaml"), init_globals_dict)

    def create_grass_shuffle_patch(self, output_path: Path, world: World):
        # Grass shuffle code/data changes that used to live in grass.asm. Both are written
        # only when grass shuffle is on, so with it off the game keeps its vanilla bytes:
        #  - E: NOP the checkForHit drop gate (runtime 0x7100e7e178, tbnz w8, #1), so every
        #    cut reaches the drop call (the Rust hook decides what it drops).
        #  - F: the grass kind blade pool sizes (u16 at +0x24 of each 0x28-byte record, 5 kinds,
        #    table at runtime 0x71016825A0) raised to 512. Blade patches need more slots.
        try:
            grass_shuffle_on = int(world.setting("grass_shuffle").value_index()) != 0
        except Exception:
            grass_shuffle_on = False

        grass_shuffle_dict: dict[int, list[int]] = {}

        if grass_shuffle_on:
            # nop (d503201f, little endian)
            grass_shuffle_dict[0x7100E7E178] = [0x1F, 0x20, 0x03, 0xD5]

            grass_kind_table = 0x71016825A0
            grass_kind_count = 5
            grass_kind_stride = 0x28
            grass_kind_pool_offset = 0x24
            grass_pool_slots = 512  # 0x0200, little endian
            for kind in range(grass_kind_count):
                grass_shuffle_dict[
                    grass_kind_table + kind * grass_kind_stride + grass_kind_pool_offset
                ] = [grass_pool_slots & 0xFF, (grass_pool_slots >> 8) & 0xFF]

        yaml_write(output_path, grass_shuffle_dict)

    def create_damage_multiplier_patch(self, output_path: Path, world: World):
        multiplier = world.setting("damage_multiplier").value_as_number()
        # bytes for instruction: mov w8, damage_multiplier
        bytes = 0x52800008 | (multiplier << 5)

        # Reverse order for proper endianess
        damage_multiplier_dict = {
            0x7100A6CD84: [
                bytes & 0x000000FF,
                (bytes & 0x0000FF00) >> 8,
                (bytes & 0x00FF0000) >> 16,
                (bytes & 0xFF000000) >> 24,
            ]
        }

        yaml_write(output_path, damage_multiplier_dict)

    # Bird Statue landing map condition tables (rodata, addresses in the same
    # address space as the .offset values in the asm patches). Each table holds
    # `count` first-half entries (the flag set when the statue is visited) followed
    # by `count` second-half entries (the "HD progression" flag). Entries are
    # 8 bytes: u32 type (0 = scene flag, 1 = story flag) then the value, which is
    # (u16 scene, u16 flag) for scene flags and the flag number for story flags.
    # The landing map shows a statue if either half's flag is set.
    #
    # Every surface statue has an unlock item, including the region entrance
    # statues (Sealed Grounds, Volcano Entrance, Lanayru Mine Entry). Only the two
    # inner Eldin statues (slots 4 and 5) are included too. Values are each statue's table index.
    BIRD_STATUE_MAP_TABLES = (
        (
            0x71013A2434,  # Faron
            10,
            {
                "Behind the Temple Statue": 0,
                "Faron Woods Entry Statue": 1,
                "In the Woods Statue": 2,
                "Viewing Platform Statue": 3,
                "The Great Tree Statue": 4,
                "Forest Temple Statue": 5,
                "Deep Woods Statue": 6,
                "Lake Floria Statue": 7,
                "Floria Waterfall Statue": 8,
                "Sealed Grounds Statue": 9,
            },
        ),
        (
            0x71013A24D4,  # Eldin
            6,
            {
                "Volcano Entrance Statue": 0,
                "Volcano East Statue": 1,
                "Volcano Ascent Statue": 2,
                "Temple Entrance Statue": 3,
                "Inside the Volcano Statue": 4,
                "Inside Fire Sanctuary Statue": 5,
            },
        ),
        (
            0x71013A2534,  # Lanayru
            12,
            {
                "Lanayru Mine Entry Statue": 0,
                "Desert Entrance Statue": 1,
                "West Desert Statue": 2,
                "North Desert Statue": 3,
                "Stone Cache Statue": 4,
                "Desert Gorge Statue": 5,
                "Temple of Time Statue": 6,
                "Ancient Harbour Statue": 7,
                "Skipper's Retreat Statue": 8,
                "Shipyard Statue": 9,
                "Pirate Stronghold Statue": 10,
                "Lanayru Gorge Statue": 11,
            },
        ),
    )

    def create_bird_statue_unlock_patch(self, output_path: Path, world: World):
        # Only needed when statues have to be unlocked. Point each gated statue's
        # landing map condition at its own unlock flag (scene 6, flag = the item's
        # index in ALL_BIRD_STATUE_UNLOCK_ITEMS, which the item sets when it is
        # collected) and disable its "HD progression" flag so nothing else can
        # make it droppable. Touching a statue then only lets you fly up from it.
        if world.setting("bird_statues_need_unlock") != "on":
            return

        unlock_item_names = list(ALL_BIRD_STATUE_UNLOCK_ITEMS)
        patch: dict[int, list[int]] = {}

        for table_address, count, statues in self.BIRD_STATUE_MAP_TABLES:
            for statue_area, index in statues.items():
                flag = unlock_item_names.index(f"{statue_area} Unlock")

                # First half: type 0 (scene flag), scene 6, unlock flag
                patch[table_address + index * 8] = list(
                    struct.pack("<IHH", 0, 6, flag)
                )
                # Second half: type 1 (story flag) with the invalid flag 0xFFFF
                patch[table_address + (index + count) * 8] = list(
                    struct.pack("<II", 1, 0xFFFF)
                )

        yaml_write(output_path, patch)

    def add_shop_data(
        self,
        shop_index: int,
        buy_decide_scale: float,
        put_scale: float,
        target_arrow_height_offset: float,
        itemid: int,
        price: int,
        event_entrypoint: int,
        next_shop_index: int,
        spawn_storyflag: int,
        shop_arc_name: str,
        shop_model_name: str,
        display_height_offset: float,
        trapbits: int,
        sold_out_storyflag: int,
    ):
        self.shop_data[shop_index] = (
            buy_decide_scale,
            put_scale,
            target_arrow_height_offset,
            itemid,
            price,
            event_entrypoint,
            next_shop_index,
            spawn_storyflag,
            shop_arc_name,
            shop_model_name,
            display_height_offset,
            trapbits,
            sold_out_storyflag,
        )

    def create_shop_data_patch(self, output_path: Path):
        shop_item_table_start_address = 0x710164043C
        shop_item_size = 0x54
        shop_data_dict = {}

        for shop_index in self.shop_data:
            item_start_address = shop_item_table_start_address + (
                shop_item_size * shop_index
            )

            for value_index, value in enumerate(self.shop_data[shop_index]):
                if value != -1:
                    if (format := SHOP_ITEM_DATA_FORMATS[value_index]) is not None:
                        value = list(struct.pack(format, value))
                    else:  # must be a string
                        # Handle None values by using empty string
                        if value is None:
                            value = ""
                        value = list(bytes(value + "\0", "ascii"))

                    shop_data_dict[
                        item_start_address + SHOP_ITEM_DATA_OFFSETS[value_index]
                    ] = value

        yaml_write(output_path, shop_data_dict)

        # Write the shop data binary to a non-temp file.
        # yaml_write(Path("./test-shop-data.yaml"), shop_data_dict)

    def create_music_patch(self, output_path: Path, world: World):
        music_rando_setting = world.setting("randomize_music")
        music_data = VANILLA_MUSIC_DATA.copy()
        music_pool: dict[int, list[str]] = {}

        for music_name, music_type in music_data:
            # Shuffle type 2 with type 1
            if music_type == 2:
                music_type = 1

            # Tadtones Melody
            # Add it to type 3 so it can show up in random places but ensure
            # it's also added to type 11 so the vanilla tadtone melody remains
            # unchanged (as non-vanilla tadtone music softlocks).
            if music_name == "F63D5DB51DE748A3729628C659397A49":
                music_pool[11].append(music_name)  # the pool for type 11 already exists
                music_type = 3

            if music_type not in music_pool:
                music_pool[music_type] = [music_name]
            else:
                music_pool[music_type].append(music_name)

        if music_rando_setting != "vanilla":
            for music_type, music_name_list in music_pool.items():
                # Don't shuffle types 10 and 11
                if music_type not in (10, 11) and len(music_name_list) > 1:
                    if music_rando_setting == "shuffle_music_limit_vanilla":
                        derangement = self._get_derangement(len(music_name_list))
                        shuffled_music_name_list = []

                        for track_index in range(len(music_name_list)):
                            shuffled_music_name_list.append(
                                music_name_list[derangement[track_index]]
                            )
                    else:
                        shuffled_music_name_list = music_name_list
                        random.shuffle(shuffled_music_name_list)

                    music_pool[music_type] = shuffled_music_name_list

        shuffled_names = []
        music_type_counter: dict[int, int] = {}

        for music_name, music_type in music_data:
            if music_type == 2:
                music_type = 1

            if music_type not in music_type_counter:
                music_type_counter[music_type] = 0

            music_type_counter[music_type] += 1

            shuffled_music_name = music_pool[music_type][
                music_type_counter[music_type] - 1
            ]

            # print(music_name, shuffled_music_name)
            for char in shuffled_music_name:
                shuffled_names.append(ord(char))

        music_data_dict = {0x712E54C000: shuffled_names}

        yaml_write(output_path, music_data_dict)

        # Write the shop data binary to a non-temp file.
        # yaml_write(Path("./test-music.yaml"), music_data_dict)

    def _is_derangement(self, l: list[int]) -> bool:
        for i, n in enumerate(l):
            if i == n:
                return False
        return True

    def _get_derangement(self, music_list_length: int) -> list[int]:
        # Generates a list of the range [0, music_list_length],
        # shuffled such that no number is at its original index.
        if music_list_length <= 1:
            raise ValueError("Length of music list needs to be at least 2.")

        music_index_list = list(range(music_list_length))
        random.shuffle(music_index_list)

        while not self._is_derangement(music_index_list):
            random.shuffle(music_index_list)

        return music_index_list

    def _get_flags(
        self, startflag_section, onlyif_handler: ConditionalPatchHandler
    ) -> tuple:
        flags = []

        for flag in startflag_section:
            if type(flag) is not int:
                condition = tuple(flag.keys())[0]

                if onlyif_handler.evaluate_onlyif(condition):
                    for onlyif_flag in flag[condition]:
                        flags.append(onlyif_flag)
            else:
                flags.append(flag)

        return tuple(flags)
