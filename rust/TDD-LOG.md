# Registro TDD (gerado por tools/tdd.sh)

Cada fatia: testes escritos primeiro contra stubs `todo!()` (RED), depois implementação mínima (GREEN).

### RED — hidpp: codec curto/longo

`cargo test --offline -p dualdesk-hidpp --test frame` → exit 101

```
test decode_rejects_wrong_length_unknown_id_and_empty ... FAILED
test encode_refuses_hand_built_frame_with_too_many_params ... FAILED
test long_frame_is_twenty_bytes_and_keeps_function_and_swid ... FAILED
test short_frame_round_trips_with_zero_padding ... FAILED
test request_refuses_event_swid_bad_function_and_overflow ... FAILED
thread 'decode_rejects_wrong_length_unknown_id_and_empty' (2479279) panicked at crates/dualdesk-hidpp/src/frame.rs:55:9:
thread 'encode_refuses_hand_built_frame_with_too_many_params' (2479280) panicked at crates/dualdesk-hidpp/src/frame.rs:51:9:
thread 'long_frame_is_twenty_bytes_and_keeps_function_and_swid' (2479281) panicked at crates/dualdesk-hidpp/src/frame.rs:67:9:
thread 'short_frame_round_trips_with_zero_padding' (2479283) panicked at crates/dualdesk-hidpp/src/frame.rs:67:9:
thread 'request_refuses_event_swid_bad_function_and_overflow' (2479282) panicked at crates/dualdesk-hidpp/src/frame.rs:67:9:
test result: FAILED. 0 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-hidpp --test frame`
```

### GREEN — hidpp: codec curto/longo

`cargo test --offline -p dualdesk-hidpp --test frame` → exit 0

```
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — hidpp: erros, classificação de resposta, eventos

`cargo test --offline -p dualdesk-hidpp --test errors_events` → exit 101

```
test change_host_event_only_with_swid_zero_on_known_index ... FAILED
test connection_notification_reports_link_and_wpid ... FAILED
test events_serialize_with_stable_type_tag ... FAILED
test hidpp10_error_codes_have_stable_names ... FAILED
test long_ff_reply_is_device_error_for_same_request_only ... FAILED
test hidpp20_error_codes_have_stable_names ... FAILED
test matching_reply_returns_params ... FAILED
test other_device_or_event_is_unrelated ... FAILED
test short_8f_reply_means_device_unreachable ... FAILED
thread 'change_host_event_only_with_swid_zero_on_known_index' (2481854) panicked at crates/dualdesk-hidpp/src/event.rs:27:5:
thread 'connection_notification_reports_link_and_wpid' (2481855) panicked at crates/dualdesk-hidpp/src/event.rs:27:5:
thread 'events_serialize_with_stable_type_tag' (2481856) panicked at crates/dualdesk-hidpp/src/event.rs:27:5:
```

### GREEN — hidpp: erros, classificação de resposta, eventos

`cargo test --offline -p dualdesk-hidpp` → exit 0

```
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — hidpp: ChangeHost 0x1814, fake e sessão

`cargo test --offline -p dualdesk-hidpp --test changehost` → exit 101

```
test already_on_target_sends_no_change_host ... FAILED
test builders_emit_exact_bytes_for_receiver_and_bluetooth ... FAILED
test channel_beyond_host_count_is_refused_before_fn1 ... FAILED
test departure_not_observed_is_still_only_a_request ... FAILED
test easy_switch_channel_is_one_based_and_host_index_zero_based ... FAILED
test feature_and_host_info_replies_are_validated ... FAILED
test missing_feature_is_unsupported ... FAILED
test receipt_json_has_stable_fields ... FAILED
test silent_device_times_out_without_further_writes ... FAILED
test unreachable_device_stops_after_first_request ... FAILED
test switch_sends_lookup_read_and_one_change_host_without_claiming_arrival ... FAILED
test unrelated_events_before_reply_are_skipped ... FAILED
```

### GREEN — hidpp: ChangeHost 0x1814, fake e sessão

`cargo test --offline -p dualdesk-hidpp` → exit 0

```
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — core: perfis e transição (test_modes + test_transaction)

`cargo test --offline -p dualdesk-core --test transaction` → exit 101

```
test full_verification_checks_other_fields_too ... FAILED
test hotplug_during_write_does_not_compensate_new_device ... FAILED
test incoherent_snapshot_or_float_input_refuses_before_write ... FAILED
test reject_unknown_snapshot_and_capabilities_even_on_noop ... FAILED
test second_screen_failure_reverts_first_and_ambiguous_write ... FAILED
test silent_write_not_success ... FAILED
test success_is_simulated_and_explicit_split_does_not_move_hid ... FAILED
test three_profiles_use_independent_inputs_and_external_layouts ... FAILED
test transition_result_json_matches_python_shape ... FAILED
thread 'full_verification_checks_other_fields_too' (2489418) panicked at crates/dualdesk-core/src/model.rs:102:9:
thread 'hotplug_during_write_does_not_compensate_new_device' (2489419) panicked at crates/dualdesk-core/src/model.rs:102:9:
thread 'incoherent_snapshot_or_float_input_refuses_before_write' (2489420) panicked at crates/dualdesk-core/src/model.rs:102:9:
```

### GREEN — core: perfis e transição (test_modes + test_transaction)

`cargo test --offline -p dualdesk-core --test transaction` → exit 0

```
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — core: ledger, lock e pending (test_store)

`cargo test --offline -p dualdesk-core --test store` → exit 101

```
test corrupt_or_incoherent_ledger_refused ... FAILED
test lock_crash_fence_and_verified_persistence ... FAILED
test untrusted_directory_refused ... FAILED
thread 'corrupt_or_incoherent_ledger_refused' (2492159) panicked at crates/dualdesk-core/src/ledger.rs:36:9:
thread 'lock_crash_fence_and_verified_persistence' (2492160) panicked at crates/dualdesk-core/src/ledger.rs:36:9:
thread 'untrusted_directory_refused' (2492161) panicked at crates/dualdesk-core/src/ledger.rs:36:9:
test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-core --test store`
```

### GREEN — core: ledger, lock e pending (test_store)

`cargo test --offline -p dualdesk-core --test store` → exit 0

```
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

### RED — core: chegada, mapa de canais, gate de vídeo (test_events)

`cargo test --offline -p dualdesk-core --test events` → exit 101

```
test channel_maps_are_independent_strict_and_unique ... FAILED
test arrival_without_proven_video_gate_fails_closed_and_keeps_ledger ... FAILED
test unknown_mismatched_unmapped_or_disabled_refused ... FAILED
test duplicate_sequence_rejected_even_in_new_window ... FAILED
test stale_before_window_and_new_revision_fail ... FAILED
test split_both_directions_never_calls_video ... FAILED
test totals_follow_only_explicitly_mapped_peer ... FAILED
thread 'channel_maps_are_independent_strict_and_unique' (2507331) panicked at crates/dualdesk-core/src/channels.rs:34:9:
thread 'arrival_without_proven_video_gate_fails_closed_and_keeps_ledger' (2507330) panicked at crates/dualdesk-core/src/events.rs:31:5:
thread 'unknown_mismatched_unmapped_or_disabled_refused' (2507336) panicked at crates/dualdesk-core/src/events.rs:31:5:
thread 'duplicate_sequence_rejected_even_in_new_window' (2507332) panicked at crates/dualdesk-core/src/events.rs:31:5:
thread 'stale_before_window_and_new_revision_fail' (2507334) panicked at crates/dualdesk-core/src/events.rs:31:5:
```

### GREEN — core: chegada, mapa de canais, gate de vídeo (test_events)

`cargo test --offline -p dualdesk-core --test events` → exit 0

```
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

### RED — core: borda — config, geometria, detector (test_edge 1:1)

`cargo test --offline -p dualdesk-core --test edge` → exit 101

```
test default_has_no_edge ... FAILED
test cursor_already_parked_at_edge_never_fires ... FAILED
test dwell_fires_on_each_side ... FAILED
test entry_from_interior_then_dwell_fires_once ... FAILED
test edge_on_outer_boundary ... FAILED
test full_profile_disables_edge ... FAILED
test geometry_per_side ... FAILED
test out_of_order_sample_resets ... FAILED
test latch_requires_interior_rearm_and_cooldown ... FAILED
test missing_duplicate_or_disabled_monitor_is_rejected ... FAILED
test outside_span_or_other_monitor_does_not_fire ... FAILED
test sample_gap_restarts_dwell ... FAILED
```

### GREEN — core: borda — config, geometria, detector (test_edge 1:1)

`cargo test --offline -p dualdesk-core --test edge` → exit 0

```
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — core: IPC Hyprland só leitura (test_hypr 1:1)

`cargo test --offline -p dualdesk-core --test hypr` → exit 101

```
test bad_replies_fail_closed ... FAILED
test only_read_only_json_queries_are_sent ... FAILED
test silent_compositor_times_out ... FAILED
test socket_path_validation ... FAILED
thread 'bad_replies_fail_closed' (2571249) panicked at crates/dualdesk-core/src/hypr.rs:42:9:
thread 'only_read_only_json_queries_are_sent' (2571250) panicked at crates/dualdesk-core/src/hypr.rs:42:9:
thread 'silent_compositor_times_out' (2571251) panicked at crates/dualdesk-core/src/hypr.rs:42:9:
thread 'socket_path_validation' (2571252) panicked at crates/dualdesk-core/src/hypr.rs:15:5:
test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-core --test hypr`
```

### GREEN — core: IPC Hyprland só leitura (test_hypr 1:1)

`cargo test --offline -p dualdesk-core --test hypr` → exit 0

```
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s
```

### RED — core: observação DDC/Quartz injetada (test_ddc, test_quartz)

`cargo test --offline -p dualdesk-core --test observe` → exit 101

```
test unique_external_and_stable_second_inventory_required ... FAILED
test exact_brief_vcp_and_only_targeted_get ... FAILED
test hotplug_invalidates_read_and_ambiguous_aux_refused ... FAILED
test duplicate_including_internal_never_runs_tool ... FAILED
thread 'unique_external_and_stable_second_inventory_required' (2576930) panicked at crates/dualdesk-core/src/observe.rs:41:5:
thread 'exact_brief_vcp_and_only_targeted_get' (2576928) panicked at crates/dualdesk-core/src/observe.rs:34:5:
thread 'hotplug_invalidates_read_and_ambiguous_aux_refused' (2576929) panicked at crates/dualdesk-core/src/observe.rs:34:5:
thread 'duplicate_including_internal_never_runs_tool' (2576927) panicked at crates/dualdesk-core/src/observe.rs:34:5:
test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-core --test observe`
```

### RED — core: wire/ssh (test_ssh, test_wire_roundtrip sem CLI)

`cargo test --offline -p dualdesk-core --test wire` → exit 101

```
test mismatched_receipts_not_accepted ... FAILED
test explicit_identity_pin_and_fixed_command ... FAILED
test real_openssh_parses_restricted_arguments_offline ... FAILED
thread 'mismatched_receipts_not_accepted' (2577044) panicked at crates/dualdesk-core/src/wire.rs:23:5:
thread 'explicit_identity_pin_and_fixed_command' (2577043) panicked at crates/dualdesk-core/src/wire.rs:19:5:
thread 'real_openssh_parses_restricted_arguments_offline' (2577045) panicked at crates/dualdesk-core/src/wire.rs:19:5:
test result: FAILED. 0 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-core --test wire`
```

### GREEN — core: observação DDC/Quartz injetada (test_ddc, test_quartz)

`cargo test --offline -p dualdesk-core --test observe` → exit 0

```
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### GREEN — core: wire/ssh (test_ssh, test_wire_roundtrip sem CLI)

`cargo test --offline -p dualdesk-core --test wire` → exit 0

```
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

### RED — cli: test_cli + test_rehearsal + roundtrip + paridade Python + borda->ChangeHost

`cargo test --offline -p dualdesk-cli` → exit 101

```
test coordinator_stdio_and_local_cli_share_single_ledger ... FAILED
test unconsented_probe_fails_before_hardware ... FAILED
test doctor_and_apply_never_write ... FAILED
test client_to_server_and_recovery_status ... FAILED
test mac_probe_needs_explicit_local_consent ... FAILED
test plan_is_default_and_writes_nothing ... FAILED
test two_faults_fence_persistent_state_and_do_not_claim_partial_success ... FAILED
thread 'coordinator_stdio_and_local_cli_share_single_ledger' (2580947) panicked at crates/dualdesk-cli/tests/cli.rs:36:61:
thread 'unconsented_probe_fails_before_hardware' (2580952) panicked at crates/dualdesk-cli/tests/cli.rs:36:61:
thread 'doctor_and_apply_never_write' (2580948) panicked at crates/dualdesk-cli/tests/cli.rs:36:61:
thread 'client_to_server_and_recovery_status' (2580946) panicked at crates/dualdesk-cli/tests/cli.rs:36:61:
thread 'mac_probe_needs_explicit_local_consent' (2580949) panicked at crates/dualdesk-cli/tests/cli.rs:36:61:
```

### GREEN — cli: test_cli + test_rehearsal + roundtrip + paridade Python + borda->ChangeHost

`cargo test --offline -p dualdesk-cli --no-fail-fast` → exit 0

```
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.80s
```

### RED — transport: descoberta sysfs somente leitura

`cargo test --offline -p dualdesk-transport --test discovery` → exit 101

```
test hid_id_parses_bus_vendor_product ... FAILED
test hidpp_descriptor_needs_vendor_page_and_report_10_or_11 ... FAILED
test only_plain_hidraw_names_are_accepted ... FAILED
test uevent_fields_are_extracted_and_unknown_keys_ignored ... FAILED
test missing_hidraw_class_is_an_error_not_an_empty_list ... FAILED
test interface_comes_from_phys_suffix ... FAILED
test oversized_uevent_is_cut_at_the_read_limit ... FAILED
test node_json_is_flat_and_stable ... FAILED
test list_finds_bolt_pairs_and_bluetooth_and_skips_others ... FAILED
test list_is_read_only_and_never_needs_dev ... FAILED
thread 'hid_id_parses_bus_vendor_product' (2687281) panicked at crates/dualdesk-transport/src/discovery.rs:75:5:
thread 'hidpp_descriptor_needs_vendor_page_and_report_10_or_11' (2687282) panicked at crates/dualdesk-transport/src/discovery.rs:93:5:
```

### GREEN — transport: descoberta sysfs somente leitura

`cargo test --offline -p dualdesk-transport --test discovery` → exit 0

```

```

### RED — transport: política de abertura, EACCES/EBUSY, errno

`cargo test --offline -p dualdesk-transport --test open` → exit 101

```
test approval_requires_an_explicit_absolute_path ... FAILED
test errno_maps_to_stable_open_categories ... FAILED
test errno_maps_to_stable_io_faults ... FAILED
test backend_list_is_the_read_only_discovery ... FAILED
test regular_file_is_not_a_char_device ... FAILED
test second_open_is_busy_until_the_first_handle_drops ... FAILED
test authorize_accepts_only_discovered_logitech_hidpp_nodes ... FAILED
test missing_node_is_not_found ... FAILED
test unapproved_node_is_refused_before_any_open ... FAILED
test eacces_is_permission_denied ... FAILED
thread 'approval_requires_an_explicit_absolute_path' (2692349) panicked at crates/dualdesk-transport/src/backend.rs:30:9:
thread 'errno_maps_to_stable_open_categories' (2692354) panicked at crates/dualdesk-transport/src/error.rs:34:5:
```

### GREEN — transport: política de abertura, EACCES/EBUSY, errno

`cargo test --offline -p dualdesk-transport --test open` → exit 0

```
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — transport: handle fd (socketpair/pty), prazos, desconexão

`cargo test --offline -p dualdesk-transport --test fd` → exit 101

```
test closed_peer_is_a_disconnect_on_read_and_write ... FAILED
test empty_report_is_refused_without_writing ... FAILED
test full_queue_returns_would_block_instead_of_blocking ... FAILED
test reports_keep_their_boundaries_both_ways ... FAILED
test silent_peer_times_out_within_the_deadline ... FAILED
test pty_hangup_behaves_like_hidraw_unplug ... FAILED
thread 'closed_peer_is_a_disconnect_on_read_and_write' (2697011) panicked at crates/dualdesk-transport/src/hidraw.rs:34:9:
thread 'empty_report_is_refused_without_writing' (2697012) panicked at crates/dualdesk-transport/src/hidraw.rs:30:9:
thread 'full_queue_returns_would_block_instead_of_blocking' (2697013) panicked at crates/dualdesk-transport/src/hidraw.rs:30:9:
thread 'reports_keep_their_boundaries_both_ways' (2697015) panicked at crates/dualdesk-transport/src/hidraw.rs:30:9:
thread 'silent_peer_times_out_within_the_deadline' (2697016) panicked at crates/dualdesk-transport/src/hidraw.rs:34:9:
thread 'pty_hangup_behaves_like_hidraw_unplug' (2697014) panicked at crates/dualdesk-transport/src/hidraw.rs:34:9:
```

### GREEN — transport: handle fd (socketpair/pty), prazos, desconexão

`cargo test --offline -p dualdesk-transport --test fd` → exit 0

```
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
```

### RED — transport: adaptador hidpp::Transport, no_reply, sw_id, queda

`cargo test --offline -p dualdesk-transport --test transport` → exit 101

```
test disconnect_on_the_change_host_write_is_a_transport_error ... FAILED
test device_vanishing_mid_session_is_closed_not_success ... FAILED
test dj_noise_is_dropped_and_counted_and_bounded ... FAILED
test non_hidpp_report_is_refused_before_any_write ... FAILED
test recv_never_waits_longer_than_the_cap ... FAILED
test foreign_sw_id_reply_is_ignored_and_flagged ... FAILED
test read_disconnect_maps_to_closed ... FAILED
test no_reply_after_change_host_is_still_only_a_request ... FAILED
test missing_reply_times_out_at_get_feature_with_one_frame ... FAILED
test switch_over_socketpair_sends_three_exact_frames_and_sees_departure ... FAILED
thread 'disconnect_on_the_change_host_write_is_a_transport_error' (2701716) panicked at crates/dualdesk-transport/src/transport.rs:46:9:
thread 'device_vanishing_mid_session_is_closed_not_success' (2701715) panicked at crates/dualdesk-transport/src/transport.rs:46:9:
```

### GREEN — transport: adaptador hidpp::Transport, no_reply, sw_id, queda

`cargo test --offline -p dualdesk-transport --test transport` → exit 0

```

```

### RED — transport: partes puras do macOS (IOReturn, classify, caminho iohid)

`cargo test --offline -p dualdesk-transport --test macos_pure` → exit 101

```
test classify_is_shared_by_linux_and_macos ... FAILED
test iohid_path_is_absolute_and_stable ... FAILED
test ioreturn_io_codes_map_to_stable_faults ... FAILED
test ioreturn_open_codes_map_to_stable_categories ... FAILED
thread 'classify_is_shared_by_linux_and_macos' (2706014) panicked at crates/dualdesk-transport/src/discovery.rs:192:5:
thread 'iohid_path_is_absolute_and_stable' (2706015) panicked at crates/dualdesk-transport/src/discovery.rs:198:5:
thread 'ioreturn_io_codes_map_to_stable_faults' (2706016) panicked at crates/dualdesk-transport/src/error.rs:81:5:
thread 'ioreturn_open_codes_map_to_stable_categories' (2706017) panicked at crates/dualdesk-transport/src/error.rs:75:5:
test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-transport --test macos_pure`
```

### GREEN — transport: partes puras do macOS (IOReturn, classify, caminho iohid)

`cargo test --offline -p dualdesk-transport --test macos_pure` → exit 0

```
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — cli: handoff --dry-run/--apply e hid-list

`cargo test --offline -p dualdesk-cli --test handoff_cli` → exit 101

```
test doctor_reports_transport_present_but_apply_blocked ... FAILED
test handoff_needs_exactly_one_mode_and_one_plan ... FAILED
test hid_list_reads_only_the_given_sysfs_tree ... FAILED
test dry_run_does_not_require_the_receiver_to_exist ... FAILED
test apply_is_blocked_by_the_physical_gate_with_exit_2 ... FAILED
test dry_run_prints_device_slot_channel_and_exact_frames_without_opening ... FAILED
thread 'doctor_reports_transport_present_but_apply_blocked' (2713563) panicked at crates/dualdesk-cli/tests/handoff_cli.rs:251:5:
thread 'handoff_needs_exactly_one_mode_and_one_plan' (2713566) panicked at crates/dualdesk-cli/tests/handoff_cli.rs:176:9:
thread 'hid_list_reads_only_the_given_sysfs_tree' (2713567) panicked at crates/dualdesk-cli/tests/handoff_cli.rs:231:5:
thread 'dry_run_does_not_require_the_receiver_to_exist' (2713564) panicked at crates/dualdesk-cli/tests/handoff_cli.rs:137:5:
thread 'apply_is_blocked_by_the_physical_gate_with_exit_2' (2713562) panicked at crates/dualdesk-cli/tests/handoff_cli.rs:157:9:
thread 'dry_run_prints_device_slot_channel_and_exact_frames_without_opening' (2713565) panicked at crates/dualdesk-cli/tests/handoff_cli.rs:79:5:
```

### GREEN — cli: handoff --dry-run/--apply e hid-list

`cargo test --offline -p dualdesk-cli --test handoff_cli` → exit 0

```
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
```

### RED — isolamento: varredura (mutação hidpp/core)

`cargo test --offline -p dualdesk-transport --test isolation` → exit 101

```
test hidpp_stays_a_pure_codec ... FAILED
test only_the_transport_crate_sources_touch_hid_devices ... FAILED
thread 'hidpp_stays_a_pure_codec' (2723444) panicked at crates/dualdesk-transport/tests/isolation.rs:104:13:
thread 'only_the_transport_crate_sources_touch_hid_devices' (2723446) panicked at crates/dualdesk-transport/tests/isolation.rs:80:5:
test result: FAILED. 2 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
error: test failed, to rerun pass `-p dualdesk-transport --test isolation`
```

### GREEN — isolamento: varredura (mutação revertida)

`cargo test --offline -p dualdesk-transport --test isolation` → exit 101

```
test only_the_transport_crate_sources_touch_hid_devices ... FAILED
thread 'only_the_transport_crate_sources_touch_hid_devices' (2723764) panicked at crates/dualdesk-transport/tests/isolation.rs:80:5:
test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
error: test failed, to rerun pass `-p dualdesk-transport --test isolation`
```

### GREEN — isolamento: varredura (mutação revertida)

`cargo test --offline -p dualdesk-transport --test isolation` → exit 0

```
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

### RED — cli: wayle indicator (classify, target, status, toggle)

`cargo test --offline -p dualdesk-cli --test wayle` → exit 101

```
test read_state_requires_exit_zero_and_json ... FAILED
test states ... FAILED
test status_json_has_exactly_alt_text_tooltip ... FAILED
test target_selection ... FAILED
test texts_and_tooltips_are_the_pt_br_ui_strings ... FAILED
test toggle_moves_to_the_other_host_and_refuses_when_unknown ... FAILED
thread 'read_state_requires_exit_zero_and_json' (66210) panicked at crates/dualdesk-cli/src/wayle.rs:35:5:
thread 'states' (66211) panicked at crates/dualdesk-cli/src/wayle.rs:26:5:
thread 'status_json_has_exactly_alt_text_tooltip' (66212) panicked at crates/dualdesk-cli/src/wayle.rs:40:5:
thread 'target_selection' (66213) panicked at crates/dualdesk-cli/src/wayle.rs:31:5:
thread 'texts_and_tooltips_are_the_pt_br_ui_strings' (66214) panicked at crates/dualdesk-cli/src/wayle.rs:26:5:
thread 'toggle_moves_to_the_other_host_and_refuses_when_unknown' (66215) panicked at crates/dualdesk-cli/src/wayle.rs:45:5:
```

### GREEN — cli: wayle indicator

`cargo test --offline -p dualdesk-cli --test wayle` → exit 0

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### RED — cli: probe-input/probe-layout hooks and read_tool runner

`cargo test --offline -p dualdesk-cli --test probes` → exit 101

```
test read_tool_accepts_only_clean_exit_zero_within_the_deadline ... FAILED
test read_tool_scrubs_the_environment ... FAILED
thread 'read_tool_accepts_only_clean_exit_zero_within_the_deadline' (77408) panicked at crates/dualdesk-cli/src/probe.rs:38:5:
thread 'read_tool_scrubs_the_environment' (77409) panicked at crates/dualdesk-cli/src/probe.rs:38:5:
test result: FAILED. 4 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p dualdesk-cli --test probes`
```

### GREEN — cli: probes and read_tool

`cargo test --offline -p dualdesk-cli --test probes` → exit 0

```
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
```
