macro_rules! cli_recording {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Cli] {
                CliHelpCommandRecording => "cli-help-command-recording",
                CliHelpCommandRecordingStatus => "cli-help-command-recording-status",
                CliHelpCommandRecordingExport => "cli-help-command-recording-export",
                CliHelpCommandRecordingImport => "cli-help-command-recording-import",
                CliHelpArgRecordingLocale => "cli-help-arg-recording-locale",
                CliHelpArgRecordingCheck => "cli-help-arg-recording-check",
                CliHelpArgRecordingBlock => "cli-help-arg-recording-block",
                CliHelpArgRecordingState => "cli-help-arg-recording-state",
                CliHelpArgRecordingHandoff => "cli-help-arg-recording-handoff",
                CliHelpArgRecordingFormat => "cli-help-arg-recording-format",
                CliHelpArgRecordingOutput => "cli-help-arg-recording-output",
                CliHelpArgRecordingFile => "cli-help-arg-recording-file",
                CliHelpArgRecordingApply => "cli-help-arg-recording-apply",
                CliRecordingSourceLanguage => "cli-recording-source-language",
                CliRecordingSummary => "cli-recording-summary",
                CliRecordingEntry => "cli-recording-entry",
                CliRecordingObsolete => "cli-recording-obsolete",
                CliRecordingStateToRecord => "cli-recording-state-to-record",
                CliRecordingStateStale => "cli-recording-state-stale",
                CliRecordingExportSelected => "cli-recording-export-selected",
                CliRecordingExportItem => "cli-recording-export-item",
                CliRecordingExportPreview => "cli-recording-export-preview",
                CliRecordingExportWritten => "cli-recording-export-written",
                CliRecordingImportRefused => "cli-recording-import-refused",
                CliRecordingReasonUnknownId => "cli-recording-reason-unknown-id",
                CliRecordingReasonWrongLocale => "cli-recording-reason-wrong-locale",
                CliRecordingReasonDuplicateTake => "cli-recording-reason-duplicate-take",
                CliRecordingReasonNotReady => "cli-recording-reason-not-ready",
                CliRecordingReasonStale => "cli-recording-reason-stale",
                CliRecordingReasonMissingMedia => "cli-recording-reason-missing-media",
                CliRecordingImportSummary => "cli-recording-import-summary",
                CliRecordingImportPreview => "cli-recording-import-preview",
                CliRecordingImportApplied => "cli-recording-import-applied",
            }
        }
    };
}

pub(super) use cli_recording;
