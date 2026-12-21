#[test]
fn initialize_advertises_incremental_sync_save_and_utf16() {
    super::lifecycle::initialize_advertises_incremental_sync_save_and_utf16();
}

#[test]
fn initialize_chooses_utf8_when_the_client_offers_it() {
    super::lifecycle::initialize_chooses_utf8_when_the_client_offers_it();
}

#[test]
fn did_save_without_project_state_is_an_explicit_no_op() {
    super::lifecycle::did_save_without_project_state_is_an_explicit_no_op();
}

#[test]
fn shutdown_request_and_exit_notification_terminate_loop() {
    super::lifecycle::shutdown_request_and_exit_notification_terminate_loop();
}

#[test]
fn exit_before_shutdown_terminates_with_error() {
    super::lifecycle::exit_before_shutdown_terminates_with_error();
}

#[test]
fn valid_ui_config_changes_presentation_only() {
    super::lifecycle::valid_ui_config_changes_presentation_only();
}

#[test]
fn absent_platform_default_uses_defaults_without_warning() {
    super::lifecycle::absent_platform_default_uses_defaults_without_warning();
}

#[test]
fn did_close_removes_state_and_clears_diagnostics() {
    super::diagnostics::did_close_removes_state_and_clears_diagnostics();
}

#[test]
fn full_change_replaces_and_clears_diagnostics() {
    super::sync::full_change_replaces_and_clears_diagnostics();
}

#[test]
fn stale_versions_do_not_publish_or_overwrite_newer_text() {
    super::sync::stale_versions_do_not_publish_or_overwrite_newer_text();
}

#[test]
fn malformed_changes_are_ignored() {
    super::sync::malformed_changes_are_ignored();
}

#[test]
fn change_for_unopened_document_is_ignored() {
    super::sync::change_for_unopened_document_is_ignored();
}

#[test]
fn crlf_and_non_bmp_text_use_utf16_ranges() {
    super::position::crlf_and_non_bmp_text_use_utf16_ranges();
}

#[test]
fn indexed_edit_ranges_preserve_crlf_and_utf16_boundaries() {
    super::position::indexed_edit_ranges_preserve_crlf_and_utf16_boundaries();
}

#[test]
fn prose_diagnostics_are_opt_in_per_project() {
    super::prose::prose_diagnostics_are_opt_in_per_project();
}

#[test]
fn a_new_line_needs_translating_until_its_catalogue_has_it() {
    super::translation::a_new_line_needs_translating_until_its_catalogue_has_it();
}

#[test]
fn save_fallback_appears_and_clears_as_saves_move() {
    super::save_impact::save_fallback_appears_and_clears_as_saves_move();
}

#[test]
fn interrupted_analysis_is_repeated_whole() {
    super::save_impact::interrupted_analysis_is_repeated_whole();
}

#[test]
fn a_fallback_is_reported_once_however_many_scenes_share_the_block() {
    super::save_impact::a_fallback_is_reported_once_however_many_scenes_share_the_block();
}

#[test]
fn removed_block_is_reported_on_the_manifest() {
    super::save_impact::removed_block_is_reported_on_the_manifest();
}

#[test]
fn unavailable_baseline_is_logged() {
    super::save_impact::unavailable_baseline_is_logged();
}

#[test]
fn prose_diagnostics_cover_prose_only() {
    super::prose::prose_diagnostics_cover_prose_only();
}

#[test]
fn prose_quick_fixes_use_utf16_ranges_and_edit_prose_only() {
    super::prose::prose_quick_fixes_use_utf16_ranges_and_edit_prose_only();
}

#[test]
fn add_word_creates_a_missing_dictionary() {
    super::prose::add_word_creates_a_missing_dictionary();
}

#[test]
fn the_schema_s_speaker_names_are_not_flagged() {
    super::prose::the_schema_s_speaker_names_are_not_flagged();
}
