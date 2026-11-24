# The oracle's warm sample (2026-11-24)

Ben ruled (2026-11-24, job note on Z6QWCB) that the warm suite keeps an intentional
sample of `ldh-oracle`'s tests and sends the rest to the pre-release suite. The warm
suite had passed its 30 s line and `ldh-oracle`'s `it` binary was most of it.

## What changed

1237 of the 1519 warm tests in `crates/ldh-oracle/tests/it/` are renamed
`prerelease_<name>` and marked `#[ignore = "pre-release: oracle sample, one full-path
smoke per module stays warm"]`. No assertion changed. `scripts/pre-release.sh` already
runs every `prerelease_` test of a crate that has one (`-- --ignored prerelease --skip
prerelease_timing`), so the moved tests run there with no script change; each uses
`support::workdir`, so they run in parallel.

## The rule

Per module (one file in `tests/it/`), the warm suite keeps:

1. The cheapest test that still launches gbcli (compile, ROM, compare): the cheapest
   with a solo wall time of at least 0.05 s, since a test below that never started gbcli
   (a refusal or a plan check). A module whose tests are all gbcli-free keeps its
   cheapest test, and that is the weak spot of the rule (24 modules, marked below by a
   time under 0.05 s).
2. Every test whose doc comment marks it the probe of a finding: it matches
   `Review rvN F<k>`, `Red before|after|until|when|where`, `made the ... red ... pass`
   or `found` (13 tests). The comments are the only record of "caught a real bug" that
   a script can read; `git log -S` finds no such marker per test. A probe that found a
   bug without saying so in its comment is not kept, so a reviewer who knows of one
   should add it back by deleting its `prerelease_` and `#[ignore]`.

> **Correction (2026-11-24, review rv274, leaf IA2hv1).** The matcher in rule 2 kept 13
> probes but understated the finding probes: 11 more demoted tests have a doc comment
> that cites a finding in other words (`rv160 S1` twice in `banks_plan`, `rv248` in
> `copy_loops`, `rv153 F2` in `cut_fixes`, `rv192 F1` to `F3` in `for_snapshots`, `rv148`
> in `lang_spills`, `rv174 F1` in `race_waits`, `rv187 F4` in `raster_hud`, and
> `mul32s_bit_loop_reads_no_wram` (`rv219 F1`) in `rv219_probes`). They are warm again
> (`prerelease_` and the `#[ignore]` dropped, no assertion changed), so the counts above
> and the "Kept per module" table undercount those eight modules' kept tests by those
> numbers, and the warm `ldh-oracle::it` count is 293. `cargo test --quiet --workspace`
> (second run, `date +%s` around it, `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli`)
> took 23 s after, twice. The 496 `rv<N>_`-named tests stay pre-release. Four modules,
> `plat_built`, `rv134_probes`, `sok_built` and `stored_refs`, have no warm test: every
> test in them was ignored before the sample was cut, so "each module keeps its cheapest"
> is false for them. The caller-store probe `mul32s_caller_stores_the_high_half_in_hram_not_wram`
> also names `rv219 F1` and is still pre-release.

Tests already ignored (126: the earlier pre-release tests and red probes) are untouched.

## Times

Tool and flags: `python3 -I scripts/suite_times.py --per-test-over 2 --top 2000` (each
test run alone, `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli`) for the before
figures; `python3 -I scripts/suite_times.py --per-test-over 1000` for the binary
figures; `date +%s` around `cargo test --quiet --workspace` (second run) for the suite.
The machine was loaded throughout (load average 5 to 15 on 18 CPUs; another build was
running), so the figures are upper bounds.

| | before | after |
|---|---|---|
| `ldh-oracle::it`, wall (default threads) | 29.5 s (438 CPU-s) | 3.7 to 4.7 s (47 to 67 CPU-s) |
| `ldh-oracle::it`, tests run | 1519 | 282 (plus 1237 moved, 126 already ignored) |
| sum of all test binaries, wall | 52.6 s (load 14.9) | 23.4 to 24.2 s (load 11 to 13) |
| `cargo test --quiet --workspace`, wall | not timed (sum above) | 23 s (load 5 to 8) |
| solo-wall sum of oracle tests, one at a time | 317.8 s | 48.4 s |

The warm suite is under the 30 s line but not under 20 s: the next binaries are
`ldh::it` (8.2 s wall, 108 CPU-s), `ldh-interp::it` (3.0 s), `ldh-check::it` (2.9 s)
and `ldh-lower::it` (2.1 s). They were not touched. Re-time on a quiet machine.

## Kept per module

Columns: module, tests moved, tests kept (why, solo wall time).

| module | moved | kept |
|---|---|---|
| `allow_tear_rom` | 10 | `a_losing_branchs_finally_inside_the_block_is_opted_in` (cheapest, 0.11 s) |
| `angles` | 1 | `heading_and_bearing_through_fns_agree` (cheapest, 0.17 s) |
| `anims` | 0 | `animations_agree_with_the_interpreter` (cheapest, 0.17 s) |
| `any_arrays` | 2 | `any_over_256_elements_and_its_short_circuit_agree` (cheapest, 0.14 s) |
| `array_rule_values` | 16 | `a_late_argument_walks_its_own_pool` (cheapest, 0.11 s) |
| `arrays` | 1 | `arrays_tables_and_wide_products_agree_with_the_interpreter` (cheapest, 0.16 s) |
| `bands` | 2 | `a_band_line_both_sides_trace_is_compared` (cheapest, 0.00 s) |
| `banked_symbols` | 2 | `a_banked_address_in_no_known_bank_names_no_label` (cheapest, 0.00 s) |
| `banks_plan` | 14 | `the_routine_fill_is_monotone_in_rom0s_room` (cheapest, 0.14 s), `only_a_routines_trampoline_names_its_entry_in_a_banked_game` (finding, 0.62 s) |
| `banks_rom` | 1 | `a_game_placed_in_six_banks_by_hand_agrees_with_the_interpreter` (cheapest, 0.16 s) |
| `bg_pal_rom` | 5 | `a_seamless_goto_resets_the_palette_on_both_executors` (cheapest, 0.13 s) |
| `blit_rom` | 7 | `a_blit_in_the_first_tick_agrees` (cheapest, 0.11 s) |
| `build_deadline` | 4 | `a_directory_reached_twice_is_counted_once` (cheapest, 0.00 s) |
| `built_roms` | 4 | `a_linker_error_on_a_section_maps_back_to_its_ldh_line` (cheapest, 0.05 s) |
| `builtin_font` | 3 | `a_menu_with_its_cursor_in_the_built_in_font_agrees` (cheapest, 0.12 s) |
| `calls` | 5 | `a_guard_let_spawn_in_a_routine_agrees_with_the_interpreter` (cheapest, 0.12 s) |
| `camera` | 10 | `a_camera_over_a_one_screen_map_agrees_with_the_interpreter` (cheapest, 0.13 s) |
| `canvas_compare` | 2 | `a_record_without_canvases_has_no_canvas_paths_and_keeps_its_json` (cheapest, 0.00 s) |
| `canvas_edges` | 9 | `a_heavy_first_tick_fits_the_oracles_boundary` (cheapest, 0.12 s) |
| `canvas_rom` | 6 | `extent_agrees_each_way` (cheapest, 0.11 s), `the_trickle_waits_behind_a_torn_backlog` (finding, 0.14 s), `the_trickles_cursor_moves_past_each_tile_it_lands` (finding, 0.14 s) |
| `canvas_saves` | 3 | `a_restore_in_another_scene_lands_when_the_naming_scene_starts` (cheapest, 0.13 s) |
| `cartridge` | 1 | `a_32k_order_program_has_no_mapper_and_agrees_with_the_interpreter` (cheapest, 0.20 s) |
| `cell16_settile` | 2 | `a_set_cell_lands_the_tiles_the_picture_draws` (cheapest, 0.12 s) |
| `clear_rom` | 5 | `clear_bg_in_the_first_tick_lands_at_once` (cheapest, 0.23 s) |
| `compare` | 11 | `a_live_actor_is_compared_by_liveness_then_by_fields_while_live_on_both` (cheapest, 0.00 s) |
| `compare_display` | 4 | `a_display_field_differs_where_its_values_do` (cheapest, 0.00 s) |
| `composites` | 0 | `records_and_vectors_in_fields_agree_with_the_interpreter` (cheapest, 0.14 s) |
| `construction_order` | 10 | `a_calls_later_arguments_default_runs_after_the_earlier_argument` (cheapest, 0.11 s), `a_late_spawns_effectful_arguments_into_a_pool_that_fills_agree` (finding, 0.11 s) |
| `copy_loops` | 5 | `copies_between_arrays_agree` (cheapest, 0.14 s) |
| `cut_fixes` | 3 | `the_next_scene_start_drops_a_handed_fade_in_from_the_screen` (cheapest, 0.12 s) |
| `cut_tasks` | 5 | `a_goto_in_a_tasks_cut_body_agrees_with_the_interpreter` (cheapest, 0.12 s) |
| `cuts` | 8 | `cut_bare_in_a_scene_runs_its_body_between_ticks` (cheapest, 0.12 s) |
| `cycle_blit_window_agree` | 11 | `a_par_in_a_fn_with_a_result_agrees` (cheapest, 0.11 s) |
| `default_spawns` | 4 | `a_default_that_kills_every_pool_member_stops_each_spawner` (cheapest, 0.11 s) |
| `default_stops` | 13 | `a_default_that_emits_a_killing_event_stops_the_spawner` (cheapest, 0.11 s) |
| `dir_temps` | 1 | `a_dir_from_a_temporary_steps_a_position` (cheapest, 0.12 s) |
| `driver_banks` | 2 | `a_driver_that_does_not_fit_beside_the_songs_stays_in_rom0` (cheapest, 0.01 s) |
| `edits_maps` | 10 | `an_edits_map_no_scene_shows_agrees` (cheapest, 0.11 s) |
| `emit_tear_rom` | 4 | `a_handler_entered_both_inside_and_outside_the_block_agrees` (cheapest, 0.11 s) |
| `every_waits` | 2 | `every_body_returns_after_a_wait` (cheapest, 0.13 s) |
| `for_snapshots` | 16 | `a_kill_of_another_actor_reads_in_place` (cheapest, 0.11 s) |
| `for_tables` | 14 | `a_body_that_writes_the_array_it_walks_agrees` (cheapest, 0.11 s) |
| `frame_pages` | 1 | `a_frame_past_a_page_agrees_with_the_rom_built_with_no_passes` (cheapest, 0.17 s) |
| `full_drain` | 4 | `a_drain_of_the_whole_budget_beside_bands_from_line_0_agrees` (cheapest, 0.20 s) |
| `gb_rows` | 4 | `flat_compares_agree_across_their_carries` (cheapest, 0.13 s) |
| `gb_track` | 1 | `what_the_tracker_forgets_agrees_with_the_interpreter` (cheapest, 0.15 s) |
| `gb_track_rules` | 9 | `a_known_byte_is_not_loaded_or_stored_again` (cheapest, 0.00 s) |
| `halt_windows` | 2 | `a_cut_that_lands_just_before_the_halt_agrees` (cheapest, 0.19 s) |
| `handle_maps` | 2 | `a_cell_16_handle_writes_the_ram_and_the_edits_map_it_names` (cheapest, 0.24 s) |
| `hud` | 1 | `text_over_a_map_agrees_with_the_interpreter` (cheapest, 0.13 s) |
| `hud_lag` | 4 | `a_hud_scene_that_never_lags_agrees` (cheapest, 0.17 s) |
| `inout_cursors` | 1 | `statements_reading_several_computed_indexes_agree` (cheapest, 0.13 s) |
| `kernel_words_emit` | 1 | `a_kernel_whose_words_are_missing_is_refused_by_name` (cheapest, 0.01 s) |
| `lang_actor_forms` | 2 | `an_events_payload_agrees` (cheapest, 0.11 s) |
| `lang_actors` | 8 | `a_destructuring_let_agrees_with_the_interpreter` (cheapest, 0.11 s) |
| `lang_arith` | 4 | `a_vector_times_or_divided_by_a_scalar_agrees_with_the_interpreter` (cheapest, 0.14 s) |
| `lang_array_args` | 1 | `a_task_copies_its_array_argument_as_the_interpreter_does` (cheapest, 0.12 s) |
| `lang_array_rules` | 2 | `rules_that_fold_start_and_assign_their_elements` (cheapest, 0.11 s) |
| `lang_field_defaults` | 5 | `a_default_that_kills_its_own_actor_agrees` (cheapest, 0.11 s) |
| `lang_fixed_mul` | 0 | `a_fixed_point_product_by_a_power_of_two_agrees_with_the_interpreter` (cheapest, 0.12 s) |
| `lang_for_break` | 1 | `break_and_continue_in_a_pool_walk_agree_with_the_interpreter` (cheapest, 0.12 s) |
| `lang_match` | 4 | `a_dir_var_started_at_a_member_agrees_with_the_interpreter` (cheapest, 0.12 s) |
| `lang_pool_chains` | 5 | `a_pools_subscript_reads_live_members_only` (cheapest, 0.11 s), `rv174_unspawned_pool_before_a_used_one` (finding, 0.11 s) |
| `lang_ranges` | 2 | `ranges_in_a_script_agree_with_the_interpreter` (cheapest, 0.13 s) |
| `lang_record_arrays` | 1 | `arrays_of_unions_and_of_arrays_agree_with_the_interpreter` (cheapest, 0.16 s) |
| `lang_repeat` | 4 | `a_repeat_first_in_an_emitted_handler_agrees_with_the_interpreter` (cheapest, 0.12 s) |
| `lang_shifts` | 1 | `computed_shifts_in_routines_agree_with_the_interpreter` (cheapest, 0.13 s) |
| `lang_spawn_values` | 5 | `a_guard_let_of_a_stored_spawns_reference_agrees` (cheapest, 0.11 s) |
| `lang_spills` | 1 | `an_expression_past_eight_bytes_of_temporaries_agrees_with_the_interpreter` (cheapest, 0.15 s) |
| `lang_trail_frames` | 4 | `calls_passing_a_record_and_a_vector_agree_with_the_interpreter` (cheapest, 0.12 s) |
| `lang_unions` | 7 | `a_record_var_with_no_initializer_starts_at_its_defaults_on_the_rom` (cheapest, 0.11 s) |
| `lang_vector_ops` | 2 | `a_single_actor_reading_its_own_vector_through_its_name_agrees` (cheapest, 0.11 s) |
| `local_writes` | 2 | `a_guard_let_binder_outlives_a_write_to_its_local` (cheapest, 0.11 s) |
| `lowered_layouts` | 0 | `the_plan_reads_every_order_programs_lowered_layout` (cheapest, 0.03 s) |
| `map_banks` | 7 | `a_game_whose_maps_pass_rom0_builds_banked_and_agrees` (cheapest, 0.47 s) |
| `maps` | 2 | `props_at_and_tile_at_agree_with_the_interpreter` (cheapest, 0.16 s) |
| `menu_disabled` | 2 | `a_menu_with_a_computed_disabled_item_and_a_start_agrees` (cheapest, 0.20 s) |
| `menu_starts` | 1 | `a_menu_picked_by_the_language_with_a_run_time_start_agrees` (cheapest, 0.44 s) |
| `menu_targets` | 5 | `a_targets_menu_with_no_living_entry_answers_only_b` (cheapest, 0.17 s) |
| `min_max_ticks` | 1 | `ticks_agrees_with_the_interpreter` (cheapest, 0.11 s) |
| `more_blank` | 2 | `a_blank_that_waits_for_room_agrees` (cheapest, 0.14 s) |
| `music_rom` | 1 | `constant_arrays_of_records_at_a_computed_index_agree_with_the_interpreter` (cheapest, 0.14 s) |
| `never_live_kills` | 1 | `a_kill_of_a_never_live_payload_through_a_parameter_agrees_to_the_stop` (cheapest, 0.21 s) |
| `opt_peep` | 1 | `the_platformers_code_reloads_nothing_it_just_stored` (cheapest, 0.15 s) |
| `parts_banks` | 0 | `a_banked_games_parts_stores_build_past_rom0` (cheapest, 0.22 s), `a_part_past_255_tiles_is_refused_by_name` (finding, 0.01 s) |
| `phase4_kill` | 0 | `a_side_that_kills_the_other_slot_enters_its_remaining_handlers` (cheapest, 0.01 s) |
| `place_order` | 11 | `a_compound_field_below_an_element_reads_its_index_once_first` (cheapest, 0.11 s) |
| `placed_alias` | 2 | `by_value_scalar_after_emit` (cheapest, 0.11 s) |
| `placed_contexts` | 7 | `placed_doubling_chain` (cheapest, 0.05 s) |
| `placed_mixed` | 4 | `goto_through_a_proc_in_a_waiting_walk` (cheapest, 0.12 s) |
| `placed_procs` | 25 | `placed_a_goto_in_a_proc_in_an_assignment_stops_the_trail` (cheapest, 0.11 s) |
| `plan` | 17 | `a_boundary_runs_to_the_next_tick_reading_every_layout_byte` (cheapest, 0.00 s) |
| `plan_display` | 5 | `a_display_measured_or_scoped_entry_the_harness_cannot_read_is_refused` (cheapest, 0.00 s), `the_scene_start_counter_is_accepted_and_not_read` (finding, 0.00 s) |
| `pong_built` | 0 | `pong_score_agrees_with_the_built_rom` (cheapest, 0.73 s) |
| `pong_forms_rom` | 0 | `pongs_value_forms_agree_at_their_boundaries` (cheapest, 0.13 s) |
| `pong_sprites` | 3 | `sprites_without_a_write_queue_are_a_lowering_defect` (cheapest, 0.01 s) |
| `pong_tones` | 0 | `pong01_tones_agree_with_the_built_rom` (cheapest, 0.37 s) |
| `pool_args` | 0 | `pools_passed_to_procs_and_fns_agree` (cheapest, 0.14 s) |
| `pool_spawns` | 1 | `spawns_into_pool_parameters_agree` (cheapest, 0.14 s) |
| `power_on_starts` | 4 | `a_non_folding_let_read_in_a_script_agrees_from_tick_0` (cheapest, 0.11 s) |
| `proc_races_rom` | 6 | `a_break_out_of_a_race_in_a_proc_runs_its_finally` (cheapest, 0.11 s) |
| `px_arrays` | 0 | `px_arrays_at_a_computed_index_agree` (cheapest, 0.12 s) |
| `queue_blocked` | 3 | `a_seamless_draw_past_640_bytes_builds_and_agrees` (cheapest, 0.14 s) |
| `queue_charges` | 1 | `the_charges_agree_with_the_interpreter` (cheapest, 0.13 s) |
| `queue_end` | 0 | `a_record_ending_at_queue_end_leaves_room_for_the_wrap` (cheapest, 0.12 s) |
| `queue_fill` | 0 | `a_whole_map_of_fills_drains_as_the_interpreters_clear_and_lands_every_cell` (cheapest, 0.12 s) |
| `r7_levers` | 4 | `props_at_through_a_handle_costs_one_fused_read` (cheapest, 0.11 s) |
| `race_finally` | 5 | `a_goto_runs_its_own_and_the_old_scenes_finallys` (cheapest, 0.12 s) |
| `race_rest` | 15 | `a_finally_holds_a_return_a_race_a_par_and_a_suspend` (cheapest, 0.12 s) |
| `race_waits` | 13 | `own_kill_in_a_first_branch_control` (cheapest, 0.11 s) |
| `races` | 8 | `a_chain_of_later_winners_in_one_tick_agrees_with_the_interpreter` (cheapest, 0.12 s) |
| `raise_awaits` | 3 | `an_actors_raised_handler_awaiting_a_yielding_task` (cheapest, 0.13 s) |
| `rand_spans` | 4 | `rand_at_the_edges_of_its_computed_range_agrees` (cheapest, 0.14 s) |
| `raster_hud` | 7 | `a_bottom_hud_and_messages_over_bands_show_as_the_interpreters` (cheapest, 0.12 s), `a_lag_frame_after_a_seamless_goto_between_hud_scenes_shows_the_last_window` (finding, 0.38 s), `a_full_drain_beside_a_hud_and_bands_from_line_0_agrees` (finding, 0.22 s) |
| `raster_rom` | 7 | `both_by_line_second_write_lands_before_the_next_line_is_drawn` (cheapest, 0.22 s), `a_seamless_change_shows_the_new_scenes_bands_from_its_first_frame` (finding, 1.64 s) |
| `raster_s4` | 1 | `raster_without_the_unbuilt_forms_agrees_with_the_interpreter_on_the_rom` (cheapest, 0.38 s) |
| `reach_positions_agree` | 2 | `a_rows_cast_hole_agrees` (cheapest, 0.12 s) |
| `read_blocks` | 2 | `a_blocks_bytes_decode_as_the_bytes_read_one_by_one` (cheapest, 0.00 s) |
| `recycle_refs` | 3 | `a_for_item_reads_none_after_its_replacement` (cheapest, 0.11 s) |
| `recycle_rom` | 3 | `a_for_body_spawning_into_its_full_recycle_pool_agrees` (cheapest, 0.11 s) |
| `ref_fields` | 1 | `fields_through_checked_script_references_agree` (cheapest, 0.14 s) |
| `repaint_rom` | 3 | `repaint_past_a_full_edits_log_does_what_the_statement_does` (cheapest, 0.22 s) |
| `reseed_rom` | 0 | `a_reseed_agrees_with_the_interpreter` (cheapest, 0.14 s) |
| `rv102_probes` | 1 | `rv102_a_source_linked_under_two_names_is_two_rgbasm_runs` (cheapest, 0.00 s) |
| `rv113_fixes` | 3 | `a_two_byte_local_survives_an_emit` (cheapest, 0.11 s) |
| `rv113_probes` | 12 | `rv113_a_second_on_hit_after_the_first_kills` (cheapest, 0.11 s) |
| `rv114_probes` | 7 | `rv114_actor_field_starts` (cheapest, 0.11 s), `rv114_mixed_compare_u16_i8` (finding, 0.12 s) |
| `rv117_probes` | 13 | `rv117_and_as_a_value` (cheapest, 0.11 s) |
| `rv119_probes` | 5 | `rv119_a_first_tick_past_the_queue_bytes` (cheapest, 0.11 s) |
| `rv121_probes` | 0 | `rv121_sprites_without_text_leave_the_background_blank` (cheapest, 0.13 s) |
| `rv124_probes` | 15 | `rv124_callee_for_loop_keeps_caller_base` (cheapest, 0.11 s) |
| `rv126_probes` | 13 | `rv126_spawn_of_a_vector_field` (cheapest, 0.11 s) |
| `rv128_probes` | 12 | `rv128_narrow_literal_lets_agree` (cheapest, 0.11 s) |
| `rv129_probes` | 8 | `rv129_a_goto_in_a_later_branch_agrees` (cheapest, 0.12 s) |
| `rv131_probes` | 8 | `rv131_a_record_passed_to_a_task_is_its_value_at_the_await` (cheapest, 0.11 s) |
| `rv132_probes` | 1 | `rv132_u32_product_lowers_but_does_not_emit` (cheapest, 0.11 s) |
| `rv135_probes` | 1 | `rv135_any_over_a_pool_another_scene_holds_agrees_or_is_refused` (cheapest, 0.11 s) |
| `rv137_probes` | 4 | `rv137_f1_a_proc_passed_two_reference_calls_keeps_both` (cheapest, 0.11 s) |
| `rv139_probes` | 0 | `rv139_a_callees_stores_through_inout_to_its_callers_local_agree` (cheapest, 0.12 s) |
| `rv141_probes` | 4 | `rv141_a_tick_room_two_bytes_short_of_the_end_agrees` (cheapest, 0.12 s) |
| `rv143_probes` | 4 | `rv143_a_byte_stepped_in_memory_is_read_again` (cheapest, 0.12 s) |
| `rv144_probes` | 4 | `rv144_a_cell16_settile_cut_by_the_budget_shows_its_top_row` (cheapest, 0.11 s) |
| `rv147_probes` | 8 | `rv147_camera_named_only_in_a_place_index` (cheapest, 0.11 s) |
| `rv148_probes` | 6 | `rv148_every_dir_as_a_unit_vector` (cheapest, 0.11 s) |
| `rv149_probes` | 1 | `rv149_two_scenes_with_maps_build` (cheapest, 0.12 s) |
| `rv151_probes` | 6 | `rv151_a_call_in_a_repeat_a_while_and_an_every` (cheapest, 0.11 s) |
| `rv152_probes` | 4 | `rv152_stored_reference_to_a_despawned_point_actor_reads_none` (cheapest, 0.27 s) |
| `rv153_probes` | 13 | `rv153_a_cut_in_an_every_handler_is_refused_or_agrees` (cheapest, 0.13 s) |
| `rv154_probes` | 4 | `rv154_a_px_product_agrees` (cheapest, 0.11 s) |
| `rv155_probes` | 9 | `rv155_a_bare_cut_in_a_gotos_tick_is_dropped` (cheapest, 0.12 s) |
| `rv158_probes` | 0 | `rv158_constant_chains_agree_with_the_interpreter` (cheapest, 0.30 s) |
| `rv159_probes` | 21 | `rv159_constant_subscript_read_before_a_default_writes_it` (cheapest, 0.11 s) |
| `rv160_probes` | 0 | `rv160_spawn_points_in_a_scene_banked_past_bank_1_agree` (cheapest, 0.25 s) |
| `rv163_fixes` | 5 | `a_say_beside_the_camera_streamer_agrees_with_the_interpreter` (cheapest, 0.20 s) |
| `rv163_probes` | 3 | `rv163_two_fades_at_once_shade_as_the_interpreter` (cheapest, 0.18 s) |
| `rv164_probes` | 6 | `rv164_match_on_table_rows` (cheapest, 0.11 s) |
| `rv165_probes` | 6 | `rv165_if_let_binder_of_a_local_var_overwritten_in_the_body` (cheapest, 0.11 s) |
| `rv166_probes` | 9 | `rv166_a_blocked_goto_in_a_race_branch_ends_the_race` (cheapest, 0.12 s) |
| `rv167_probes` | 12 | `rv167_arrays_of_records_in_a_scene_and_a_single_kind` (cheapest, 0.12 s) |
| `rv168_probes` | 4 | `rv168_phase_5_finally_order_across_groups_agrees` (cheapest, 0.12 s) |
| `rv170_probes` | 5 | `rv170_sav_bytes_of_dir_vel2_and_tile_agree` (cheapest, 0.11 s) |
| `rv172_probes` | 1 | `rv172_a_banked_parts_stream_draws_alike` (cheapest, 0.68 s) |
| `rv173_probes` | 3 | `rv173_a_ring_in_a_procs_local_record_agrees` (cheapest, 0.11 s) |
| `rv174_pool_names` | 0 | `rv174_unspawned_pool_before_a_used_one` (cheapest, 0.11 s) |
| `rv174_probes` | 23 | `rv174_double_kill_runs_finally_once` (cheapest, 0.11 s) |
| `rv175_probes` | 15 | `rv175_a_binder_read_after_a_nested_emit_agrees` (cheapest, 0.11 s) |
| `rv178_probes` | 5 | `rv178_a_literal_tail_is_drawn_whole` (cheapest, 0.22 s) |
| `rv180_probes` | 10 | `rv180_a_blit_at_a_var_in_a_walk_agrees` (cheapest, 0.11 s) |
| `rv183_probes` | 10 | `rv183_f1_root_the_same_cut_on_a_text_statement` (cheapest, 0.23 s) |
| `rv184_probes` | 10 | `rv184_f1_default_that_kills_a_sibling_runs_its_later_defaults` (cheapest, 0.11 s) |
| `rv185_probes` | 14 | `rv185_nine_nested_texts_stop_the_interpreter` (cheapest, 0.06 s) |
| `rv186_probes` | 10 | `rv186_control_idle` (cheapest, 0.11 s) |
| `rv187_probes` | 11 | `prcutb_a_full_drain_beside_bands_from_line_0_agrees` (cheapest, 0.21 s) |
| `rv188_probes` | 12 | `rv188_saved_var_without_any_save_builtin_builds` (cheapest, 0.10 s) |
| `rv189_probes` | 1 | `rv189_eight_nested_texts_shown_by_name_agree` (cheapest, 0.23 s) |
| `rv191_probes` | 9 | `rv191_poke_at_a_union_payload_field_two_variants_name` (cheapest, 0.11 s) |
| `rv192_probes` | 11 | `rv192_emit_handler_writes_the_walked_array` (cheapest, 0.11 s) |
| `rv193_probes` | 5 | `a_proc_value_alone_is_hoisted_first` (cheapest, 0.11 s) |
| `rv194_probes` | 10 | `a_128_glyph_text_holds_every_digit_of_its_wide_holes` (cheapest, 0.11 s) |
| `rv195_probes` | 16 | `rv195_poke_into_an_actors_twin_nested_union_agrees` (cheapest, 0.11 s) |
| `rv196_probes` | 7 | `rv196_a_drain_past_the_budget_beside_bands_a_hud_and_a_fade_agrees` (cheapest, 0.29 s) |
| `rv197_probes` | 1 | `rv197_a_cut_landing_before_the_ticks_write_keeps_its_sound_in_its_own_record` (cheapest, 0.55 s), `rv197_a_tick_ending_at_the_vblank_keeps_its_sound_in_its_own_record` (finding, 1.56 s) |
| `rv198_probes` | 6 | `rv198_the_held_probe_sees_stat_dispatches` (cheapest, 0.32 s) |
| `rv204_probes` | 13 | `rv204_b_element_and_copy_blocks_are_gated` (cheapest, 0.16 s) |
| `rv219_probes` | 4 | `every_kernels_words_are_sound_wherever_the_state_ends` (cheapest, 1.05 s) |
| `rv220_probes` | 2 | `a_write_inside_a_cut_body_agrees` (cheapest, 0.12 s) |
| `rv221_probes` | 3 | `a_cut_in_a_task_an_every_frame_handler_awaits_agrees` (cheapest, 0.12 s) |
| `rv222_probes` | 7 | `a_compound_assign_of_an_awaited_task_agrees` (cheapest, 0.11 s) |
| `rv226_probes` | 7 | `a_saved_nul_glyph_saves_as_the_blank` (cheapest, 0.11 s) |
| `rv228_probes` | 3 | `rv228_a_par_with_no_wait_in_a_cut_body_diverges_behind_a_forced_verdict` (cheapest, 0.11 s) |
| `rv230_probes` | 1 | `a_saved_text_that_never_saves_runs_on_both` (cheapest, 0.11 s) |
| `rv233_fixes` | 5 | `rv233_a_defaulted_union_variant_guard_agrees` (cheapest, 0.10 s) |
| `rv234_probes` | 0 | `a_scene_field_defaults_glyph_is_the_hosts_or_it_restores_blank` (cheapest, 0.02 s) |
| `rv238_probes` | 3 | `dead_code_after_a_for_that_always_leaves_never_runs_on_the_rom` (cheapest, 0.11 s) |
| `rv239_probes` | 4 | `a_guard_that_holds_runs_its_continuation_on_the_rom` (cheapest, 0.11 s) |
| `rv241_probes` | 2 | `the_routine_fill_only_grows_with_rom0s_room` (cheapest, 0.15 s) |
| `rv243_probes` | 1 | `a_zero_picture_handle_blits_alike` (cheapest, 0.11 s) |
| `rv244_probes` | 3 | `rv244_rand_with_signed_and_reversed_constant_bounds_agrees` (cheapest, 0.15 s) |
| `rv245_probes` | 1 | `rv245_a_zero_sfx_array_element_plays_alike` (cheapest, 0.15 s) |
| `rv247_probes` | 8 | `rv247_an_answer_read_by_its_own_predicate_agrees` (cheapest, 0.13 s) |
| `rv248_probes` | 4 | `rv248_an_aborted_say_then_a_menu_on_its_state` (cheapest, 0.21 s) |
| `rv249_probes` | 1 | `rv249_a_diamond_of_routines_forwarding_a_text` (cheapest, 0.62 s) |
| `rv250_probes` | 2 | `rv250_a_restored_text_in_a_dialog_agrees` (cheapest, 0.58 s) |
| `rv251_probes` | 5 | `rv251_a_narrow_tall_map_jumped_in_its_first_tick_agrees` (cheapest, 0.36 s) |
| `rv255_probes` | 13 | `rv255_a_site_after_a_goto_agrees` (cheapest, 0.12 s) |
| `rv256_probes` | 3 | `rv256_a_first_tick_move_then_cut_agrees_at_every_tick` (cheapest, 0.51 s) |
| `rv264_probes` | 3 | `rv264_a_wide_line_and_extent_in_the_first_tick` (cheapest, 0.11 s) |
| `rv265_probes` | 6 | `rv265_reseed_across_a_goto` (cheapest, 0.11 s) |
| `rv266_probes` | 7 | `a_restarted_scene_resets_its_canvas_cursor` (cheapest, 0.13 s) |
| `rv267_probes` | 12 | `rv267_cell16_edits_without_settile_assembles` (cheapest, 0.22 s) |
| `rv83a_probes` | 8 | `rv83a_a_live_entry_that_is_not_an_actor_is_refused` (cheapest, 0.00 s) |
| `rv84b_probes` | 0 | `rv84b_every_fixture_input_drives_the_rom_as_the_interpreter` (cheapest, 0.01 s) |
| `rv94_probes` | 3 | `rv94_an_empty_field_agrees_on_any_two_nonzero_counts` (cheapest, 0.00 s) |
| `save_slots_rom` | 2 | `both_executors_place_slot_k_at_k_strides` (cheapest, 0.11 s) |
| `saved_says` | 1 | `a_say_of_a_saved_text_set_to_a_literal_agrees` (cheapest, 0.33 s) |
| `saves` | 3 | `a_sav_the_interpreter_wrote_restores_on_the_rom` (cheapest, 0.12 s), `a_save_from_another_build_restores_the_name_with_a_missing_glyph_blank` (finding, 0.19 s) |
| `say_wrap66` | 9 | `two_says_at_once_keep_their_own_pages` (cheapest, 0.17 s) |
| `scroller_rom` | 0 | `scroller_x1_agrees_with_the_built_rom` (cheapest, 0.55 s) |
| `seamless` | 8 | `the_first_goto_of_a_tick_wins` (cheapest, 0.11 s) |
| `self_values` | 5 | `self_in_a_handler_agrees` (cheapest, 0.11 s) |
| `serve_ephemeral` | 2 | `serve_asks_for_sessions_kept_in_memory` (cheapest, 0.05 s) |
| `sfx_handles` | 0 | `sounds_played_through_handles_agree` (cheapest, 0.18 s) |
| `shadows_timer` | 4 | `a_program_with_sound_paces_its_sound_by_the_timer_while_the_lcd_is_off` (cheapest, 0.10 s) |
| `shared_waits` | 2 | `shared_and_concurrent_text_waits_agree` (cheapest, 0.31 s) |
| `sin_pair_pools` | 5 | `sin_in_start_values_and_constant_arrays_agrees` (cheapest, 0.11 s) |
| `sin_rules` | 0 | `array_rules_over_sin_and_cos_fold_and_agree` (cheapest, 0.14 s) |
| `slot_tables` | 0 | `slot_tables_of_two_big_pools_build_and_agree` (cheapest, 0.14 s) |
| `sok_maps` | 0 | `a_scene_map_chosen_by_a_var_agrees_with_the_interpreter` (cheapest, 0.16 s) |
| `sok_refs` | 0 | `references_walks_and_the_rest_agree_with_the_interpreter` (cheapest, 0.19 s) |
| `sok_rings` | 0 | `a_ring_scene_field_agrees_with_the_interpreter` (cheapest, 0.14 s) |
| `sok_tasks` | 0 | `tasks_awaited_by_handlers_agree_with_the_interpreter` (cheapest, 0.13 s) |
| `sound_plan` | 3 | `a_layout_with_sound_asks_for_the_audio_log_and_compares_sound` (cheapest, 0.00 s) |
| `spawn_arg_order` | 1 | `rv178_an_argument_is_evaluated_after_the_defaults` (cheapest, 0.10 s) |
| `spawns` | 0 | `spawn_points_scrolled_right_and_left_agree` (cheapest, 0.57 s) |
| `sprite_cycle_rom` | 0 | `a_cycled_scene_over_the_table_agrees_with_the_interpreter_entry_by_entry` (cheapest, 0.70 s) |
| `sprite_parts_rom` | 0 | `a_parted_sprites_power_on_look_agrees_with_the_interpreter` (cheapest, 0.13 s) |
| `sprite_parts_stream` | 1 | `a_parted_sprite_wearing_and_changing_parts_agrees_tick_for_tick` (cheapest, 0.42 s) |
| `std_shmup` | 2 | `tasks_and_angles_agree` (cheapest, 0.22 s) |
| `steps_pokes` | 4 | `a_changed_placed_field_is_poked` (cheapest, 0.00 s) |
| `stored_text` | 2 | `a_stored_template_copied_from_locals_shows_later` (cheapest, 0.24 s) |
| `stored_values` | 2 | `a_row_var_and_an_index_var_agree` (cheapest, 0.11 s) |
| `streamer` | 7 | `a_goto_into_a_wide_map_agrees_at_the_new_scenes_first_tick` (cheapest, 0.30 s) |
| `streamer_cell16` | 5 | `a_scene_that_places_the_camera_in_the_far_corner_in_its_first_tick_agrees` (cheapest, 0.48 s) |
| `streamer_ram` | 5 | `a_handle_writes_a_streamed_ram_map_as_the_interpreter` (cheapest, 1.17 s) |
| `task_races` | 3 | `a_goto_and_a_scene_change_run_a_tasks_finally` (cheapest, 0.12 s) |
| `task_shares` | 6 | `a_shared_task_awaited_across_ticks_returns_to_each_site` (cheapest, 0.11 s) |
| `task_values` | 2 | `a_task_returning_a_choice_agrees_with_the_interpreter` (cheapest, 0.14 s) |
| `text66_fixed` | 2 | `fixed_point_holes_at_their_edges_agree` (cheapest, 0.23 s) |
| `text66_long` | 0 | `a_stored_text_of_128_glyphs_draws_whole_on_the_rom` (cheapest, 0.22 s) |
| `text66_run` | 8 | `a_background_text_in_a_scene_with_a_fixed_layer_agrees` (cheapest, 0.11 s) |
| `text66_tables` | 2 | `table_cells_read_on_the_rom_agree` (cheapest, 0.13 s) |
| `text71_bigtables` | 0 | `a_table_past_256_rows_reads_at_a_computed_row` (cheapest, 0.14 s) |
| `text71_copies` | 1 | `two_text_copies_in_one_template_agree` (cheapest, 0.34 s) |
| `text71_elems` | 3 | `a_banked_game_keeps_an_element_holes_table_in_rom0` (cheapest, 0.18 s) |
| `text71_picks` | 0 | `a_dialog_and_a_menu_picked_by_the_language_agree` (cheapest, 0.44 s) |
| `text_cells` | 0 | `the_roms_map_cells_hold_the_glyphs_the_interpreter_shows` (cheapest, 0.11 s) |
| `text_drain` | 1 | `the_drain_agrees_with_the_interpreter_on_the_built_rom` (cheapest, 0.13 s) |
| `text_ints` | 8 | `a_text_of_nothing_but_an_integer_hole_agrees` (cheapest, 0.22 s) |
| `text_stages` | 6 | `a_routine_and_the_routine_it_calls_stage_above_their_text_parameters` (cheapest, 0.41 s) |
| `text_waits` | 8 | `an_await_fade_steps_with_its_trail_as_the_interpreters_does` (cheapest, 0.14 s) |
| `tile_art` | 5 | `a_cell_16_maps_tiles_show_as_the_interpreters` (cheapest, 0.13 s) |
| `union_pages` | 0 | `a_page_aligned_scene_union_agrees_with_the_interpreter` (cheapest, 0.13 s) |
| `voices` | 2 | `the_scene_start_stops_sound_with_no_call_of_the_programs_own` (cheapest, 0.16 s) |
| `wait_walks` | 5 | `a_recycled_member_starts_its_every_phase_afresh` (cheapest, 0.13 s) |
| `walk_banks` | 6 | `a_family_of_scenes_holds_every_members_walk` (cheapest, 0.01 s) |
| `wide_compares` | 2 | `i16_compares_agree_at_their_boundaries` (cheapest, 0.12 s) |
| `wide_row_texts` | 2 | `texts_stored_as_values_into_a_wide_record_save_alike` (cheapest, 0.35 s) |
| `window_screens` | 7 | `a_box_above_the_last_row_shows_as_the_interpreters` (cheapest, 0.12 s) |
| `zero_handles` | 2 | `a_zero_sfx_equals_no_sound_on_both` (cheapest, 0.15 s) |

## Moved to the pre-release suite

Generated from `git diff -U0 -- crates/ldh-oracle/tests/it` (the `prerelease_` names
added); the name below omits the prefix.

- `allow_tear_rom` (10): `a_write_inside_the_block_tears_as_the_interpreters_does`, `a_wait_inside_the_block_keeps_its_later_ticks_opted_in`, `a_proc_called_inside_the_block_is_opted_in`, `an_inlined_proc_called_inside_and_outside_the_block_agrees`, `a_routine_called_only_inside_the_block_is_opted_in`, `a_routine_called_inside_and_outside_the_block_is_refused`, `a_race_branch_inside_the_block_is_opted_in`, `a_finally_inside_the_block_run_by_a_break_is_opted_in`, `a_write_after_the_block_is_not_opted_in`, `an_emit_inside_the_block_agrees_or_is_refused`
- `angles` (1): `angle_builtins_agree_over_every_quadrant`
- `any_arrays` (2): `any_and_all_over_record_and_scalar_arrays_agree`, `any_over_nested_records_and_inside_a_pool_walk_agrees`
- `array_rule_values` (16): `assigned_fill_reading_its_own_array`, `power_on_fill_reads_an_earlier_var`, `rules_of_256_and_300_elements`, `nested_and_signed_rules`, `nested_rules_over_a_fn`, `local_fill_of_records_is_distinct`, `field_default_fill_and_fill_argument_on_the_late_path`, `late_spawn_keeps_a_held_reference_and_a_loop_member`, `late_spawn_as_a_value_with_a_record_argument`, `late_spawn_by_the_member_it_replaces`, `a_long_local_fill`, `a_scene_field_fill`, `a_var_start_reads_a_later_let_rule`, `a_late_spawn_stored_through_a_held_reference`, `a_late_spawn_stored_in_the_spawners_field`, `assigned_fills_of_256_and_of_wide_elements`
- `arrays` (1): `a_signed_saturating_sum_has_no_row`
- `bands` (2): `flatten_names_each_band_line_by_target_and_line`, `bands_the_other_side_lacks_are_not_compared_and_are_listed`
- `banked_symbols` (2): `a_banked_address_is_named_in_the_bank_given`, `the_boundary_reads_the_mapped_bank_and_names_trails_in_it`
- `banks_plan` (14): `a_maps_rom_sections_sizes_are_read_by_name`, `a_scripts_scenes_are_its_owners`, `the_measuring_assembly_floats_each_unit_alone`, `small_units_keep_each_scenes_working_set_together`, `a_shared_script_past_rom0_joins_its_scenes_in_one_bank`, `rom0_past_its_bank_is_an_overflow_of_bank_0`, `a_scenes_scripts_past_a_bank_are_an_overflow`, `tables_first_fit_and_open_banks_as_needed`, `banked_assembly_pins_no_section_to_bank_1`, `a_routine_smaller_than_a_trampoline_fits_rom0_with_no_room_for_one`, `a_routine_may_use_its_own_trampolines_reserve_in_rom0`, `a_hot_routine_keeps_rom0_over_a_colder_one_that_is_larger`, `a_byte_of_rom0_never_banks_a_routine_it_kept`, `routines_before_the_shared_scripts_can_refuse_a_program_that_fits`
- `banks_rom` (1): `a_game_past_64_kb_builds_banked_and_agrees_with_the_interpreter`
- `bg_pal_rom` (5): `the_flash_recipe_agrees_on_both_executors`, `a_goto_mid_flash_resets_the_palette_on_both_executors`, `a_fade_over_a_set_palette_agrees_on_both_executors`, `a_palette_with_no_byte_from_the_host_is_refused_by_name`, `a_program_that_never_sets_it_emits_none_of_it`
- `blit_rom` (7): `a_blit_in_a_later_tick_agrees`, `a_blit_at_a_computed_cell_in_a_routine_agrees`, `blits_past_a_drain_tear_as_the_interpreters_do`, `a_blit_of_a_picture_held_in_a_table_cell_agrees`, `the_art_of_a_picture_held_in_a_table_cell_shows_as_the_interpreters`, `a_blitted_picture_shows_as_the_interpreters`, `a_picture_beside_text_shows_as_the_interpreters`
- `build_deadline` (4): `the_deadline_is_121_s_a_tool_run_for_each_source_and_four_link_runs_plus_the_margin`, `the_deadline_grows_by_one_tool_run_with_each_source`, `the_sources_are_every_asm_under_each_src_dir_each_song_and_the_images_source`, `an_absolute_src_and_a_missing_one_are_counted_as_gbcli_reads_them`
- `built_roms` (4): `every_order_case_is_in_a_part`, `order_cases_a_agree_with_their_built_roms`, `order_cases_b_agree_with_their_built_roms`, `order_cases_c_agree_with_their_built_roms`
- `builtin_font` (3): `text_and_center_in_the_built_in_font_agree`, `a_u8_hole_in_the_built_in_font_agrees`, `a_say_and_its_more_mark_in_the_built_in_font_agree`
- `calls` (5): `calls_through_frames_agree_with_the_interpreter`, `box_arithmetic_in_routines_agrees_with_the_interpreter`, `a_sum_whose_right_side_is_deeper_agrees_with_the_interpreter`, `top_level_lets_of_numbers_agree_with_the_interpreter`, `kinds_spawned_through_calls_agree_with_the_interpreter`
- `camera` (10): `a_camera_over_a_wider_map_and_a_bare_scene_agrees_with_the_interpreter`, `a_camera_moved_in_a_proc_agrees_with_the_interpreter`, `an_inout_camera_agrees_or_is_refused`, `a_program_naming_camera_keeps_it_and_traces_it`, `a_program_not_naming_camera_emits_none_of_it`, `a_camera_over_a_cell_16_map_past_the_hardware_map_lowers_the_streamer`, `a_cell_8_map_keeps_its_streamer_figures_but_for_two_state_bytes`, `scroll_registers_and_objects_follow_the_camera`, `a_camera_over_a_chosen_map_agrees_with_the_interpreter`, `a_camera_named_in_a_race_a_handler_and_a_wait_agrees_with_the_interpreter`
- `canvas_compare` (2): `each_canvas_flattens_to_its_sum_and_dirty_count`, `a_records_canvases_round_trip_through_json`
- `canvas_edges` (9): `hline_runs_agree_at_every_edge`, `hline_runs_agree_on_the_widest_and_narrowest_canvases`, `vline_runs_agree_across_tile_rows_and_edges`, `fill_and_plot_mark_only_the_tiles_they_change`, `extent_agrees_both_ways_at_both_edges`, `a_scenes_own_canvas_is_cleared_in_every_byte`, `the_landed_tiles_are_the_buffer`, `rows_past_127_agree`, `the_trickle_agrees_beside_other_queue_traffic`
- `canvas_rom` (6): `plot_and_ink_at_agree`, `hline_vline_fill_and_clipping_agree`, `the_trickle_agrees_tick_by_tick`, `drawing_through_a_handle_agrees`, `a_scenes_own_canvas_is_ink_0_again_at_each_start`, `a_cut_lands_every_dirty_tile_when_its_body_ends`
- `canvas_saves` (3): `a_restore_brings_a_saved_canvas_back_and_trickles_it_whole`, `a_saved_canvas_survives_a_power_cycle_and_its_sav_is_the_interpreters`, `a_save_without_the_canvas_record_marks_nothing`
- `cartridge` (1): `an_order_program_with_no_rom_setting_is_mbc5_with_no_ram`
- `cell16_settile` (2): `settiles_at_the_hardware_maps_edges_agree`, `a_settile_one_cell_past_the_hardware_map_agrees`
- `clear_rom` (5): `clear_bg_in_an_allow_tear_tick_agrees`, `clear_bg_inside_an_allow_tear_block_agrees`, `clear_fixed_under_a_top_hud_and_its_overlay_agrees`, `clear_fixed_with_a_bottom_hud_and_a_box_agrees`, `clear_fixed_in_code_of_scenes_whose_windows_differ_agrees_or_is_refused`
- `compare` (11): `flatten_names_every_compared_path`, `owner_of_names_the_actor_of_an_actor_path`, `identical_runs_agree`, `the_first_divergence_names_its_tick_field_values_and_both_ats`, `paths_are_listed_by_their_first_divergence`, `a_path_out_of_scope_is_not_compared_and_is_listed`, `an_actor_with_no_liveness_is_compared_whenever_the_scope_names_it`, `runs_of_different_lengths_compare_their_common_records_and_do_not_agree`, `the_report_names_the_first_tick_field_both_values_and_both_ats`, `an_absent_value_is_named_absent_in_the_report`, `a_scoped_actors_liveness_is_compared_only_in_its_scene`
- `compare_display` (4): `flatten_names_the_display_fields`, `an_empty_field_is_compared_by_emptiness_alone`, `a_scoped_path_is_compared_only_while_both_sides_are_in_its_scene`, `an_unallowed_tear_on_the_other_side_fails_the_run_by_its_first_tick`
- `construction_order` (10): `a_record_default_after_a_written_field_runs_after_its_read`, `a_record_default_before_a_written_field_runs_before_its_read`, `a_nested_constructions_default_runs_after_the_earlier_field`, `a_sums_right_side_default_runs_after_its_left_is_read`, `a_spawns_effectful_arguments_into_a_pool_that_fills_are_refused`, `a_recycling_spawns_later_arguments_default_runs_after_the_earlier_argument`, `a_compound_assignments_right_side_default_and_its_place`, `a_conditions_later_default_runs_after_the_earlier_read`, `a_for_ranges_end_default_runs_after_its_start_is_read`, `a_tasks_later_arguments_default_runs_after_the_earlier_argument`
- `copy_loops` (5): `a_copy_of_16_bytes_or_more_is_a_loop_and_a_shorter_one_stays_inline`, `a_record_read_through_a_pointer_loops_from_three_bytes`, `records_copied_through_a_pointer_agree`, `a_run_stops_at_a_store_to_its_own_pointer_and_at_high_ram`, `a_copy_across_fractions_never_joins_a_run`
- `cut_fixes` (3): `every_timers_through_a_first_tick_cut_and_a_cut_under_suspend_agree`, `a_first_tick_cuts_fade_out_waits_for_the_fade_in`, `a_return_in_a_cut_body_leaves_only_the_body_or_is_refused`
- `cut_tasks` (5): `a_cut_in_a_task_agrees_with_the_interpreter`, `a_cut_in_a_nested_task_agrees_with_the_interpreter`, `a_cut_in_an_actors_task_agrees_with_the_interpreter`, `a_cut_in_a_program_that_draws_nothing_agrees_with_the_interpreter`, `a_cut_in_a_race_branch_in_or_around_a_task_is_still_refused`
- `cuts` (8): `the_fade_step_shifts_the_background_palette_by_the_seamless_levels`, `a_program_with_no_fade_emits_no_fade_step`, `a_standalone_fade_of_a_computed_count_is_refused_by_name`, `cut_fade_in_a_pooled_actor_lifts_at_the_start_of_phase_3`, `cut_fade_with_a_goto_hands_the_fade_in_to_the_new_scene`, `cut_respawn_moves_the_camera_over_a_streamed_map`, `cut_in_a_program_with_sound_agrees`, `a_cut_in_a_scenes_first_tick_streams_as_the_interpreter`
- `cycle_blit_window_agree` (11): `churn_spawn_kill_and_blink_mid_cycle_agrees`, `a_goto_between_scenes_holding_different_groups_agrees`, `a_cycle_with_no_ordinal_agrees`, `a_cycle_of_one_ordinal_agrees`, `a_cycled_and_an_uncycled_scene_agree`, `a_goto_in_a_cut_body_blanks_the_new_window_rows`, `a_cut_without_a_goto_blanks_nothing`, `a_restart_blanks_its_own_window_rows`, `a_goto_to_a_hud_and_messages_scene_blanks_both`, `a_procs_race_inside_a_waiting_race_branch_agrees`, `a_return_out_of_a_procs_race_inside_a_script_race_agrees`
- `default_spawns` (4): `a_legend_spawn_runs_defaults_that_kill_and_spawn`, `a_default_whose_emit_kills_its_own_actor_ends_the_defaults`, `a_streamed_points_defaults_kill_and_spawn`, `a_scene_default_that_emits_and_spawns_runs_its_handlers_at_the_start`
- `default_stops` (13): `a_default_that_kills_the_spawner_stops_it_with_its_finally`, `a_default_that_kills_the_spawner_stops_a_plain_trail`, `a_default_that_spawns_a_killer_stops_the_spawner`, `a_proc_whose_spawn_kills_its_caller_stops_both`, `a_proc_on_a_right_hand_side_whose_spawn_kills_its_caller_is_not_assigned`, `a_spawn_whose_default_kills_the_spawner_finishes_its_statement`, `a_race_branch_whose_default_kills_its_slot_stops_the_race`, `a_default_that_kills_its_own_actor_ends_the_defaults_and_the_spawner_goes_on`, `a_default_that_spawns_into_a_pool_and_alone_agrees`, `a_scene_default_that_spawns_fills_the_pool_the_next_spawn_finds`, `a_default_that_emits_runs_the_handlers_before_the_later_defaults`, `a_default_that_goes_to_a_scene_is_refused_by_the_checker_and_by_name`, `a_default_that_suspends_is_refused_by_the_checker_and_by_name`
- `dir_temps` (1): `dirs_held_in_temporaries_agree`
- `driver_banks` (2): `the_driver_and_every_song_share_a_bank_where_they_fit`, `the_placed_sources_pin_the_driver_and_the_songs_to_their_bank`
- `edits_maps` (10): `an_edits_log_agrees_across_scenes_and_its_clear`, `edits_maps_chosen_from_an_array_agree`, `the_hardware_map_shows_the_log`, `the_interpreter_stops_an_overflowing_log`, `the_rom_drops_a_settile_past_the_log`, `a_cell_16_edits_map_past_the_hardware_map_is_refused_by_both`, `a_cell_16_edits_log_agrees_across_scenes_and_its_clear`, `the_hardware_map_shows_a_cell_16_log_as_four_tiles`, `an_edits_map_past_the_hardware_map_is_streamed`, `a_settile_of_a_map_another_scene_shows_queues_nothing`
- `emit_tear_rom` (4): `a_scene_handler_entered_inside_the_block_tears_as_the_interpreters`, `an_actors_emit_inside_the_block_agrees`, `a_nested_emits_handlers_are_opted_in`, `a_handlers_writes_after_its_wait_are_not_opted_in`
- `every_waits` (2): `every_body_waits_in_pooled_members_respawned`, `every_wide_twice`
- `for_snapshots` (16): `an_emit_whose_handler_writes_the_array_walks_the_copy`, `a_restore_in_a_condition_walks_the_copy`, `a_spawn_whose_default_writes_the_array_walks_the_copy`, `nested_walks_over_one_written_array_agree`, `a_walk_in_a_proc_the_body_calls_agrees`, `a_script_walk_over_an_array_wider_than_a_page_agrees`, `a_proc_copy_wider_than_a_page_agrees`, `a_waiting_walk_over_a_written_var_array_agrees`, `a_waiting_walk_in_a_task_agrees`, `a_waiting_walk_in_a_pooled_kind_is_refused_by_name`, `a_walk_over_a_script_local_array_agrees`, `a_walk_over_an_indexed_or_computed_array_agrees`, `a_walk_over_a_by_value_parameter_a_handler_writes_agrees`, `a_walk_over_written_records_agrees`, `only_a_walk_that_may_write_its_array_gets_a_buffer`, `a_waiting_walk_in_an_unpooled_kind_agrees`
- `for_tables` (14): `a_for_over_a_table_agrees_with_the_interpreter`, `a_for_over_a_let_array_agrees_with_the_interpreter`, `a_for_over_a_var_array_agrees_with_the_interpreter`, `a_for_over_a_parameter_array_and_a_local_array_agrees`, `a_for_over_a_script_local_array_agrees`, `a_for_whose_body_waits_agrees_with_the_interpreter`, `a_body_that_writes_the_array_through_a_proc_agrees`, `a_waiting_body_over_a_var_array_agrees`, `a_for_over_a_ring_is_refused_by_name`, `a_for_over_an_owners_array_field_is_refused_at_its_index`, `a_for_over_a_table_across_a_page_agrees`, `a_for_over_nested_arrays_in_a_fn_agrees`, `a_for_over_more_than_256_elements_is_refused_by_name`, `a_refused_walk_in_code_nothing_reaches_does_not_refuse_the_program`
- `frame_pages` (1): `a_frame_past_a_page_agrees_with_the_interpreter`
- `full_drain` (4): `the_probes_queue_the_whole_budget_each_tick`, `a_drain_of_the_whole_budget_beside_bands_a_hud_and_a_fade_agrees`, `a_lag_frame_beside_bands_from_line_0_agrees`, `a_blocked_drain_beside_bands_from_line_0_agrees`
- `gb_rows` (4): `flat_rows_go_through_no_scratch`, `flat_carry_chains_agree_across_their_carries`, `shifts_agree_at_every_count`, `pooled_fields_agree_across_their_carries`
- `gb_track` (1): `consecutive_fields_share_one_prologue`
- `gb_track_rules` (9): `the_next_field_is_one_inc_l_away`, `a_prologue_whose_carry_is_read_stays`, `a_prologue_whose_a_is_read_sets_a`, `flags_and_a_are_dead_where_a_block_begins_and_live_at_other_labels`, `a_label_and_a_call_forget_the_registers`, `a_record_store_forgets_absolute_bytes_and_back`, `a_store_through_an_unknown_pointer_forgets_everything`, `a_record_store_at_an_unrelated_low_byte_forgets_the_record`, `sections_outside_the_scripts_bank_are_left_alone`
- `halt_windows` (2): `a_tick_that_ends_just_before_vblank_does_not_halt_past_it`, `main_codes_interrupts_off_windows_fit_the_shortest_band_hblank`
- `handle_maps` (2): `a_cell_8_handle_writes_the_ram_and_the_edits_map_it_names`, `a_handle_that_can_name_a_ram_map_no_scene_shows_is_refused`
- `hud` (1): `a_hud_and_its_fixed_text_agree_with_the_interpreter`
- `hud_lag` (4): `a_lagging_scene_that_may_not_tear_agrees`, `a_lagging_scene_that_may_not_tear_draws_what_the_interpreter_draws`, `a_scene_change_out_of_a_lagging_tick_agrees`, `a_lag_on_the_first_tick_agrees`
- `inout_cursors` (1): `inout_arguments_through_the_cursor_keep_their_elements`
- `kernel_words_emit` (1): `every_kernels_words_are_wram_labels_and_no_hram_section_holds_them`
- `lang_actor_forms` (2): `named_rand_streams_agree`, `a_pools_count_and_first_agree`
- `lang_actors` (8): `a_kill_from_scene_code_stops_the_killed_emitter`, `kills_of_other_kinds_agree_with_the_interpreter`, `a_kill_of_its_own_slot_through_a_for_item_stops_the_trail`, `a_kill_in_a_proc_of_another_kinds_actor_agrees_with_the_interpreter`, `a_vars_reference_reads_none_after_a_scene_change`, `a_vars_checked_reference_reads_none_after_a_scene_change`, `a_kill_through_a_stored_reference_agrees_with_the_interpreter`, `a_kill_through_a_stale_reference_stops_the_interpreter_where_the_rom_agrees`
- `lang_arith` (4): `fx_products_and_quotients_agree_with_the_interpreter`, `px_products_and_quotients_agree_with_the_interpreter`, `wide_integer_arithmetic_agrees_with_the_interpreter`, `computed_waits_agree_with_the_interpreter_tick_for_tick`
- `lang_array_args` (1): `whole_array_arguments_agree_with_the_interpreter`
- `lang_array_rules` (2): `rules_that_do_not_fold_are_computed`, `a_large_fill_starts_every_element`
- `lang_field_defaults` (5): `a_pooled_kinds_and_a_scenes_defaults_call_procs_and_fns`, `a_single_kinds_defaults_read_root_fields_and_build_records`, `a_scene_restarted_by_goto_computes_its_defaults_again`, `temporaries_and_a_for_items_base_survive_a_spawn_that_computes_defaults`, `a_kind_spawned_only_by_a_default_has_its_slots_and_trail`
- `lang_for_break` (1): `break_and_continue_in_a_protocol_walk_agree_with_the_interpreter`
- `lang_match` (4): `every_scalar_pattern_agrees_with_the_interpreter`, `arms_that_wait_agree_with_the_interpreter`, `match_in_procs_fns_and_tasks_agrees_with_the_interpreter`, `the_music_apps_match_forms_agree_with_the_interpreter`
- `lang_pool_chains` (5): `chains_and_coalesce_read_present_links_and_defaults`, `a_pool_parameters_subscript_count_first_any_and_all`, `any_and_all_into_the_owners_own_field`, `alive_of_a_reference`, `a_chain_through_a_stored_reference`
- `lang_ranges` (2): `ranges_in_routines_agree_with_the_interpreter`, `a_range_that_waits_in_a_task_agrees_with_the_interpreter`
- `lang_record_arrays` (1): `a_nested_array_of_records_agrees_with_the_interpreter_across_a_page`
- `lang_repeat` (4): `a_repeat_that_never_waits_agrees_with_the_interpreter`, `a_repeat_that_waits_agrees_with_the_interpreter`, `a_repeat_that_waits_in_a_task_agrees_with_the_interpreter`, `loops_around_calls_never_wait`
- `lang_shifts` (1): `computed_shift_counts_agree_with_the_interpreter`
- `lang_spawn_values` (5): `a_spawns_reference_is_kept_and_unwrapped`, `a_spawns_reference_reads_none_after_its_slot_is_reused`, `a_spawns_reference_is_passed_on_and_killed_through`, `a_spawns_reference_kept_across_a_wait_agrees`, `an_if_let_of_a_spawn_killed_through_agrees`
- `lang_spills` (1): `ldh_gb_refuses_a_temporary_past_the_eight_bytes`
- `lang_trail_frames` (4): `locals_live_across_waits_agree_with_the_interpreter`, `if_let_in_scripts_agrees_with_the_interpreter`, `a_wait_inside_a_range_for_in_a_script_agrees_with_the_interpreter`, `a_wait_inside_a_range_for_to_a_computed_end_in_a_task_agrees`
- `lang_unions` (7): `union_values_agree_with_the_interpreter`, `unions_through_calls_and_actors_agree_with_the_interpreter`, `an_effectful_payload_default_agrees_with_the_interpreter`, `the_layout_names_each_payload_field_with_its_variant`, `guard_let_and_wide_payloads_agree_with_the_interpreter`, `a_kept_menu_choice_agrees_with_the_interpreter`, `a_ring_of_unions_agrees_with_the_interpreter`
- `lang_vector_ops` (2): `a_vector_compound_assignment_agrees_with_the_interpreter`, `a_ride_through_references_agrees_with_the_interpreter`
- `local_writes` (2): `a_record_local_written_in_a_nested_block`, `nested_matches_of_a_written_local_keep_their_binders`
- `map_banks` (7): `the_measuring_assembly_gives_each_maps_cells_a_section`, `maps_naming_one_bank_share_it`, `a_bank_names_maps_past_one_bank_is_an_overflow`, `an_unbanked_game_switches_no_bank_for_a_map`, `the_budget_counts_each_map_reads_switch`, `maps_in_their_own_bank_read_from_banked_code_agree`, `a_handle_settile_in_a_banked_game_agrees`
- `maps` (2): `a_scenes_map_and_legend_spawns_agree_with_the_interpreter`, `settile_agrees_with_the_interpreter`
- `menu_disabled` (2): `a_menu_with_a_computed_disabled_item_agrees`, `a_menu_with_two_computed_disabled_items_agrees`
- `menu_starts` (1): `a_menu_starting_at_a_run_time_value_agrees`
- `menu_targets` (5): `a_targets_menu_across_an_array_agrees`, `a_targets_menu_down_an_array_agrees`, `targets_menus_off_the_box_agree`, `a_targets_menu_over_a_saved_array_agrees`, `a_targets_menu_over_more_entries_than_box_rows_agrees`
- `min_max_ticks` (1): `n_ary_min_and_max_agree_with_the_interpreter`
- `more_blank` (2): `a_says_blank_agrees_with_the_interpreters`, `the_boxs_cells_agree_around_each_last_a`
- `music_rom` (1): `a_banked_game_reaching_the_music_apps_hram_words_links`
- `never_live_kills` (1): `a_kill_of_a_never_live_union_payload_agrees_to_the_stop`
- `opt_peep` (1): `a_position_stepped_by_its_velocity_adds_in_place_without_hwide`
- `place_order` (11): `a_nested_index_is_read_before_the_value`, `a_nested_compound_index_is_read_once_before_the_value`, `a_record_fields_array_index_is_read_before_the_value`, `an_index_below_an_element_is_read_before_the_value`, `a_whole_element_is_stored_where_its_index_read_first`, `an_effectful_index_runs_before_an_effectful_value`, `an_effectful_index_in_a_compound_nested_place_runs_first`, `a_value_reading_the_place_sees_the_same_index`, `an_actors_array_field_index_is_read_before_the_value`, `an_index_through_a_script_held_reference_is_read_before_the_value`, `a_record_default_beside_a_read_below_an_index_lowers`
- `placed_alias` (2): `inout_scalar_written_by_the_emits_handler`, `inout_vector_written_by_the_emits_handler`
- `placed_contexts` (7): `placed_proc_in_a_default_inside_a_routine`, `placed_proc_in_a_default_at_trail_level`, `placed_return_from_inner_walk_inside_outer_walk`, `placed_kill_and_spawn_in_walked_pool`, `placed_value_feeds_a_later_argument`, `placed_handler_calls_placed_proc`, `placed_doubling_chain_within_the_bound`
- `placed_mixed` (4): `emit_killing_the_walker_in_a_waiting_walk`, `placed_spawn_in_a_waiting_every`, `placed_suspend_and_kill_in_a_race`, `placed_waiting_suspend_lost_race`
- `placed_procs` (25): `placed_pool_param_two_kinds`, `placed_pool_param_for_walk`, `placed_pool_param_fills`, `placed_kind_pool_as_protocol`, `placed_pool_arg_by_if`, `placed_pool_param_named_as_pool`, `placed_protocol_spawn_fields`, `placed_pool_param_two_procs`, `placed_protocol_two_kinds_full`, `placed_spawn_actor_into_param`, `placed_a_compound_assignment_whose_proc_stops_is_not_made`, `placed_an_indexed_assignment_whose_proc_stops_is_not_made`, `placed_a_local_whose_initializer_stops_is_never_bound`, `placed_a_stop_two_expression_calls_deep_stops_the_trail`, `placed_control_a_trail_level_emit_whose_handler_kills_the_emitter`, `placed_the_stop_passes_through_an_enclosing_proc_body`, `placed_a_proc_that_kills_the_caller_runs_its_finally`, `placed_a_stop_in_an_entered_handler_does_not_stop_the_emitter`, `placed_a_kill_of_self_by_reference_stops_the_trail`, `placed_a_kill_of_another_actor_is_no_stop`, `placed_parameters_locals_and_a_value_through_the_frame`, `placed_a_proc_called_in_a_for_body_keeps_its_own_locals`, `placed_a_suspend_in_a_proc`, `placed_a_spawn_with_else_in_a_proc`, `placed_a_proc_spawning_and_returning_a_value`
- `plan` (17): `symbols_resolve_names_offsets_and_absolute_addresses`, `a_resume_point_is_named_by_the_nearest_code_label_at_or_below_it`, `the_ready_run_stops_at_the_layouts_ready_or_at_tick_zero`, `a_u32_tick_counter_is_tested_as_two_halves`, `a_u16_tick_counter_refuses_a_tick_it_cannot_count_to`, `pokes_are_written_little_endian_at_the_fields_width`, `a_boundarys_bytes_decode_into_the_roms_record`, `an_actor_is_live_while_its_kind_byte_is_nonzero_with_bit_7_clear`, `the_scene_trail_follows_the_scene_and_falls_back_to_star`, `the_scope_is_the_layouts_fields_its_pools_and_its_live_actors`, `a_layout_the_harness_cannot_read_is_refused_naming_what`, `key_events_are_each_ticks_changes_at_frame_zero`, `a_missing_gbcli_is_the_targets_harness_missing_exit_5`, `a_gbcli_of_another_protocol_is_refused_with_exit_5_naming_the_one_to_install`, `a_union_payload_field_is_read_only_while_its_tags_hold_its_variant`, `a_payload_field_whose_tag_no_field_before_it_names_is_refused`, `a_parts_byte_decodes_into_the_records_look_and_is_compared`
- `plan_display` (5): `display_and_measured_are_read_after_the_fields`, `display_is_decoded_by_its_how_and_measured_carries_the_counters`, `a_whole_pixel_camera_is_decoded_as_px_raw_and_poked_back_in_whole_pixels`, `the_scope_carries_the_display_paths_the_empty_tests_and_the_scoped_paths`, `a_named_trail_map_names_trails_except_under_the_owner_scene`
- `pong_sprites` (3): `pong_with_art_links_phase_6_and_the_dma`, `a_flipped_frame_mirrors_its_columns_and_x_flips`, `pong_without_art_emits_no_sprites`
- `pool_spawns` (1): `a_par_branch_that_awaits_is_refused_as_a_par`
- `power_on_starts` (4): `a_var_started_from_a_fn_call_agrees_from_tick_0`, `a_var_started_from_another_var_agrees_from_tick_0`, `a_record_var_started_by_code_agrees`, `a_program_var_started_from_a_std_var_agrees`
- `proc_races_rom` (6): `an_empty_race_with_a_finally_in_a_proc_called_inside_an_allow_tear_block_agrees`, `a_race_in_an_inlined_proc_runs_its_first_branch`, `a_par_with_a_finally_in_a_routine_runs_every_branch`, `a_return_out_of_a_race_with_a_finally_in_a_proc_agrees_or_is_refused`, `a_race_in_a_proc_called_from_a_handler_and_a_for_body_agrees`, `a_race_in_a_task_is_still_refused`
- `queue_blocked` (3): `the_blocked_count_agrees_on_both_executors`, `a_steady_backlog_past_the_lane_blocks_and_agrees`, `a_blocked_backlogs_cells_agree`
- `queue_charges` (1): `the_probe_leaves_a_backlog_and_a_tear`
- `r7_levers` (4): `a_streamed_columns_cells_cost_a_few_dozen_cycles_each`, `a_streamed_lines_gather_adds_the_first_tile_as_it_reads`, `the_spawn_points_walks_cost_under_245_a_point`, `props_at_through_a_handle_agrees_on_and_off_the_map_as_the_log_fills_and_empties`
- `race_finally` (5): `a_finally_runs_after_every_win`, `a_kill_runs_the_finally_at_the_statement_or_in_phase_5`, `break_continue_and_return_out_of_a_race_run_the_finally`, `when_handlers_fire_on_rising_edges`, `a_par_ends_with_its_last_branch`
- `race_rest` (15): `a_replaced_members_finally_runs_at_the_spawn`, `a_replaced_busy_when_handlers_successor_fires`, `a_when_handler_replacing_its_own_slot_is_refused`, `a_branchs_suspension_ends_when_it_loses_or_leaves`, `a_return_in_one_branch_ends_a_losing_branchs_suspension`, `a_return_out_of_a_race_in_a_task_leaves_the_race`, `a_race_finally_and_a_par_in_a_task`, `nested_named_suspends_freeze_the_union`, `suspend_others_nested_in_a_named_one`, `sibling_branches_named_suspends_end_each_their_own`, `an_aborted_branchs_named_suspend_ends_at_the_race`, `a_second_named_issuer_waits_for_the_first`, `a_named_pool_and_kind_freeze_and_others_run`, `a_named_pool_sharing_its_kind_is_refused`, `an_actors_named_suspend_freezes_a_pooled_kind`
- `race_waits` (13): `kill_self_by_reference_in_a_race`, `kill_self_by_reference_in_a_race_no_proc`, `own_kill_in_a_task_par_with_a_suspension`, `return_from_a_task_race_ends_a_suspension_at_once`, `goto_in_a_task_race_inside_a_race`, `walk_body_awaits_a_waiting_task`, `walk_waits_while_members_die_on_their_visit_tick`, `scene_walk_waits_while_members_die`, `every_body_wait_boundaries`, `every_body_waits_across_a_freeze`, `every_body_awaits_and_walks`, `kill_self_by_reference_in_a_first_branch`, `kill_self_by_reference_in_a_first_branch_no_proc`
- `races` (8): `a_race_whose_second_branch_wins_agrees_with_the_interpreter`, `nested_races_of_four_branches_agree_with_the_interpreter`, `a_race_in_a_pooled_actor_that_kills_itself_agrees_with_the_interpreter`, `a_goto_in_a_branch_stops_the_later_branches_agrees_with_the_interpreter`, `a_join_after_a_later_winner_that_suspends_agrees_with_the_interpreter`, `later_winners_in_actors_agree_with_the_interpreter`, `branches_waiting_on_buttons_agree_with_the_interpreter`, `later_branches_that_never_wait_agree_with_the_interpreter`
- `raise_awaits` (3): `a_raised_handler_whose_first_wait_is_a_tasks`, `a_raised_handler_whose_first_wait_is_a_fade`, `a_raised_handler_whose_first_wait_is_in_a_race`
- `rand_spans` (4): `rand_with_computed_u8_bounds_agrees`, `rand_with_computed_i8_bounds_agrees`, `rand_of_a_stream_with_computed_bounds_agrees`, `constant_bounds_embed_no_span_routine`
- `raster_hud` (7): `a_top_hud_over_bands_shows_as_the_interpreters`, `bands_and_a_hud_in_one_scene_agree_on_every_frame`, `bands_and_a_hud_under_ten_objects_land_in_hblank`, `seamless_gotos_between_every_pair_agree_on_every_frame`, `cut_gotos_between_every_pair_agree_on_every_frame`, `a_lag_frame_after_a_seamless_goto_between_hud_and_band_scenes_shows_the_last_frame`, `a_scene_with_both_and_a_program_with_both_lower_and_emit`
- `raster_rom` (7): `scroll_x_by_line_and_fixed_stretches_agree`, `scroll_y_by_line_agrees`, `both_axes_by_line_agree`, `two_bands_on_one_target_agree`, `a_band_reading_a_computed_let_agrees`, `a_scene_change_shows_the_new_scenes_bands`, `lines_no_band_names_keep_the_cameras_scroll`
- `raster_s4` (1): `raster_agrees_with_the_interpreter_on_the_rom`
- `reach_positions_agree` (2): `await_operands_from_locals_across_a_wait_agree`, `place_indexes_and_for_bounds_from_locals_across_a_wait_agree`
- `read_blocks` (2): `a_long_run_of_adjacent_fields_is_read_as_one_block`, `a_short_run_is_read_a_byte_at_a_time`
- `recycle_refs` (3): `a_local_copy_of_a_for_item_reads_none_after_its_replacement`, `a_task_actor_parameter_reads_none_after_its_replacement`, `a_hit_binder_reads_none_after_its_replacement`
- `recycle_rom` (3): `a_spawn_into_a_full_recycle_pool_replaces_its_oldest_as_the_interpreter_does`, `a_full_recycling_spawns_arguments_read_the_pool_after_the_replacement`, `a_recycling_spawn_whose_oldest_may_be_running_agrees_or_is_refused`
- `ref_fields` (1): `fields_through_script_held_references_agree`
- `repaint_rom` (3): `repaint_agrees_with_the_interpreter_on_a_ram_and_an_edits_map`, `repaint_lands_the_same_hardware_cells_as_the_statement_it_stands_for`, `repaint_through_a_bare_map_parameter_in_a_game_of_two_tilesets_agrees`
- `rv102_probes` (1): `rv102_a_relative_build_dir_is_counted_where_gbcli_serve_resolves_it`
- `rv113_fixes` (3): `a_two_byte_local_keeps_its_high_byte_beside_a_later_local`, `a_local_survives_an_emit_in_a_for_body`, `a_group_of_two_of_three_scenes_is_compared_only_in_them`
- `rv113_probes` (12): `rv113_eighth_temporary_survives_a_bin_with_an_addressed_operand`, `rv113_a_local_survives_an_emit`, `rv113_goto_in_a_for_body`, `rv113_break_in_a_for_body_inside_a_while`, `rv113_spawn_in_a_for_body_with_an_owner_field_argument`, `rv113_control_spawn_with_an_owner_field_argument`, `rv113_spawn_pos_from_a_px_variable`, `rv113_two_pools_of_one_kind_compare`, `rv113_raise_from_an_emit_in_a_for_body`, `rv113_signed_compares_at_the_edges`, `rv113_control_raise_from_an_emit`, `rv113_state_past_the_first_wram_bank`
- `rv114_probes` (7): `rv114_mixed_compare_u8_i8`, `rv114_start_values`, `rv114_emit_in_an_entrys_loop`, `rv114_emit_after_a_branch_that_waits`, `rv114_break_out_of_suspend_in_while`, `rv114_every_3_with_a_waiting_body`, `rv114_owner_test_on_a_second_site`
- `rv117_probes` (13): `rv117_wide_arith_globals`, `rv117_wide_arith_fields`, `rv117_wide_compares_of_fields`, `rv117_mixed_compare_as_a_value`, `rv117_wide_value_forms`, `rv117_emit_and_goto_in_an_if_in_a_for`, `rv117_spawn_in_a_for_with_wide_args`, `rv117_hit_binder_after_a_wait`, `rv117_hit_binder_in_a_waiting_loop`, `rv117_every_n_periods`, `rv117_mixed_compares_at_four_bytes`, `rv117_wide_binder_field_across_an_emit`, `rv117_guard_let_spawn_when_full`
- `rv119_probes` (5): `rv119_a_steady_backlog_never_restarts_the_queue`, `rv119_the_steady_backlog_is_bounded_on_the_interpreter`, `rv119_a_goto_tick_past_the_queue_bytes`, `rv119_text_in_an_actor_keeps_its_base`, `rv119_holes_and_centers_agree`
- `rv124_probes` (15): `rv124_field_of_a_call_survives_a_second_call`, `rv124_two_record_arguments_from_one_fn`, `rv124_record_argument_from_a_fn_the_callee_calls`, `rv124_mixed_construction_passed_by_address`, `rv124_reordered_slots_passed_by_address`, `rv124_nested_calls_and_live_temps`, `rv124_shift_rows`, `rv124_floor_ceil_negative`, `rv124_single_kind_passed_by_address`, `rv124_pointers_passed_on`, `rv124_let_record_passed_to_a_record_parameter`, `rv124_overlapping_whole_value_assignment`, `rv124_pos_y_through_a_v2_parameter`, `rv124_return_from_inside_a_pool_loop`, `rv124_inlined_proc_return_inside_a_routine`
- `rv126_probes` (13): `rv126_props_at_of_a_ram_map_from_another_scene`, `rv126_settile_of_a_ram_map_from_another_scene`, `rv126_legend_spawn_argument_types`, `rv126_settile_backs_the_lane_up`, `rv126_map_reads_of_narrow_coordinates_and_a_map_var`, `rv126_map_reads_of_narrow_coordinates`, `rv126_settile_past_the_hardware_map_agrees`, `rv126_text_default_layer_of_a_kind_in_two_scenes`, `rv126_anim_of_a_reused_slot`, `rv126_legend_spawn_few_arguments`, `rv126_spawn_statement_many_arguments`, `rv126_text_default_layer_of_a_kind_in_two_scenes_runs`, `rv126_settile_at_the_last_hardware_column`
- `rv128_probes` (12): `rv128_a_race_reentered_from_a_later_winner_agrees`, `rv128_a_menu_race_reentered_after_a_press_agrees`, `rv128_two_races_in_sequence_in_a_loop_agree`, `rv128_an_inner_race_reentered_from_its_later_winner_agrees`, `rv128_a_race_in_a_suspend_body_agrees`, `rv128_a_race_in_a_handler_agrees`, `rv128_top_level_lets_of_several_types_agree`, `rv128_an_actors_race_in_its_suspend_body_agrees`, `rv128_a_slot_reused_after_a_kill_mid_race_agrees`, `rv128_text_over_a_map_without_a_hud_agrees`, `rv128_a_call_on_the_shallower_side_agrees`, `rv128_a_kill_in_a_later_branch_stops_the_actors_later_trails`
- `rv129_probes` (8): `rv129_an_actor_spawned_from_an_inlined_proc_in_another_scene_agrees`, `rv129_a_ram_map_read_by_an_actor_spawned_from_an_inlined_proc_agrees_or_is_refused`, `rv129_a_later_branch_that_wins_in_the_forks_tick_agrees`, `rv129_a_later_branch_with_a_record_that_wins_in_the_forks_tick_agrees`, `rv129_a_suspend_body_ended_by_a_later_winner_agrees`, `rv129_a_race_in_an_actors_second_trail_agrees`, `rv129_a_handler_raced_and_pressed_again_agrees`, `rv129_a_scene_handler_raced_and_pressed_again_agrees`
- `rv131_probes` (8): `rv131_a_scene_field_reference_to_a_killed_actor_agrees`, `rv131_a_task_reference_replaced_by_a_recycle_spawn_agrees`, `rv131_a_recycle_spawn_when_full_agrees`, `rv131_signed_division_agrees_or_is_refused`, `rv131_a_signed_remainder_by_a_power_of_two_agrees`, `rv131_a_task_holding_a_reference_in_a_record_agrees_or_is_refused`, `rv131_a_vector_passed_to_a_task_is_its_value_at_the_await`, `rv131_signed_i16_division_agrees`
- `rv132_probes` (1): `rv132_u32_array_at_a_computed_index`
- `rv135_probes` (1): `rv135_a_for_over_a_pool_another_scene_holds_agrees_or_is_refused`
- `rv137_probes` (4): `rv137_f1_a_record_of_two_reference_calls_keeps_both`, `rv137_f1_a_spawn_passed_two_reference_calls_keeps_both`, `rv137_f3_a_let_record_holding_a_reference_copies_in_the_checked_form`, `rv137_f3_a_let_record_holding_a_reference_passed_to_a_proc`
- `rv141_probes` (4): `rv141_a_tick_room_two_bytes_short_of_the_end_wraps`, `rv141_u8_holes_show_their_digits`, `rv141_settile_on_a_cell16_map_agrees`, `rv141_a_lagging_tick_with_a_hud_agrees`
- `rv143_probes` (4): `rv143_shifted_temporaries_are_read_again`, `rv143_nested_wide_temporaries_agree`, `rv143_constants_with_zero_low_bytes_agree`, `rv143_f1_a_relative_jump_target_forgets_what_is_known`
- `rv144_probes` (4): `rv144_ticks_near_the_frame_end_neither_start_under_a_frame_nor_lose_a_wake`, `rv144_a_program_without_a_queue_ticks_at_most_once_a_frame`, `rv144_a_program_with_a_queue_ticks_at_most_once_a_frame`, `rv144_cuts_with_a_hud_agree`
- `rv147_probes` (8): `rv147_camera_passed_by_value_to_a_proc_writing_it`, `rv147_var_passed_by_value_to_a_proc_writing_it_is_refused`, `rv147_scroll_registers_without_a_queue`, `rv147_clear_edits_in_an_allow_tear_scene`, `rv147_settiles_in_an_allow_tear_scene_agree`, `rv147_a_scene_field_default_reads_the_reset_camera`, `rv147_a_chosen_edits_map_is_drawn_patched`, `rv147_camera_and_edits_lir_round_trips`
- `rv148_probes` (6): `rv148_repeat_with_a_call_in_a_proc`, `rv148_vector_in_place_aliased_through_a_pool_walk`, `rv148_vector_copy_aliased_through_a_pool_walk`, `rv148_repeat_with_a_call_statement`, `rv148_spills_across_an_emit_into_the_same_kind`, `rv148_vector_in_place_reads_its_own_swapped_components`
- `rv149_probes` (1): `rv149_the_shadow_tests_camera_program_reaches_its_shadow_block`
- `rv151_probes` (6): `rv151_compound_await_in_a_repeat`, `rv151_a_var_passed_by_value_to_a_task_that_writes_it`, `rv151_the_camera_passed_by_value_to_a_task_that_writes_it`, `rv151_an_emit_in_the_callee_writes_a_by_value_argument`, `rv151_a_construction_one_leaf_below_the_destination`, `rv151_a_construction_through_a_single_actors_name`
- `rv152_probes` (4): `rv152_screen_plus_one_despawns_on_every_edge_agree`, `rv152_kill_on_the_despawn_tick_and_despawn_with_reentry_agree`, `rv152_eighty_points_lower_and_eighty_one_are_refused`, `rv152_recycle_pool_at_its_capacity_lowers_and_past_it_is_refused`
- `rv153_probes` (13): `rv153_every_timers_walked_after_the_cutter`, `rv153_every_timers_walked_before_the_cutter`, `rv153_every_timers_in_the_cutters_pool`, `rv153_fades_of_one_and_five`, `rv153_a_faded_cut_in_the_first_tick_of_a_faded_in_scene`, `rv153_a_bare_cut_in_the_first_tick_of_a_faded_in_scene`, `rv153_bare_gotos_back_and_forth_from_first_ticks`, `rv153_two_cuts_in_one_tick_a_later_one_and_one_under_suspend`, `rv153_cut_bodies_that_kill`, `rv153_a_cut_body_that_breaks_or_continues`, `rv153_a_cut_body_that_spawns`, `rv153_a_fade_in_is_dropped_by_the_next_scene_start`, `rv153_a_cut_that_starts_its_scene_again`
- `rv154_probes` (4): `rv154_break_and_continue_restore_the_owner_base`, `rv154_fixed_products_by_powers_of_two_agree`, `rv154_non_constant_or_non_power_multipliers_agree`, `rv154_power_of_two_constants_lower`
- `rv155_probes` (9): `rv155_an_actors_bare_cut_in_a_gotos_tick_is_dropped`, `rv155_a_faded_cut_in_a_gotos_tick_is_dropped`, `rv155_a_pooled_cutter_at_the_end_of_its_first_pool`, `rv155_a_pooled_cutter_at_the_start_of_its_second_pool`, `rv155_cuts_in_press_handlers_before_every_handlers`, `rv155_a_cut_in_the_turn_a_suspension_ends`, `rv155_a_cut_body_spawns_an_every_actor`, `rv155_a_cutter_spawns_an_every_actor_before_its_cut`, `rv155_sound_across_first_tick_bare_cuts`
- `rv159_probes` (21): `rv159_recycle_argument_default_spawns_into_the_same_pool`, `rv159_kind_field_default_runs_before_the_written_argument`, `rv159_variable_subscript_read_before_a_default_writes_it`, `rv159_optional_field_read_before_a_default_writes_it`, `rv159_payload_default_runs_after_the_earlier_read`, `rv159_whole_record_read_before_a_default_writes_it`, `rv159_local_reference_to_the_replaced_member_reads_none`, `rv159_local_reference_to_the_replaced_member_checked_form`, `rv159_for_item_alive_after_its_replacement`, `rv159_for_item_alive_after_its_replacement_address_form`, `rv159_indexed_assignment_reads_its_index_before_the_value`, `rv159_indexed_compound_assignment_reads_its_index_before_the_value`, `rv159_indexed_field_assignment_reads_its_index_before_the_value`, `rv159_for_body_replaces_a_later_item`, `rv159_emit_through_a_record_default_reaches_a_recycling_spawn`, `rv159_when_condition_reads_before_its_default`, `rv159_many_pinned_reads_spill_in_order`, `rv159_hit_handler_replaces_the_other_side_in_place`, `rv159_hit_handler_replaces_the_other_side_elsewhere`, `rv159_recycle_pool_across_scene_changes`, `rv159_recycle_after_middle_frees`
- `rv163_fixes` (5): `a_fade_in_a_task_agrees_with_the_interpreter`, `a_fade_a_race_drops_agrees_with_the_interpreter`, `a_fixed_text_above_the_box_from_an_actor_is_refused_before_both_sides`, `a_text_past_a_top_hud_from_an_actor_is_refused_before_both_sides`, `a_text_running_on_past_a_top_hud_from_an_actor_is_refused_before_both_sides`
- `rv163_probes` (3): `rv163_a_menu_past_the_box_is_refused_before_both_sides`, `rv163_a_frozen_fade_and_say_agree`, `rv163_held_buttons_press_once_on_both_sides`
- `rv164_probes` (6): `rv164_match_rows_negatives_and_binders_across_waits`, `rv164_match_guard_calls_a_matching_fn`, `rv164_match_on_an_optional_chain`, `rv164_match_binder_read_after_a_wait`, `rv164_banked_scene_start_stops_reach_their_bank`, `rv164_banked_scene_start_stops_in_the_scenes_bank_agree`
- `rv165_probes` (6): `rv165_sav_bytes_of_more_saved_types_agree`, `rv165_saved_map_var_sav_bytes_agree`, `rv165_match_binder_of_a_local_var_overwritten_in_the_arm`, `rv165_union_local_var_takes_another_variant`, `rv165_record_local_var_written_after_a_constant_start`, `rv165_union_rebuilt_from_its_own_binders`
- `rv166_probes` (9): `rv166_computed_shifts_of_wide_and_fixed_values`, `rv166_ranges_at_type_bounds_and_nested_exits`, `rv166_px_array_argument_element_across_a_page`, `rv166_big_array_argument_at_a_constant_index_past_255`, `rv166_a_program_with_only_unfaded_seamless_gotos_builds`, `rv166_seamless_start_into_an_allow_tear_scene_with_no_map`, `rv166_gotos_every_tick_across_seamless_changes`, `rv166_a_faded_goto_in_a_race_branch_ends_the_race`, `rv166_a_blocked_goto_stops_its_trail`
- `rv167_probes` (12): `rv167_two_inout_elements_at_computed_indexes`, `rv167_pooled_array_of_records_field`, `rv167_pooled_locals_in_several_trails`, `rv167_pooled_ranges_with_their_own_ends`, `rv167_stored_local_inside_walks`, `rv167_pooled_until_match_and_par_locals`, `rv167_a_wait_inside_an_elements_for`, `rv167_one_task_awaited_by_two_pool_members`, `rv167_handler_awaits_a_yielding_task`, `rv167_handler_yields`, `rv167_one_task_run_by_two_owners`, `rv167_a_raised_handlers_computed_wait`
- `rv168_probes` (4): `rv168_a_seamless_change_into_a_scene_newly_holding_a_parted_sprite_agrees`, `rv168_a_pars_finally_at_the_join_and_in_phase_5_agrees`, `rv168_a_parts_stream_split_across_ticks_agrees`, `rv168_control_a_seamless_change_with_the_power_on_look_agrees`
- `rv170_probes` (5): `rv170_every_instruction_of_a_rom_save_leaves_old_new_or_none`, `rv170_a_header_restart_from_more_slots_steps_safely_and_agrees`, `rv170_a_header_restart_from_fewer_slots_steps_safely_and_agrees`, `rv170_crafted_slots_at_the_edges_read_alike`, `rv170_blocked_counts_agree_across_a_goto_cut`
- `rv172_probes` (1): `rv172_seamless_start_draws_alike_every_tick_of_the_stream`
- `rv173_probes` (3): `rv173_a_var_element_at_a_local_index_is_read_when_shown`, `rv173_a_local_element_at_a_var_index_reads_the_index_when_shown`, `rv173_a_stored_text_beside_a_wide_hole_is_drawn_whole_under_128`
- `rv174_probes` (23): `rv174_kill_then_goto_runs_each_finally_once`, `rv174_nested_finally_order_on_kill`, `rv174_pooled_named_suspend_later_slot_first`, `rv174_emit_entered_handler_waits_to_issue`, `rv174_killed_issuer_ends_its_named_suspension`, `rv174_recycled_issuer_ends_its_named_suspension`, `rv174_goto_ends_an_actors_named_suspension`, `rv174_pool_param_walks_nested_in_walks`, `rv174_non_folding_lets_in_waits_and_tasks`, `rv174_optional_script_ref_across_a_wait_reads_none`, `rv174_min_max_of_three_calls_of_one_fn`, `rv174_recycle_finally_from_an_actor_and_a_walk`, `rv174_own_kill_in_a_suspend_body_ends_it_in_phase_5`, `rv174_own_kill_in_a_race_ends_a_losers_suspension_in_phase_5`, `rv174_goto_in_a_race_ends_a_losers_suspension_in_phase_5`, `rv174_own_kill_in_a_branchs_suspend_body_ends_it_in_phase_5`, `rv174_optional_script_ref_after_a_recycle_reads_none`, `rv174_par_and_race_joins_in_the_walk`, `rv174_kill_in_a_pool_param_walk`, `rv174_raise_through_a_race_and_nested_awaits`, `rv174_kill_through_a_proc_in_a_race_ends_a_suspension_in_phase_5`, `rv174_goto_through_a_proc_in_a_suspend_body`, `rv174_ticks_across_a_goto`
- `rv175_probes` (15): `rv175_a_spawn_local_across_a_wait_reads_none_after_its_slot_is_reused`, `rv175_a_spawn_local_across_a_wait_reads_none_after_its_actor_dies`, `rv175_nested_dispatch_over_one_pool_with_payloads_agrees`, `rv175_wide_payloads_agree`, `rv175_named_streams_across_scene_changes_agree`, `rv175_a_named_stream_drawn_by_actors_agrees`, `rv175_a_goto_between_scenes_of_different_windows_shows_as_the_interpreters`, `rv175_a_goto_between_scenes_of_different_windows_covered_shows_as_the_interpreters`, `rv175_the_seamless_gotos_last_old_frame_shows_the_old_scenes_window`, `rv175_after_a_seamless_goto_covered_the_new_window_shows_as_the_interpreters`, `rv175_a_seamless_goto_between_scenes_of_different_windows_shows_as_the_interpreters`, `rv175_after_a_seamless_goto_the_new_windows_show_as_the_interpreters`, `rv175_a_goto_to_a_scene_with_no_window_shows_as_the_interpreters`, `rv175_a_spawns_reference_reads_none_after_a_recycle`, `rv175_count_and_first_in_a_kills_tick_agree`
- `rv178_probes` (5): `rv178_a_stored_text_before_a_one_digit_hole_is_drawn_whole`, `rv178_a_text_of_exactly_128_glyphs_is_drawn_whole`, `rv178_a_head_and_a_u16_tail_are_drawn_whole`, `rv178_two_stored_texts_and_a_digit_are_drawn_whole`, `rv178_a_name_tail_is_drawn_whole`
- `rv180_probes` (10): `rv180_a_spawns_argument_is_the_reference_before_it`, `rv180_a_spawns_argument_with_a_full_pool_and_an_else_agrees`, `rv180_a_spawns_argument_across_a_wait_agrees`, `rv180_own_kill_then_a_walk_in_finally`, `rv180_own_kill_two_races_deep_runs_both_finals_marked`, `rv180_kill_by_reference_then_a_walk_in_finally`, `rv180_a_kill_by_reference_in_nested_races_agrees`, `rv180_a_blit_at_an_owner_field_in_a_walk_agrees`, `rv180_a_text_at_a_var_in_a_walk_agrees`, `rv180_a_text_at_an_owner_field_in_a_walk_agrees`
- `rv183_probes` (10): `rv183_f1_stored_text_then_a_hole_within_128_glyphs`, `rv183_f1_control_a_short_stored_text_then_a_hole_agrees`, `rv183_f2_stored_template_whose_widest_passes_128`, `rv183_e1cfjv_a_pooled_kinds_say_is_refused_by_name`, `rv183_two_says_at_once_agree_cell_for_cell`, `rv183_f2_a_u16_hole_in_a_stored_template_within_128`, `rv183_f2_a_u16_hole_with_a_width_fills_128_exactly`, `rv183_f2_a_fixed_hole_in_a_stored_template_within_128`, `rv183_f2_a_negative_fixed_hole_fills_128_exactly`, `rv183_f2_a_nested_stored_text_then_a_hole_within_128`
- `rv184_probes` (10): `rv184_f1_killable_kinds_default_that_emits_runs_its_later_defaults`, `rv184_f1_default_that_spawns_a_computed_kind_runs_its_later_defaults`, `rv184_self_killing_default_leaves_folded_fields_below_it_as_the_interpreter_does`, `rv184_f3_assigned_spawn_whose_default_kills_the_spawner_still_assigns`, `rv184_start_rule_over_its_binder_of_256_elements`, `rv184_assigned_u16_fill_of_256_elements`, `rv184_f1_spawn_points_of_a_killable_kind_with_emitting_defaults`, `rv184_f1_scene_start_that_spawns_a_killable_kind_with_emitting_defaults`, `rv184_f2_default_whose_emit_kills_the_new_actor_zeroes_the_fields_below`, `rv184_f2_kill_self_in_a_default_zeroes_the_folded_fields_below_it_only`
- `rv185_probes` (14): `rv185_a_spawn_whose_argument_is_its_own_target_reads_the_old_value`, `rv185_a_spawn_whose_argument_is_its_own_target_in_a_full_pool`, `rv185_three_stored_texts_fill_128`, `rv185_three_stored_texts_with_pieces_between`, `rv185_empty_stored_texts_around_a_full_one`, `rv185_u8_holes_at_each_digit_count_fill_128`, `rv185_u16_holes_at_each_digit_count_fill_128`, `rv185_u16_holes_with_widths_fill_128`, `rv185_a_say_of_two_stored_texts_and_a_digit_within_128`, `rv185_fixed_holes_in_each_format_fill_128`, `rv185_eight_nested_texts_with_a_dry_fixed_hole_fill_128`, `rv185_the_roms_text_depth_is_the_languages_limit`, `rv185_eight_nested_texts_are_drawn_whole`, `rv185_every_hole_kind_in_one_stored_template_fills_128`
- `rv186_probes` (10): `rv186_f1_if_let_spawn_kill_in_a_race_runs_the_whole_finally`, `rv186_f1_kill_self_under_a_spawning_if_let_runs_the_whole_finally`, `rv186_control_kill_self_race_runs_its_finally`, `rv186_f2_a_spawn_argument_proc_after_a_killing_default_runs_whole`, `rv186_f2_two_emitting_defaults_after_a_killing_default_run_whole`, `rv186_f2_nested_placed_procs_after_a_killing_default_run_whole`, `rv186_f2_a_loop_of_emits_after_a_killing_default_runs_whole`, `rv186_f2_a_kill_by_reference_then_more_code_runs_whole`, `rv186_f1_finally_with_a_race_under_a_spawning_if_let`, `rv186_control_if_let_spawn_in_a_for_over_a_pool`
- `rv187_probes` (11): `rv187_every_frame_of_x_by_line_agrees`, `rv187_one_and_two_line_stretches_agree`, `rv187_a_band_reading_a_var_array_refills`, `rv187_a_band_reading_a_record_field_refills`, `rv187_a_lag_frame_after_a_seamless_goto_shows_the_last_frame`, `rv187_every_frame_across_cut_gotos_agrees`, `rv187_every_frame_with_a_camera_and_lag_frames_agrees`, `rv187_short_stretches_under_ten_objects_land_in_hblank`, `rv187_bands_reading_ticks_and_the_camera_agree`, `rv187_a_band_reading_loading_agrees`, `rv187_a_band_reading_loading_agrees_at_each_tick`
- `rv188_probes` (12): `rv188_k_for_pool`, `rv188_k_two_procs_emit_and_temps`, `rv188_k_spawn_in_proc`, `rv188_control_idle`, `rv188_k_spawn_args_in_for_over_pool`, `rv188_k_spawn_args_in_race_with_finally`, `rv188_constant_leaf_types_and_two_dimensions`, `rv188_constant_past_256_bytes_at_a_computed_index`, `rv188_table_rows_past_a_page_boundary`, `rv188_f1_small_constant_across_a_page_boundary`, `rv188_has_save_only_in_a_proc`, `rv188_restore_only_in_a_proc`
- `rv189_probes` (1): `rv189_eight_nested_texts_through_an_array_element_agree`
- `rv191_probes` (9): `rv191_sin_cos_every_angle_and_wide_contexts`, `rv191_sin_cos_of_constants_elements_and_fields`, `rv191_pair_walks_nested_killed_and_in_fns`, `rv191_pair_walk_over_protocol_pool_parameter`, `rv191_array_shapes_compared_on_both_sides`, `rv191_arrays_in_slots_never_spawned`, `rv191_union_payload_deep_in_arrays_of_records`, `rv191_pokes_at_elements`, `rv191_arrays_in_union_payloads`
- `rv192_probes` (11): `rv192_restore_in_a_condition_writes_the_walked_array`, `rv192_spawn_default_writes_the_walked_array`, `rv192_record_default_writes_the_walked_array`, `rv192_a_walk_over_256_rows_agrees`, `rv192_nested_walks_over_one_var_array_agree`, `rv192_let_local_bound_to_a_var_array_agrees`, `rv192_emit_writes_the_var_behind_a_by_value_parameter`, `rv192_top_hud_split_then_an_entry_on_the_next_line`, `rv192_top_hud_split_beside_every_stretch_boundary`, `rv192_one_line_stretches_without_a_window`, `rv192_bottom_splits_beside_stretch_boundaries`
- `rv193_probes` (5): `a_u16_element_and_value`, `a_u16_compound`, `an_arithmetic_index`, `a_signed_and_bool_array`, `a_whole_record_element_from_a_chain`
- `rv194_probes` (10): `the_dry_run_holes_show_their_digits`, `holes_of_casts_and_expressions_agree`, `constant_holes_in_a_scene_text_agree`, `placed_and_centered_integer_holes_agree`, `locals_and_parameters_in_holes_agree`, `actor_fields_in_holes_agree`, `a_walk_over_a_pool_shows_member_fields`, `constant_holes_in_a_top_level_text_agree`, `a_stored_integer_hole_near_the_buffers_end_agrees`, `a_typed_out_say_shows_integers`
- `rv195_probes` (16): `rv195_a_global_walked_while_written_through_an_alias_is_refused_or_agrees`, `rv195_walk_over_a_local_let_bound_from_a_written_var`, `rv195_write_reached_through_a_record_default`, `rv195_scene_field_written_through_an_inout_call`, `rv195_two_waiting_walks_in_par_branches`, `rv195_waiting_walk_restarted_by_goto`, `rv195_pooled_handler_walk_copies_per_slot`, `rv195_pooled_kind_awaits_a_task_with_a_waiting_walk`, `rv195_pooled_script_walk_without_wait`, `rv195_by_value_param_aliasing_a_global_written_through_a_default`, `rv195_snapshot_buffers_past_wram_are_refused`, `rv195_nested_union_payloads_agree`, `rv195_nested_union_in_an_actor_field_agrees`, `rv195_actor_twin_tag_order`, `rv195_nested_union_in_a_var_and_scene_field_agrees`, `rv195_snapshot_buffers_that_fit_wram_build`
- `rv196_probes` (7): `rv196_a_snapshot_buffer_at_an_aligned_at_never_crosses_d000`, `rv196_a_wide_var_across_d000_builds_or_is_refused_by_name`, `rv196_bands_by_line_beside_a_sound_agree`, `rv196_a_drain_past_the_budget_beside_bands_a_hud_a_fade_and_sound_agrees`, `rv196_bands_by_line_beside_four_voices_sounding_agree`, `rv196_bands_by_line_beside_four_voices_and_ten_objects_on_a_moving_line_agree`, `rv196_the_sound_probe_has_timer_and_sound`
- `rv197_probes` (1): `rv197_a_queued_tick_ending_at_the_vblank_keeps_its_sound_in_its_own_record`
- `rv198_probes` (6): `rv198_main_loops_tick_dispatch_fits_the_shortest_band_hblank`, `rv198_main_loops_tick_dispatch_without_bands_fits`, `rv198_bands_beside_four_voices_and_objects_near_the_take_agree`, `rv198_bands_beside_four_voices_a_drain_and_objects_near_the_take_agree`, `rv198_a_band_request_at_the_tick_dispatch_returns_in_hblank`, `rv198_bands_beside_four_voices_a_full_drain_and_objects_near_the_take_agree`
- `rv204_probes` (13): `rv204_a_let_template_copied_agrees`, `rv204_a_copy_of_exactly_128_glyphs_agrees`, `rv204_element_holes_into_grown_text_places_agree`, `rv204_wide_and_proc_element_holes_agree`, `rv204_a_menu_picked_among_three_values_agrees`, `rv204_a_menu_picked_among_sixteen_values_agrees`, `rv204_a_say_of_a_copied_text_agrees`, `rv204_actors_copying_framed_text_locals_agree`, `rv204_a_dialog_picked_among_let_templates_agrees`, `rv204_a_u16_index_into_small_arrays_agrees`, `rv204_a_menu_picked_among_seventeen_values_is_refused_by_name`, `rv204_local_texts_copied_when_stored_agree`, `rv204_a_nested_let_templates_agree`
- `rv219_probes` (4): `every_example_and_fixtures_kernel_words_are_sound`, `kernels_words_in_wramx_agree_on_the_rom`, `mul32s_bit_loop_reads_no_wram`, `mul32s_caller_stores_the_high_half_in_hram_not_wram`
- `rv220_probes` (2): `a_full_queue_beside_the_writes_agrees`, `a_write_then_a_goto_in_one_tick_agrees`
- `rv221_probes` (3): `a_cut_in_a_task_inside_a_block_agrees_with_the_interpreter`, `a_cut_in_a_task_awaited_in_a_repeat_inside_a_task_agrees`, `the_trails_local_and_the_tasks_result_survive_the_cut_on_the_rom`
- `rv222_probes` (7): `a_task_returning_a_text_agrees`, `a_task_returning_a_record_agrees`, `an_awaited_tasks_place_is_resolved_after_the_task`, `an_awaited_task_in_an_array_for_body_agrees`, `a_negative_menu_start_agrees`, `a_menu_starting_on_a_disabled_item_agrees`, `a_menu_at_the_sixteen_site_cap_agrees`
- `rv226_probes` (7): `a_text_alone_saves_its_start_value`, `a_text_alone_never_writes_past_its_record`, `a_foreign_text_count_clamps_to_the_capacity`, `a_banked_scene_saves_the_glyphs_codes`, `a_restored_astral_glyph_draws_itself`, `a_text_of_128_glyphs_saves_whole_and_129_saves_none`, `a_saved_text_passed_to_a_parameter_is_refused`
- `rv228_probes` (3): `rv228_mul32_agrees_on_the_rom_at_every_byte_and_sign_edge`, `rv228_the_bit_loop_touches_no_wram_word_at_all`, `rv228_a_plain_cut_body_builds_behind_a_forced_verdict`
- `rv230_probes` (1): `a_wide_text_inside_a_record_parameter_is_refused_both_sides`
- `rv233_fixes` (5): `rv233_a_defaulted_union_variant_holding_a_never_live_protocol_agrees`, `rv233_a_defaulted_union_variant_if_let_agrees`, `rv233_a_guard_else_that_returns_from_both_branches_agrees`, `rv233_an_if_whose_arms_both_return_agrees`, `rv233_an_if_whose_arms_both_goto_agrees`
- `rv238_probes` (3): `dead_code_after_an_all_leaving_if_never_runs_on_the_rom`, `dead_code_after_an_all_leaving_match_never_runs_on_the_rom`, `dead_code_after_a_repeat_that_always_leaves_never_runs_on_the_rom`
- `rv239_probes` (4): `a_repeat_all_of_whose_passes_continue_reaches_what_follows_it_on_the_rom`, `a_range_all_of_whose_passes_continue_reaches_what_follows_it_on_the_rom`, `a_two_byte_value_past_255_in_a_crossing_frame_agrees_with_the_interpreter`, `a_two_byte_value_past_255_in_a_crossing_frame_agrees_with_no_passes`
- `rv241_probes` (2): `the_value_per_byte_order_decides_rom0s_routines`, `the_700_byte_plan_banks_the_two_scene_scripts`
- `rv243_probes` (1): `an_initialized_picture_handle_blits_alike`
- `rv244_probes` (3): `rv244_rand_with_signed_bounds_on_a_stream_agrees`, `rv244_computed_disabled_values_past_the_items_agree`, `rv244_targets_of_one_entry_and_a_long_row_agree`
- `rv245_probes` (1): `rv245_a_zero_sfx_handle_plays_alike`
- `rv247_probes` (8): `rv247_a_walk_over_a_set_that_is_no_place_agrees_or_is_refused`, `rv247_nested_any_over_an_outer_items_array_agrees`, `rv247_nested_any_over_independent_arrays_agrees`, `rv247_a_walk_in_a_fn_called_from_a_walk_agrees`, `rv247_a_walk_over_an_array_across_a_page_agrees`, `rv247_a_routine_s_statements_keep_its_text_parameter`, `rv247_a_realigned_union_with_a_pool_agrees`, `rv247_a_small_proc_s_statements_keep_its_text_parameter`
- `rv248_probes` (4): `rv248_two_pool_members_wait_at_menus_at_once`, `rv248_two_pool_members_say_at_once`, `rv248_copies_at_chunk_boundaries_agree`, `rv248_big_items_through_a_pointer_agree`
- `rv249_probes` (1): `rv249_a_fn_returning_text_inside_an_argument_list`
- `rv250_probes` (2): `rv250_a_restored_128_glyph_text_pages_as_the_interpreter_does`, `rv250_a_walk_past_its_families_bank_falls_back_to_rom0_with_room`
- `rv251_probes` (5): `rv251_a_cell_8_corner_jump_that_wraps_mid_line_agrees`, `rv251_settiles_in_a_display_off_tick_with_a_jump_agree`, `rv251_a_cell_16_odd_ring_start_corner_agrees`, `rv251_a_narrow_cell_16_map_jumped_in_its_first_tick_agrees`, `rv251_a_cut_body_that_jumps_eight_columns_agrees`
- `rv255_probes` (13): `rv255_a_shared_task_returning_at_once_keeps_the_callers_locals`, `rv255_a_goto_from_a_later_branch_aborts_a_shared_body`, `rv255_shared_records_walk_in_the_interpreters_order_first_site_outside`, `rv255_shared_records_walk_in_the_interpreters_order_first_site_deep`, `rv255_nested_shared_bodies_abort_innermost_first`, `rv255_a_par_in_a_shared_body_agrees`, `rv255_the_msg_shape_shared_agrees`, `rv255_a_race_around_a_copy_holding_a_shared_site_aborts_the_body`, `rv255_three_trails_share_one_task_at_once`, `rv255_a_race_won_around_a_later_site_stops_the_shared_bodys_branch`, `rv255_two_values_of_one_shared_task_are_held_apart`, `rv255_a_return_in_the_forking_turn_of_a_shared_race_agrees`, `rv255_shared_sites_in_suspend_match_and_loops_agree`
- `rv256_probes` (3): `rv256_a_cut_body_that_moves_one_column_agrees_at_every_tick`, `rv256_a_short_cut_body_column_agrees_at_every_tick`, `rv256_a_cut_body_goto_agrees_at_every_tick`
- `rv264_probes` (3): `rv264_a_handle_drawn_in_a_scene_that_does_not_name_it`, `rv264_a_canvas_dirtied_in_a_cuts_armed_tick`, `rv264_a_canvas_dirtied_in_a_cuts_armed_tick_control`
- `rv265_probes` (6): `rv265_reseed_streams_out_of_name_order`, `rv265_reseed_in_a_task_twice_a_tick`, `rv265_reseed_in_par_branches`, `rv265_reseed_in_a_cut_and_an_actor`, `rv265_reseed_in_handlers`, `rv265_f3_a_handle_passed_by_a_legend_spawn`
- `rv266_probes` (7): `fuzz_random_canvas_programs_agree`, `trickle_order_and_cursor_match_the_interpreters`, `fuzz_landed_slots_hold_the_buffer`, `fuzz_scenes_cuts_saves_agree`, `handles_alternate_between_canvases`, `an_actors_fields_survive_every_builtin`, `the_256th_canvas_loads_its_descriptor`
- `rv267_probes` (12): `rv267_ring_smoke`, `rv267_shadow_size_sweep`, `rv267_print_layout`, `rv267_shadow_never_crosses_or_overlaps`, `rv267_banked_ram_ring_through_handle`, `rv267_cell16_edits_at_the_edges`, `rv267_mixed_cell_sizes_edits_and_ram_through_handles`, `rv267_print_first_tiles`, `rv267_which_straddle_sizes_lower`, `rv267_a_handle_names_ram_in_one_scene_and_edits_in_the_next`, `rv267_a_far_start_with_cells_written_around_it`, `rv267_cell8_and_cell16_rings_in_one_program`
- `rv83a_probes` (8): `rv83a_a_live_only_owner_is_live_on_the_rom_when_its_kind_byte_says_so`, `rv83a_a_pool_counter_mapped_to_memory_is_compared_or_refused`, `rv83a_a_pool_both_read_and_counted_compares_its_count_as_dollar_live`, `rv83a_slot_ten_is_not_slot_one`, `rv83a_u32_halves_and_signed_i16_decode`, `rv83a_an_unsorted_key_script_drives_the_rom_as_it_drives_the_interpreter`, `rv83a_serve_refuses_a_gbcli_of_another_protocol_with_exit_5`, `rv83a_a_gbcli_without_the_version_op_is_a_protocol_mismatch`
- `rv94_probes` (3): `rv94_scoped_by_does_not_match_a_longer_name`, `rv94_scoping_the_scene_or_ticks_field_is_refused`, `rv94_camera_extremes_decode_with_sign_and_scale`
- `save_slots_rom` (2): `a_rebuild_with_a_grown_saved_set_restores_slot_1_on_the_rom`, `the_rom_zeroes_the_slot_checksum_before_its_records`
- `saved_says` (1): `a_say_of_a_restored_text_pages_its_glyphs`
- `saves` (3): `a_save_survives_a_power_cycle_and_agrees_with_the_interpreter`, `a_saved_union_survives_a_power_cycle_and_its_sav_is_the_interpreters`, `a_saved_text_round_trips_a_power_cycle_and_its_sav_is_the_interpreters`
- `say_wrap66` (9): `a_say_with_holes_pages_as_the_interpreter_does_in_a_four_row_box`, `a_say_with_holes_pages_as_the_interpreter_does_in_a_two_row_box`, `a_say_with_holes_pages_as_the_interpreter_does_in_a_one_row_box`, `a_dialog_with_holes_offers_its_choice_where_the_interpreter_does`, `a_say_of_a_stored_text_wraps_at_the_await_as_the_interpreter_does`, `a_template_too_wide_for_its_buffer_is_refused_by_name`, `each_rule_of_the_breaker_at_the_boxs_edge_agrees`, `random_texts_wrap_on_the_rom_as_on_the_interpreter`, `a_say_with_holes_in_a_task_a_stored_text_hole_and_allow_tear_agrees`
- `seamless` (8): `a_faded_seamless_goto_agrees_with_the_interpreter`, `the_fade_shows_the_traced_shifts_in_bgp`, `a_seamless_goto_to_a_mapped_scene_agrees_with_the_interpreter`, `a_seamless_goto_to_a_cell_16_ram_map_agrees_with_the_interpreter`, `a_seamless_start_keeps_a_voice_both_scenes_own_sounding`, `a_banked_seamless_goto_agrees_with_the_interpreter`, `a_program_with_no_seamless_goto_emits_none_of_it`, `an_unfaded_seamless_goto_alone_builds_and_agrees`
- `self_values` (5): `self_passed_to_a_proc_agrees`, `self_passed_to_a_task_agrees`, `self_in_pooled_actors_names_each_its_own_slot`, `self_inside_a_for_agrees`, `self_stored_in_a_var_agrees`
- `serve_ephemeral` (2): `a_gbcli_from_before_the_flag_is_started_without_it`, `another_failure_is_not_retried_and_is_reported_as_it_was`
- `shadows_timer` (4): `a_camera_publishes_its_scroll_through_the_shadow_block`, `a_program_with_no_shadowed_register_emits_no_shadow_block`, `a_program_with_no_sound_has_no_timer`, `the_scroll_follows_the_camera_across_a_scene_change`
- `shared_waits` (2): `shared_and_concurrent_text_waits_agree_with_no_passes`, `the_marks_walk_stops_after_the_last_slot`
- `sin_pair_pools` (5): `sin_and_cos_of_a_run_time_angle_agree`, `a_let_table_of_fn_calls_with_sin_is_folded_and_agrees`, `a_pair_walk_over_a_pool_binds_the_slot_and_agrees`, `a_pair_walk_over_a_pool_parameter_in_a_proc_agrees`, `a_pair_walk_whose_body_waits_is_refused_and_the_plain_walk_agrees`
- `sound_plan` (3): `sound_reads_back_and_writes_back_as_written`, `the_sound_steps_writes_are_the_rows_its_code_wrote`, `sound_is_compared_as_one_value_a_tick`
- `spawn_arg_order` (1): `rv178_every_spawn_form_evaluates_its_arguments_after_the_defaults`
- `sprite_parts_stream` (1): `an_interpreter_that_streams_nothing_differs_from_the_rom`
- `std_shmup` (2): `volleys_and_weapons_agree`, `homing_orbits_pulses_shields_and_ranks_agree`
- `steps_pokes` (4): `nothing_changed_is_no_poke`, `a_write_the_layout_does_not_place_is_refused_by_name`, `an_actor_begun_or_ended_is_refused_by_name`, `a_scene_change_is_refused`
- `stored_text` (2): `a_say_of_a_stored_text_agrees`, `texts_in_arrays_records_and_named_holes_agree`
- `stored_values` (2): `a_ring_in_a_var_agrees`, `a_ring_in_a_records_field_agrees`
- `streamer` (7): `a_map_wide_and_tall_streams_both_axes_as_the_interpreter`, `an_edits_maps_picture_draws_the_logged_cells_the_ring_holds`, `a_chosen_map_streams_when_it_is_the_wide_one`, `a_goto_into_a_wide_map_draws_it_whole_as_the_interpreter`, `a_fast_scroll_splits_its_lines_across_ticks_as_the_interpreter`, `a_camera_over_a_ram_map_past_the_hardware_map_lowers`, `a_scene_that_places_the_camera_in_the_far_corner_in_its_first_tick_agrees`
- `streamer_cell16` (5): `a_cell_16_map_scrolls_its_columns_as_the_interpreter`, `a_cell_16_map_scrolls_its_rows_as_the_interpreter`, `a_cell_16_map_scrolls_both_axes_as_the_interpreter`, `a_scene_that_places_the_camera_far_in_its_first_tick_agrees`, `a_cell_16_ram_map_streams_from_its_shadow_as_the_interpreter`
- `streamer_ram` (5): `a_wide_ram_map_streams_its_columns_from_its_shadow`, `a_ram_map_wide_and_tall_streams_both_axes_from_its_shadow`, `a_tall_ram_map_streams_its_rows_from_its_shadow`, `cells_written_inside_and_outside_the_ring_are_drawn_from_the_shadow`, `a_scene_start_reloads_a_streamed_ram_maps_shadow_and_restarts_its_ring`
- `task_races` (3): `a_kill_runs_a_tasks_finally_at_the_statement_or_in_phase_5`, `returns_out_of_nested_tasks_races_and_one_task_at_two_sites`, `a_return_out_of_a_par_in_a_task`
- `task_shares` (6): `a_race_around_a_shared_task_aborts_it_and_runs_its_finally`, `a_return_out_of_a_shared_tasks_race_goes_back_to_its_site`, `nested_shared_tasks_agree`, `handlers_trails_share_their_own_and_a_scene_change_aborts_a_shared_body`, `an_actors_shared_task_agrees_and_a_kill_aborts_it`, `shared_sites_in_loops_agree`
- `task_values` (2): `a_task_value_in_a_scene_agrees_with_the_interpreter`, `a_task_value_awaited_from_a_task_and_from_a_race_agrees_with_the_interpreter`
- `text66_fixed` (2): `a_spread_of_fixed_point_values_shows_as_on_the_interpreter`, `stored_texts_with_fixed_point_holes_agree`
- `text66_run` (8): `a_text_at_a_computed_cell_agrees_with_the_interpreter`, `a_computed_position_with_holes_agrees`, `a_center_of_a_text_with_holes_agrees`, `a_fixed_text_at_a_computed_cell_agrees`, `a_text_on_a_bottom_hud_at_a_computed_row_agrees`, `a_text_off_the_map_stops_both_executors_and_one_inside_it_does_not`, `a_fixed_text_past_the_windows_rows_stops_both_executors`, `the_roms_first_computed_text_is_at_its_cell`
- `text66_tables` (2): `a_table_of_texts_shows_on_the_rom_as_on_the_interpreter`, `a_banked_game_reads_a_table_through_the_cursor`
- `text71_copies` (1): `a_stored_template_copies_a_text_locals_glyphs_on_the_rom`
- `text71_elems` (3): `a_stored_hole_at_an_index_shows_on_the_rom_as_on_the_interpreter`, `a_local_arrays_element_at_a_live_index_is_refused_by_name`, `an_integer_only_program_keeps_no_fixshortest_table`
- `text_drain` (1): `the_probe_drives_the_drain_past_one_frames_budget`
- `text_ints` (8): `every_integer_type_with_every_format_agrees`, `values_change_between_draws`, `stored_texts_hold_integers_read_now_and_copied`, `say_and_a_messages_box_show_integers`, `a_text_of_128_glyphs_with_wide_holes_agrees`, `a_hud_shows_integers`, `typed_indexes_and_stored_texts_around_integers_agree`, `a_stored_text_of_128_glyphs_with_wide_integers_agrees`
- `text_stages` (6): `messages_built_in_tasks_inlined_three_deep_agree`, `five_texts_staged_at_once_keep_apart`, `a_task_s_statements_share_staging_values_above_its_parameters`, `a_placed_proc_s_statements_stage_above_its_text_parameter`, `inlined_routines_stage_above_their_text_parameters`, `a_routine_stages_above_every_site_that_calls_it`
- `text_waits` (8): `an_await_fade_shades_the_palette_the_interpreter_shades`, `a_say_types_pages_and_answers_a_as_the_interpreters_does`, `a_says_box_shows_the_glyphs_the_interpreter_shows`, `a_say_in_a_flushed_tick_and_behind_other_writes_agrees`, `menus_move_skip_wrap_and_answer_as_the_interpreters_do`, `a_menus_box_shows_the_glyphs_the_interpreter_shows`, `dialogs_offer_their_choice_as_the_interpreters_do`, `a_dialogs_box_shows_the_glyphs_the_interpreter_shows`
- `tile_art` (5): `a_cell_8_maps_tiles_show_as_the_interpreters`, `a_wide_cell_16_strip_shows_as_the_interpreters`, `a_scene_change_that_swaps_tilesets_shows_as_the_interpreters`, `a_ram_maps_settile_shows_the_new_kinds_tile`, `a_streamed_maps_tiles_show_as_the_interpreters`
- `voices` (2): `voices_change_hands_and_an_owned_voice_drops_a_tone`, `the_wave_voice_loads_and_heals_its_samples_as_the_interpreter_does`
- `wait_walks` (5): `an_every_whose_body_waits_keeps_its_phase`, `every_phases_per_slot_across_kills_spawns_and_scene_changes`, `a_wide_every_whose_body_waits`, `a_walk_over_a_pool_whose_body_waits`, `a_walk_over_a_protocol_whose_body_waits_in_a_pooled_kind`
- `walk_banks` (6): `each_scenes_walk_is_a_unit_of_the_banked_build_only`, `a_scenes_walk_goes_to_its_scenes_bank`, `walks_past_rom0s_room_bank_with_their_scenes`, `a_walk_past_its_scenes_bank_falls_back_to_rom0`, `a_walk_that_fits_neither_bank_nor_rom0_is_an_overflow`, `a_sources_rom0_section_counts_against_rom0`
- `wide_compares` (2): `u16_compares_agree_at_their_boundaries`, `mixed_width_compares_agree_by_value`
- `wide_row_texts` (2): `texts_stored_as_values_into_a_wide_record_agree`, `a_row_s_text_into_narrow_and_saved_places_agrees`
- `window_screens` (7): `a_top_hud_shows_as_the_interpreters`, `a_top_huds_overlay_shows_as_the_interpreters`, `a_one_row_overlay_reaching_the_last_row_shows_as_the_interpreters`, `a_bottom_hud_shows_as_the_interpreters`, `a_top_and_a_bottom_hud_show_as_the_interpreters`, `a_box_beside_a_top_hud_shows_as_the_interpreters`, `a_box_against_a_top_hud_shows_as_the_interpreters`
- `zero_handles` (2): `a_set_sfx_beside_a_zero_plays_alike`, `the_other_kinds_are_held_in_no_rom_place_yet`
