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
