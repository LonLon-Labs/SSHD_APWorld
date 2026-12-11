; Start using subsdk8 0x500 bytes into the .text section
; Please leave 0x1000 bytes for this landingpad

; Yes, this in not very optimal. However, this big comparison chain is easier
; to edit and harder to mess up than a more elegant solution. In particular,
; this method makes it very easy to remove functions without having to change
; `w8` across the codebase.

.offset 0x712e0a5500

; custom item gets
cmp w8, #0
b.eq handle_custom_item_get

; don't set AC boko flag on death
cmp w8, #1
b.eq 0x712e0a6500

; startflags
cmp w8, #2
b.eq handle_startflags

; set goddess sword pulled scene flag
cmp w8, #3
b.eq set_goddess_sword_pulled_story_flag

; freestanding item y offset
cmp w8, #4
b.eq fix_freestanding_item_y_offset

; fix sandship boat
cmp w8, #5
b.eq fix_sandship_boat

; handle er cases
cmp w8, #6
b.eq handle_er_cases

; handle er action states
cmp w8, #7
b.eq handle_er_action_states

; fix Sky Keep entrance
cmp w8, #8
b.eq set_stone_of_trials_placed_flag

; update day/night storyflag
cmp w8, #9
b.eq update_day_night_storyflag

cmp w8, #10
b.eq check_night_storyflag

cmp w8, #11
b.eq fix_sky_keep_exit

cmp w8, #12
b.eq check_bucha_local_sceneflag

cmp w8, #13
b.eq handle_crest_hit_give_item

cmp w8, #14
b.eq drop_arrows_bombs_seeds

cmp w8, #15
b.eq drop_nothing

cmp w8, #16
b.eq fix_item_get

cmp w8, #17
b.eq activation_checks_for_goddess_walls

cmp w8, #18
b.eq remove_timeshift_stone_cutscenes

cmp w8, #19
b.eq fix_light_pillars

cmp w8, #20
b.eq _ce_wrapper

cmp w8, #21
b.eq warp_to_start

cmp w8, #22
b.eq update_crystal_count

cmp w8, #23
b.eq check_and_modify_item_actor

cmp w8, #24
b.eq npc_traps

cmp w8, #25
b.eq spawned_actor_traps

cmp w8, #26
b.eq fix_tbox_traps

cmp w8, #27
b.eq handle_effect_timers

cmp w8, #28
b.eq setup_traps

cmp w8, #29
b.eq give_squirrel_item

cmp w8, #30
b.eq should_spawn_eldin_platforms

cmp w8, #31
b.eq horwell_always_interactable

cmp w8, #32
b.eq rotate_freestanding_items

cmp w8, #33
b.eq fix_items_in_sand_piles

cmp w8, #34
b.eq init_appearing_chest_subtype

cmp w8, #35
b.eq spawn_appeared_chest

cmp w8, #36
b.eq hide_appearing_chest

cmp w8, #37
b.eq set_correct_boss_key_positions

cmp w8, #38
b.eq set_random_boss_key_positions

cmp w8, #39
b.eq prevent_minigame_death

cmp w8, #40
b.eq is_kikwi_found

cmp w8, #41
b.eq check_and_set_trial_completion_flag

cmp w8, #42
b.eq try_end_pumpkin_archery

cmp w8, #43
b.eq tgreact_spawn_custom_item

cmp w8, #44
b.eq academy_bell_give_custom_item

cmp w8, #45
b.eq after_item_collection_hook

cmp w8, #46
b.eq get_arc_model_from_item

cmp w8, #47
b.eq get_item_model_name_ptr

cmp w8, #48
b.eq change_model_scale

cmp w8, #49
b.eq main_loop_inject

cmp w8, #50
b.eq activate_back_in_time

cmp w8, #51
b.eq handle_closet_traps

cmp w8, #52
b.eq handle_bucha_traps

cmp w8, #53
b.eq handle_ac_boko_and_heartco_and_digspot_traps

cmp w8, #54
b.eq init_rainbow_colors

cmp w8, #55
b.eq check_stage_on_bucha_interaction

cmp w8, #56
b.eq allow_saving_respawn_info_on_new_file_start

cmp w8, #57
b.eq allow_autosave_on_new_file_start

cmp w8, #58
b.eq require_sword_to_enter_trial_gate

cmp w8, #59
b.eq fix_bottle_items_from_npcs

cmp w8, #60
b.eq check_for_botg_itemflag_for_light_tower

cmp w8, #61
b.eq force_traps_to_have_textboxes

cmp w8, #62
b.eq get_custom_freestanding_item_scale

cmp w8, #63
b.eq not_should_pyrup_breathe_fire

cmp w8, #64
b.eq prevent_pyrup_fire_when_underground2

cmp w8, #65
b.eq set_top_dowsing_icon

cmp w8, #66
b.eq load_additional_sfx

cmp w8, #67
b.eq assign_item_textbox_collection_sfx

cmp w8, #68
b.eq get_silent_realm_item_glow_color

cmp w8, #69 ; nice
b.eq give_tadtone_random_item

cmp w8, #70
b.eq check_tadtone_counter_before_song_event

cmp w8, #71
b.eq set_shop_sold_out_storyflag

cmp w8, #72
b.eq check_shop_sold_out_storyflag

cmp w8, #73
b.eq handle_shop_traps

cmp w8, #74
b.eq rotate_shop_items

cmp w8, #75
b.eq set_shop_display_height

cmp w8, #76
b.eq set_boko_base_restricted_sword_flag_before_event

cmp w8, #77
b.eq remove_vanilla_tms_sword_pull_textbox

cmp w8, #78
b.eq fix_boko_base_sword_model

cmp w8, #79
b.eq check_local_sceneflag

cmp w8, #80
b.eq spawn_tree_of_life_item

cmp w8, #81
b.eq fix_memory_leak

cmp w8, #82
b.eq load_custom_bzs

cmp w8, #83
b.eq use_custom_bzs

cmp w8, #84
b.eq check_should_spawn_horwell

cmp w8, #85
b.eq check_should_spawn_remlit

cmp w8, #86
b.eq require_sword_to_enter_sacred_realm

cmp w8, #87
b.eq set_help_menu_strings

cmp w8, #88
b.eq left_justify_help_text

cmp w8, #89
b.eq custom_help_menu_state_change

cmp w8, #90
b.eq check_help_index_bounds

cmp w8, #91
b.eq shop_use_progressive_models

cmp w8, #92
b.eq get_tablet_keyframe_count

cmp w8, #93
b.eq override_inventory_caption_item_text

cmp w8, #94
b.eq randomize_music

cmp w8, #95
b.eq prefer_object_folder_for_stage_arcs

cmp w8, #96
b.eq setup_registers_for_general_modreplace

cmp w8, #97
b.eq prefer_modreplace_for_general_arcs

cmp w8, #98
b.eq setup_gossip_stone_item_params

cmp w8, #99
b.eq check_sailcloth_for_air_vents

cmp w8, #100
b.eq require_sailcloth_and_loftwing_to_fly_to_sky

cmp w8, #101
b.eq voidout_near_skyloft_or_light_pillars_without_sailcloth

; shop item buy decide position
cmp w8, #102
b.eq get_shop_item_move_target

; Fi proactive alert override
cmp w8, #103
b.eq fi_proactive_alert_override

; Fi can't-drop gate
cmp w8, #104
b.eq fi_cant_drop_gate_pending

; DEBUG (remove after the sky test): FUN_7100a69ccc entry counter
cmp w8, #105
b.eq fi_dbg_entry

; DEBUG (remove after the sky test): before the Fi event request call
; (x0 = Fi object, x1 = request struct)
cmp w8, #106
b.eq fi_dbg_request_pre

; DEBUG (remove after the sky test): after the Fi event request call
; (x0 = result of FUN_7100b70290)
cmp w8, #107
b.eq fi_dbg_request_post

; Pot sanity: item drop when a pot breaks (x5 = pot actor)
cmp w8, #108
b.eq pot_spawn_custom_item

; File select slot name display (apseed_ui.rs): file select state + cursor
; (x0 = file select scene object)
cmp w8, #109
b.eq apseed_ui_fs_hook

; File select slot name display: label getter entry
; (x0 = message file index, x1 = label)
cmp w8, #110
b.eq apseed_ui_label_hook

; File select slot name display: label getter epilogue
; (x0 = string pointer about to be returned; returns the pointer to use)
cmp w8, #111
b.eq apseed_ui_label_ret_hook

; Demise (BLastBoss) defeated: sets the goal storyflag (x0 = boss actor)
cmp w8, #112
b.eq demise_defeated_hook

; Speed target scale (x0 = unused; s0 = walking-speed target in, scaled target out)
; Called from speed-target-scale.asm via the stub at 0x7100659ca0.
cmp w8, #113
b.eq speed_target_scale_hook

; Ganbari gauge hide (x0 = dLytMeterGanbariGauge_c). Called from
; ganbari-gauge-hide.asm on entry to execute(). Hides the stamina/air gauge
; while infinite stamina is on (lyt.rs).
cmp w8, #114
b.eq ganbari_gauge_execute_hook

; Grass shuffle (grass.asm). Cut drop (x5 = blade base).
cmp w8, #115
b.eq grass_cut_drop_hook

; Grass shuffle. Blade created (x0 = blade base).
cmp w8, #116
b.eq grass_blade_init_hook

; Grass shuffle. Patch actorPostCreate entry (x0 = patch actor).
cmp w8, #117
b.eq grass_patch_begin_hook

; Grass shuffle. spawnSingleGrass entry; returns 1 to skip a collected patch.
cmp w8, #118
b.eq grass_spawn_skip_hook

; Grass blade count (index 119). Called from the stub at 0x7100659d20 (grass.asm G).
; (w0 = random fraction, w1 = valid spawn points, x2 = patch) -> w0 = blade count.
cmp w8, #119
b.eq grass_blade_count_hook

; Grass RNG site D (index 120): hash of the inline candidate position. Returns
; w8 = hash through the bl in the game-side stub at 0x7100659f68 (grass-rng.asm).
cmp w8, #120
b.eq grass_inline_rng_hook

; Small tree shuffle (bamboo.asm). Landing drop: x0 = tree actor, runs before the vanilla
; drop fetch in the landing block (Ghidra 0x7100706F28).
cmp w8, #121
b.eq bamboo_cut_drop_hook

; Small tree shuffle (bamboo.asm). Fall start: x0 = tree actor, runs when the cut starts
; (Fall state init, Ghidra 0x7100706BE4).
cmp w8, #122
b.eq bamboo_fall_start_hook

; Sign shuffle (sign.asm). PullOut init (x0 = sign actor, Ghidra 0x71004EFDA8).
cmp w8, #123
b.eq sign_cut_hook

; Sign Wait update (sign_wait_hook, Ghidra 0x71004EF804, runtime 0x71004F3804): drops the
; item on the hit's rising edge.
cmp w8, #124
b.eq sign_wait_hook

cmp w8, #125
b.eq type1_dispatch_hook

; Tornadoes Don't Spawn gate (tornado-spawn.asm stub at 0x7100659e80).
; Returns w0 = 1 while the cheat is on (cheats.rs tornado_spawn_gate_hook).
cmp w8, #126
b.eq tornado_spawn_gate_hook

cmp w8, #127
b.eq 0x712e0a6600

cmp w8, #128
b.eq 0x712e0a6700

ret ; this should never be reached

; Wrapper for custom_event_commands.
; Executes the two replaced game instructions (ldrh w8 + mov w21)
; OUTSIDE the Rust function's epilogue, so the compiler can never
; clobber w21 — fixing the type-3 event-flow crash.
_ce_wrapper:
    stp x30, x0, [sp, #-32]!
    str x1, [sp, #16]
    bl custom_event_commands
    ldr x1, [sp, #16]
    ldp x30, x0, [sp], #32
    ; Replaced instructions
    ldrh w8, [x1, #0xa]
    mov w21, #1
    ret
    
;
; Grass RNG site D routine (landingpad index 120). Replaces the global LCG read
; `ldr w8, [x26, #0x3e0]` in the inline candidate loop of actorPostCreate (Ghidra
; 0x7100e774f0). Hashes the candidate position: s10 = inner loop x, s12 = outer
; loop z (both callee-saved, untouched by this routine). Uses only x16/x17 and w8.
.global grass_inline_rng_hook
grass_inline_rng_hook:
fmov w16, s10
fmov w17, s12
eor w16, w16, w17, lsl #13
eor w16, w16, w16, lsr #17
eor w16, w16, w16, lsl #5
eor w16, w16, w17, ror #11
eor w16, w16, w16, lsr #15
eor w16, w16, w16, lsl #7
mov w8, w16
ret

; Flow type-1 dispatch hook (fix-collecting-items.asm, Ghidra 0xdb34a4). Replaces the handler
; load in the executor: x23 = flow manager, x26 = current element. Returns x8 = the handler to
; call. While the silent item-get window is open, type1_should_skip advances the flow past a
; message element, and x8 becomes a no-op that returns "continue".
.global type1_dispatch_hook
type1_dispatch_hook:
    stp x30, xzr, [sp, #-16]!
    mov x0, x23
    mov x1, x26
    bl type1_should_skip
    cbnz w0, 1f
    ldr x8, [x23]
    ldr x8, [x8, #0x40]
    ldp x30, xzr, [sp], #16
    ret
1:
    adr x8, type1_skip_noop
    ldp x30, xzr, [sp], #16
    ret
type1_skip_noop:
    mov w0, #1
    ret

; ends at 0x712e0a7000
