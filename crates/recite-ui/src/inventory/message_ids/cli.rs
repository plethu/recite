pub(super) const fn key(id: super::MsgId) -> Option<&'static str> {
    if let Some(key) = super::import_message_ids::key(id) {
        return Some(key);
    }
    if let Some(key) = super::watch_message_ids::key(id) {
        return Some(key);
    }
    if let Some(key) = super::save_message_ids::key(id) {
        return Some(key);
    }
    if let Some(key) = super::edit_message_ids::key(id) {
        return Some(key);
    }
    if let Some(key) = super::report_message_ids::key(id) {
        return Some(key);
    }
    if let Some(key) = super::script_message_ids::key(id) {
        return Some(key);
    }
    match id {
        super::MsgId::CliHelpAbout => Some("cli-help-about"),
        super::MsgId::CliHelpUsageHeading => Some("cli-help-usage-heading"),
        super::MsgId::CliHelpCommandsHeading => Some("cli-help-commands-heading"),
        super::MsgId::CliHelpArgumentsHeading => Some("cli-help-arguments-heading"),
        super::MsgId::CliHelpOptionsHeading => Some("cli-help-options-heading"),
        super::MsgId::CliHelpMachineOutputHeading => Some("cli-help-machine-output-heading"),
        super::MsgId::CliHelpCommandValidate => Some("cli-help-command-validate"),
        super::MsgId::CliHelpCommandCompile => Some("cli-help-command-compile"),
        super::MsgId::CliHelpCommandExtract => Some("cli-help-command-extract"),
        super::MsgId::CliHelpCommandProject => Some("cli-help-command-project"),
        super::MsgId::CliHelpCommandSchema => Some("cli-help-command-schema"),
        super::MsgId::CliHelpCommandProse => Some("cli-help-command-prose"),
        super::MsgId::CliHelpCommandProseCheck => Some("cli-help-command-prose-check"),
        super::MsgId::CliHelpArgProseFix => Some("cli-help-arg-prose-fix"),
        super::MsgId::CliHelpArgProseDryRun => Some("cli-help-arg-prose-dry-run"),
        super::MsgId::CliProseFixed => Some("cli-prose-fixed"),
        super::MsgId::CliProseWouldFix => Some("cli-prose-would-fix"),
        super::MsgId::CliHelpCommandFmt => Some("cli-help-command-fmt"),
        super::MsgId::CliHelpArgFmtCheck => Some("cli-help-arg-fmt-check"),
        super::MsgId::CliFmtFormatted => Some("cli-fmt-formatted"),
        super::MsgId::CliFmtWouldFormat => Some("cli-fmt-would-format"),
        super::MsgId::CliFmtSummary => Some("cli-fmt-summary"),
        super::MsgId::CliFmtUnformattedCheck => Some("cli-fmt-unformatted-check"),
        super::MsgId::CliFmtAlreadyFormatted => Some("cli-fmt-already-formatted"),
        super::MsgId::CliHelpArgOnly => Some("cli-help-arg-only"),
        super::MsgId::CliHelpArgCatalog => Some("cli-help-arg-catalog"),
        super::MsgId::CliHelpArgSince => Some("cli-help-arg-since"),
        super::MsgId::CliHelpArgAllowRemoved => Some("cli-help-arg-allow-removed"),
        super::MsgId::CliHelpCommandCatalog => Some("cli-help-command-catalog"),
        super::MsgId::CliHelpCommandCatalogStatus => Some("cli-help-command-catalog-status"),
        super::MsgId::CliHelpCommandCatalogRefresh => Some("cli-help-command-catalog-refresh"),
        super::MsgId::CliHelpArgCatalogInclude => Some("cli-help-arg-catalog-include"),
        super::MsgId::CliHelpArgCatalogCheck => Some("cli-help-arg-catalog-check"),
        super::MsgId::CliHelpArgCatalogFormat => Some("cli-help-arg-catalog-format"),
        super::MsgId::CliCatalogSummary => Some("cli-catalog-summary"),
        super::MsgId::CliCatalogNoLocale => Some("cli-catalog-no-locale"),
        super::MsgId::CliCatalogRefreshNeeded => Some("cli-catalog-refresh-needed"),
        super::MsgId::CliCatalogEntry => Some("cli-catalog-entry"),
        super::MsgId::CliCatalogStateMissing => Some("cli-catalog-state-missing"),
        super::MsgId::CliCatalogStateUntranslated => Some("cli-catalog-state-untranslated"),
        super::MsgId::CliCatalogStateNeedsReview => Some("cli-catalog-state-needs-review"),
        super::MsgId::CliCatalogStateSourceChanged => Some("cli-catalog-state-source-changed"),
        super::MsgId::CliCatalogRefreshed => Some("cli-catalog-refreshed"),
        super::MsgId::CliCatalogCurrent => Some("cli-catalog-current"),
        super::MsgId::CliHelpCommandRecording => Some("cli-help-command-recording"),
        super::MsgId::CliHelpCommandRecordingStatus => Some("cli-help-command-recording-status"),
        super::MsgId::CliHelpCommandRecordingExport => Some("cli-help-command-recording-export"),
        super::MsgId::CliHelpCommandRecordingImport => Some("cli-help-command-recording-import"),
        super::MsgId::CliHelpArgRecordingLocale => Some("cli-help-arg-recording-locale"),
        super::MsgId::CliHelpArgRecordingCheck => Some("cli-help-arg-recording-check"),
        super::MsgId::CliHelpArgRecordingBlock => Some("cli-help-arg-recording-block"),
        super::MsgId::CliHelpArgRecordingState => Some("cli-help-arg-recording-state"),
        super::MsgId::CliHelpArgRecordingHandoff => Some("cli-help-arg-recording-handoff"),
        super::MsgId::CliHelpArgRecordingFormat => Some("cli-help-arg-recording-format"),
        super::MsgId::CliHelpArgRecordingOutput => Some("cli-help-arg-recording-output"),
        super::MsgId::CliHelpArgRecordingFile => Some("cli-help-arg-recording-file"),
        super::MsgId::CliHelpArgRecordingApply => Some("cli-help-arg-recording-apply"),
        super::MsgId::CliRecordingSourceLanguage => Some("cli-recording-source-language"),
        super::MsgId::CliRecordingSummary => Some("cli-recording-summary"),
        super::MsgId::CliRecordingEntry => Some("cli-recording-entry"),
        super::MsgId::CliRecordingObsolete => Some("cli-recording-obsolete"),
        super::MsgId::CliRecordingStateToRecord => Some("cli-recording-state-to-record"),
        super::MsgId::CliRecordingStateStale => Some("cli-recording-state-stale"),
        super::MsgId::CliRecordingExportSelected => Some("cli-recording-export-selected"),
        super::MsgId::CliRecordingExportItem => Some("cli-recording-export-item"),
        super::MsgId::CliRecordingExportPreview => Some("cli-recording-export-preview"),
        super::MsgId::CliRecordingExportWritten => Some("cli-recording-export-written"),
        super::MsgId::CliRecordingImportRefused => Some("cli-recording-import-refused"),
        super::MsgId::CliRecordingReasonUnknownId => Some("cli-recording-reason-unknown-id"),
        super::MsgId::CliRecordingReasonWrongLocale => Some("cli-recording-reason-wrong-locale"),
        super::MsgId::CliRecordingReasonDuplicateTake => {
            Some("cli-recording-reason-duplicate-take")
        }
        super::MsgId::CliRecordingReasonNotReady => Some("cli-recording-reason-not-ready"),
        super::MsgId::CliRecordingReasonStale => Some("cli-recording-reason-stale"),
        super::MsgId::CliRecordingReasonMissingMedia => Some("cli-recording-reason-missing-media"),
        super::MsgId::CliRecordingImportSummary => Some("cli-recording-import-summary"),
        super::MsgId::CliRecordingImportPreview => Some("cli-recording-import-preview"),
        super::MsgId::CliRecordingImportApplied => Some("cli-recording-import-applied"),
        super::MsgId::CliHelpCommandProjectValidate => Some("cli-help-command-project-validate"),
        super::MsgId::CliHelpArgProjectFresh => Some("cli-help-arg-project-fresh"),
        super::MsgId::CliHelpCommandSchemaInspect => Some("cli-help-command-schema-inspect"),
        super::MsgId::CliHelpCommandSchemaExport => Some("cli-help-command-schema-export"),
        super::MsgId::CliHelpCommandSchemaBindings => Some("cli-help-command-schema-bindings"),
        super::MsgId::CliSchemaBindingsWritten => Some("cli-schema-bindings-written"),
        super::MsgId::CliSchemaBindingsCurrent => Some("cli-schema-bindings-current"),
        super::MsgId::CliErrorSchemaBindingsClash => Some("cli-error-schema-bindings-clash"),
        super::MsgId::CliErrorSchemaBindingsNoName => Some("cli-error-schema-bindings-no-name"),
        super::MsgId::CliErrorSchemaBindingsLetter => Some("cli-error-schema-bindings-letter"),
        super::MsgId::CliErrorSchemaBindingsArray => Some("cli-error-schema-bindings-array"),
        super::MsgId::CliErrorSchemaBindingsNamespace => {
            Some("cli-error-schema-bindings-namespace")
        }
        super::MsgId::CliErrorSchemaBindingsPath => Some("cli-error-schema-bindings-path"),
        super::MsgId::CliErrorSchemaBindingsNoSchema => Some("cli-error-schema-bindings-no-schema"),
        super::MsgId::CliErrorSchemaBindingsNoSettings => {
            Some("cli-error-schema-bindings-no-settings")
        }
        super::MsgId::CliHelpCommandExplain => Some("cli-help-command-explain"),
        super::MsgId::CliHelpCommandNew => Some("cli-help-command-new"),
        super::MsgId::CliHelpArgNewPath => Some("cli-help-arg-new-path"),
        super::MsgId::CliProjectCreated => Some("cli-project-created"),
        super::MsgId::CliProjectNext => Some("cli-project-next"),
        super::MsgId::CliHelpCommandWatch => Some("cli-help-command-watch"),
        super::MsgId::CliHelpCommandRun => Some("cli-help-command-run"),
        super::MsgId::CliHelpCommandTrace => Some("cli-help-command-trace"),
        super::MsgId::CliHelpCommandPlay => Some("cli-help-command-play"),
        super::MsgId::CliHelpCommandBench => Some("cli-help-command-bench"),
        super::MsgId::CliHelpArgPathsProject => Some("cli-help-arg-paths-project"),
        super::MsgId::CliHelpArgSchema => Some("cli-help-arg-schema"),
        super::MsgId::CliHelpArgSchemaProject => Some("cli-help-arg-schema-project"),
        super::MsgId::CliHelpArgSchemaInspection => Some("cli-help-arg-schema-inspection"),
        super::MsgId::CliHelpArgProjectRoot => Some("cli-help-arg-project-root"),
        super::MsgId::CliHelpArgDiagnosticCode => Some("cli-help-arg-diagnostic-code"),
        super::MsgId::CliHelpArgOutputCompile => Some("cli-help-arg-output-compile"),
        super::MsgId::CliHelpArgOutputExtract => Some("cli-help-arg-output-extract"),
        super::MsgId::CliHelpArgOutputSchema => Some("cli-help-arg-output-schema"),
        super::MsgId::CliHelpArgProducerKind => Some("cli-help-arg-producer-kind"),
        super::MsgId::CliHelpArgProducerId => Some("cli-help-arg-producer-id"),
        super::MsgId::CliHelpArgAssetRun => Some("cli-help-arg-asset-run"),
        super::MsgId::CliHelpArgAssetPlay => Some("cli-help-arg-asset-play"),
        super::MsgId::CliHelpArgScene => Some("cli-help-arg-scene"),
        super::MsgId::CliHelpArgPlayRecord => Some("cli-help-arg-play-record"),
        super::MsgId::CliHelpArgBlock => Some("cli-help-arg-block"),
        super::MsgId::CliHelpArgBlockProject => Some("cli-help-arg-block-project"),
        super::MsgId::CliHelpArgFixture => Some("cli-help-arg-fixture"),
        super::MsgId::CliHelpArgMetrics => Some("cli-help-arg-metrics"),
        super::MsgId::CliHelpArgUi => Some("cli-help-arg-ui"),
        super::MsgId::CliHelpArgKeymap => Some("cli-help-arg-keymap"),
        super::MsgId::CliHelpArgDialogueLocale => Some("cli-help-arg-dialogue-locale"),
        super::MsgId::CliHelpArgDialogueCatalog => Some("cli-help-arg-dialogue-catalog"),
        super::MsgId::CliHelpArgBenchTarget => Some("cli-help-arg-bench-target"),
        super::MsgId::CliHelpArgBenchScale => Some("cli-help-arg-bench-scale"),
        super::MsgId::CliHelpArgBenchGroup => Some("cli-help-arg-bench-group"),
        super::MsgId::CliHelpArgBenchFormat => Some("cli-help-arg-bench-format"),
        super::MsgId::CliHelpArgBenchOutput => Some("cli-help-arg-bench-output"),
        super::MsgId::CliHelpArgBenchBaseline => Some("cli-help-arg-bench-baseline"),
        super::MsgId::CliHelpArgBenchSamples => Some("cli-help-arg-bench-samples"),
        super::MsgId::CliHelpCommandCompletions => Some("cli-help-command-completions"),
        super::MsgId::CliHelpArgCompletionsShell => Some("cli-help-arg-completions-shell"),
        super::MsgId::ExplainCode => Some("explain-code"),
        super::MsgId::ExplainCategory => Some("explain-category"),
        super::MsgId::ExplainMeaning => Some("explain-meaning"),
        super::MsgId::ExplainCommonCauses => Some("explain-common-causes"),
        super::MsgId::ExplainHowToFix => Some("explain-how-to-fix"),
        super::MsgId::ExplainListItem => Some("explain-list-item"),
        super::MsgId::CliHelpCommandSchemaCheck => Some("cli-help-command-schema-check"),
        super::MsgId::CliHelpArgSchemaFreshRoot => Some("cli-help-arg-schema-fresh-root"),
        super::MsgId::CliHelpGroupAuthoring => Some("cli-help-group-authoring"),
        super::MsgId::CliHelpGroupBuilding => Some("cli-help-group-building"),
        super::MsgId::CliHelpGroupLocalisation => Some("cli-help-group-localisation"),
        super::MsgId::CliHelpGroupRunning => Some("cli-help-group-running"),
        super::MsgId::CliHelpGroupScripts => Some("cli-help-group-scripts"),
        super::MsgId::CliHelpGroupHelp => Some("cli-help-group-help"),
        super::MsgId::CliSuccessOk => Some("cli-success-ok"),
        super::MsgId::CliNoteLabel => Some("cli-note-label"),
        super::MsgId::CliSuccessFiles => Some("cli-success-files"),
        super::MsgId::CliSuccessProject => Some("cli-success-project"),
        super::MsgId::CliSuccessCompiled => Some("cli-success-compiled"),
        super::MsgId::CliSuccessExtracted => Some("cli-success-extracted"),
        super::MsgId::CliDiagnosticErrors => Some("cli-diagnostic-errors"),
        super::MsgId::CliDiagnosticWarnings => Some("cli-diagnostic-warnings"),
        super::MsgId::CliDiagnosticNotes => Some("cli-diagnostic-notes"),
        super::MsgId::CliDiagnosticSummary => Some("cli-diagnostic-summary"),
        super::MsgId::WatchEventError => Some("watch-event-error"),
        super::MsgId::CliHelpArgHelp => Some("cli-help-arg-help"),
        super::MsgId::CliHelpArgVersion => Some("cli-help-arg-version"),
        super::MsgId::PlayTuiStarting => Some("play-tui-starting"),
        super::MsgId::PlayStart => Some("play-start"),
        super::MsgId::PlayChoicePrompt => Some("play-choice-prompt"),
        super::MsgId::PlayConditionPrompt => Some("play-condition-prompt"),
        super::MsgId::PlayEnumConditionPrompt => Some("play-enum-condition-prompt"),
        super::MsgId::PlayEnumConditionOpenPrompt => Some("play-enum-condition-open-prompt"),
        super::MsgId::PlayEnumConditionVariantsPrompt => {
            Some("play-enum-condition-variants-prompt")
        }
        super::MsgId::PlayAckPrompt => Some("play-ack-prompt"),
        super::MsgId::PlayChoiceUnavailable => Some("play-choice-unavailable"),
        super::MsgId::PlayChoiceUnavailableReason => Some("play-choice-unavailable-reason"),
        super::MsgId::PlayInvalidInput => Some("play-invalid-input"),
        super::MsgId::PlayErrorEnterYOrN => Some("play-error-enter-y-or-n"),
        super::MsgId::PlayErrorEnterEnumVariant => Some("play-error-enter-enum-variant"),
        super::MsgId::PlayErrorUnhandledEnumVariant => Some("play-error-unhandled-enum-variant"),
        super::MsgId::PlayRestartPrompt => Some("play-restart-prompt"),
        super::MsgId::PlayErrorRestartAnswer => Some("play-error-restart-answer"),
        super::MsgId::PlayErrorPressEnterOrAck => Some("play-error-press-enter-or-ack"),
        super::MsgId::PlayErrorEmptyChoice => Some("play-error-empty-choice"),
        super::MsgId::PlayErrorChoiceIndexOutOfRange => {
            Some("play-error-choice-index-out-of-range")
        }
        super::MsgId::PlayErrorChoiceIdInvalid => Some("play-error-choice-id-invalid"),
        super::MsgId::PlayErrorChoiceIdUnavailable => Some("play-error-choice-id-unavailable"),
        super::MsgId::PlayErrorChoiceUnavailable => Some("play-error-choice-unavailable"),
        super::MsgId::PlayErrorChoiceUnavailableReason => {
            Some("play-error-choice-unavailable-reason")
        }
        super::MsgId::PlayRecorded => Some("play-recorded"),
        super::MsgId::PlayRecordUnfinished => Some("play-record-unfinished"),
        super::MsgId::RunEffect => Some("run-effect"),
        super::MsgId::RunLabelEffect => Some("run-label-effect"),
        super::MsgId::RunLabelCondition => Some("run-label-condition"),
        super::MsgId::RunLabelChoose => Some("run-label-choose"),
        super::MsgId::RunLabelEnd => Some("run-label-end"),
        super::MsgId::RunLabelDeferred => Some("run-label-deferred"),
        super::MsgId::RunEndText => Some("run-end-text"),
        super::MsgId::RunChoiceUnavailable => Some("run-choice-unavailable"),
        super::MsgId::RunEffectAcknowledged => Some("run-effect-acknowledged"),
        super::MsgId::RunEffectMode => Some("run-effect-mode"),
        super::MsgId::CliErrorPlayEof => Some("cli-error-play-eof"),
        super::MsgId::CliErrorPlayInvalidInput => Some("cli-error-play-invalid-input"),
        super::MsgId::CliErrorPlayInterrupted => Some("cli-error-play-interrupted"),
        super::MsgId::CliErrorPlayTuiRequiresTerminal => {
            Some("cli-error-play-tui-requires-terminal")
        }
        super::MsgId::CliErrorUiConfigRead => Some("cli-error-ui-config-read"),
        super::MsgId::CliErrorUiConfigToml => Some("cli-error-ui-config-toml"),
        super::MsgId::CliErrorUiLocaleInvalid => Some("cli-error-ui-locale-invalid"),
        super::MsgId::CliErrorDialogueCatalogConflict => {
            Some("cli-error-dialogue-catalog-conflict")
        }
        super::MsgId::CliErrorDialogueCatalogPluralFormsConflict => {
            Some("cli-error-dialogue-catalog-plural-forms-conflict")
        }
        super::MsgId::CliErrorDialogueCatalogMalformed => {
            Some("cli-error-dialogue-catalog-malformed")
        }
        super::MsgId::CliErrorDialogueCatalogMissingLocale => {
            Some("cli-error-dialogue-catalog-missing-locale")
        }
        super::MsgId::CliErrorDialogueCatalogSpecInvalid => {
            Some("cli-error-dialogue-catalog-spec-invalid")
        }
        super::MsgId::CliErrorDialogueLocaleInvalid => Some("cli-error-dialogue-locale-invalid"),
        super::MsgId::CliErrorGeneric => Some("cli-error-generic"),
        super::MsgId::CliErrorDiagnosticRendering => Some("cli-error-diagnostic-rendering"),
        super::MsgId::CliErrorDiagnosticCodeMalformed => {
            Some("cli-error-diagnostic-code-malformed")
        }
        super::MsgId::CliErrorDiagnosticCodeUnknown => Some("cli-error-diagnostic-code-unknown"),
        super::MsgId::CliErrorUiCatalog => Some("cli-error-ui-catalog"),
        super::MsgId::CliErrorBench => Some("cli-error-bench"),
        super::MsgId::CliErrorBenchmark => Some("cli-error-benchmark"),
        super::MsgId::CliErrorDialogueCatalogReasonExpectedDirective => {
            Some("cli-error-dialogue-catalog-reason-expected-directive")
        }
        super::MsgId::CliErrorDialogueCatalogReasonExpectedQuotedString => {
            Some("cli-error-dialogue-catalog-reason-expected-quoted-string")
        }
        super::MsgId::CliErrorDialogueCatalogReasonMissingContext => {
            Some("cli-error-dialogue-catalog-reason-missing-context")
        }
        super::MsgId::CliErrorDialogueCatalogReasonMissingId => {
            Some("cli-error-dialogue-catalog-reason-missing-id")
        }
        super::MsgId::CliErrorDialogueCatalogReasonMissingTranslation => {
            Some("cli-error-dialogue-catalog-reason-missing-translation")
        }
        super::MsgId::CliErrorDialogueCatalogReasonInvalidHeader => {
            Some("cli-error-dialogue-catalog-reason-invalid-header")
        }
        super::MsgId::CliErrorDialogueCatalogReasonInvalidPluralRule => {
            Some("cli-error-dialogue-catalog-reason-invalid-plural-rule")
        }
        super::MsgId::CliErrorDialogueCatalogReasonInvalidStableId => {
            Some("cli-error-dialogue-catalog-reason-invalid-stable-id")
        }
        super::MsgId::CliErrorDialogueCatalogReasonDuplicateField => {
            Some("cli-error-dialogue-catalog-reason-duplicate-field")
        }
        super::MsgId::CliErrorDialogueCatalogReasonDuplicateEntry => {
            Some("cli-error-dialogue-catalog-reason-duplicate-entry")
        }
        super::MsgId::CliErrorDialogueCatalogReasonInvalidFieldOrder => {
            Some("cli-error-dialogue-catalog-reason-invalid-field-order")
        }
        super::MsgId::CliErrorDialogueCatalogReasonPlaceholderMismatch => {
            Some("cli-error-dialogue-catalog-reason-placeholder-mismatch")
        }
        super::MsgId::CliErrorDialogueCatalogReasonPluralEntriesUnsupported => {
            Some("cli-error-dialogue-catalog-reason-plural-entries-unsupported")
        }
        super::MsgId::CliErrorDialogueCatalogReasonQuotedContinuationWithoutField => {
            Some("cli-error-dialogue-catalog-reason-quoted-continuation-without-field")
        }
        super::MsgId::CliErrorDialogueCatalogReasonUnexpectedTextAfterQuotedString => {
            Some("cli-error-dialogue-catalog-reason-unexpected-text-after-quoted-string")
        }
        super::MsgId::CliErrorDialogueCatalogReasonUnterminatedQuotedString => {
            Some("cli-error-dialogue-catalog-reason-unterminated-quoted-string")
        }
        super::MsgId::CliErrorDialogueCatalogReasonUnsupportedEscape => {
            Some("cli-error-dialogue-catalog-reason-unsupported-escape")
        }
        super::MsgId::CliErrorDecodeAsset => Some("cli-error-decode-asset"),
        super::MsgId::CliErrorAssetMetadata => Some("cli-error-asset-metadata"),
        super::MsgId::CliErrorAssetNotFile => Some("cli-error-asset-not-file"),
        super::MsgId::CliErrorMalformedCompiledAsset => Some("cli-error-malformed-compiled-asset"),
        super::MsgId::CliErrorDiagnostics => Some("cli-error-diagnostics"),
        super::MsgId::CliErrorFixtureChoiceIndex => Some("cli-error-fixture-choice-index"),
        super::MsgId::CliErrorFixtureChoiceNotInPrompt => {
            Some("cli-error-fixture-choice-not-in-prompt")
        }
        super::MsgId::CliErrorAmbiguousFixtureChoice => Some("cli-error-ambiguous-fixture-choice"),
        super::MsgId::CliErrorFixtureToml => Some("cli-error-fixture-toml"),
        super::MsgId::CliErrorMissingPath => Some("cli-error-missing-path"),
        super::MsgId::CliErrorCatalogMalformed => Some("cli-error-catalog-malformed"),
        super::MsgId::CliErrorCatalogRefresh => Some("cli-error-catalog-refresh"),
        super::MsgId::CliErrorCatalogChanged => Some("cli-error-catalog-changed"),
        super::MsgId::CliErrorCoverageRequirements => Some("cli-error-coverage-requirements"),
        super::MsgId::CliErrorCatalogLocale => Some("cli-error-catalog-locale"),
        super::MsgId::CliErrorRecordingSidecar => Some("cli-error-recording-sidecar"),
        super::MsgId::CliErrorRecordingHandoff => Some("cli-error-recording-handoff"),
        super::MsgId::CliErrorMissingFixtureChoice => Some("cli-error-missing-fixture-choice"),
        super::MsgId::CliErrorFixtureConditionValuesUsedUp => {
            Some("cli-error-fixture-condition-values-used-up")
        }
        super::MsgId::CliErrorFixtureChoicesUsedUp => Some("cli-error-fixture-choices-used-up"),
        super::MsgId::CliFixtureReplyNotOffered => Some("cli-fixture-reply-not-offered"),
        super::MsgId::CliFixtureReplyUnknown => Some("cli-fixture-reply-unknown"),
        super::MsgId::CliFixtureReplyUnavailable => Some("cli-fixture-reply-unavailable"),
        super::MsgId::CliFixtureRepliesEnded => Some("cli-fixture-replies-ended"),
        super::MsgId::CliFixtureRepliesUsedUp => Some("cli-fixture-replies-used-up"),
        super::MsgId::CliFixtureRepliesLeftOver => Some("cli-fixture-replies-left-over"),
        super::MsgId::CliFixtureRepliesDropped => Some("cli-fixture-replies-dropped"),
        super::MsgId::CliFixtureRecordHint => Some("cli-fixture-record-hint"),
        super::MsgId::CliErrorNoInputs => Some("cli-error-no-inputs"),
        super::MsgId::CliErrorNoInputsOutsideProject => Some("cli-error-no-inputs-outside-project"),
        super::MsgId::CliErrorFormatUnsafe => Some("cli-error-format-unsafe"),
        super::MsgId::CliErrorSchemaRequired => Some("cli-error-schema-required"),
        super::MsgId::CliErrorBlockRequired => Some("cli-error-block-required"),
        super::MsgId::CliErrorOutputRequired => Some("cli-error-output-required"),
        super::MsgId::CliErrorStructuredOutputRequired => {
            Some("cli-error-structured-output-required")
        }
        super::MsgId::CliErrorFixturesRequired => Some("cli-error-fixtures-required"),
        super::MsgId::CliErrorAssetRequired => Some("cli-error-asset-required"),
        super::MsgId::CliErrorSceneAmbiguous => Some("cli-error-scene-ambiguous"),
        super::MsgId::CliErrorFixtureAmbiguous => Some("cli-error-fixture-ambiguous"),
        super::MsgId::CliErrorCoverageSceneRequired => Some("cli-error-coverage-scene-required"),
        super::MsgId::CliErrorCoverageFixturesRequired => {
            Some("cli-error-coverage-fixtures-required")
        }
        super::MsgId::CliErrorCoverageFixturePattern => Some("cli-error-coverage-fixture-pattern"),
        super::MsgId::CliErrorBlockUnused => Some("cli-error-block-unused"),
        super::MsgId::CliErrorBlockAmbiguous => Some("cli-error-block-ambiguous"),
        super::MsgId::CliErrorSceneUnknown => Some("cli-error-scene-unknown"),
        super::MsgId::CliErrorFixtureSceneUnknown => Some("cli-error-fixture-scene-unknown"),
        super::MsgId::CliErrorRecordOtherScene => Some("cli-error-record-other-scene"),
        super::MsgId::CliErrorNoScenes => Some("cli-error-no-scenes"),
        super::MsgId::CliErrorPlaySource => Some("cli-error-play-source"),
        super::MsgId::CliErrorSceneNeedsProject => Some("cli-error-scene-needs-project"),
        super::MsgId::CliErrorSchemaFreshPair => Some("cli-error-schema-fresh-pair"),
        super::MsgId::CliErrorSchemaFreshNoSchema => Some("cli-error-schema-fresh-no-schema"),
        super::MsgId::CliErrorSchemaFreshNoProducer => Some("cli-error-schema-fresh-no-producer"),
        super::MsgId::CliErrorSchemaProducer => Some("cli-error-schema-producer"),
        super::MsgId::CliWarningSchemaDiffers => Some("cli-warning-schema-differs"),
        super::MsgId::CliWarningFixtureSceneUnnamed => Some("cli-warning-fixture-scene-unnamed"),
        super::MsgId::CliWarningFixtureChoicesKeyed => Some("cli-warning-fixture-choices-keyed"),
        super::MsgId::CliErrorOutputOverwritesInput => Some("cli-error-output-overwrites-input"),
        super::MsgId::CliErrorBlockingEffect => Some("cli-error-blocking-effect"),
        super::MsgId::CliErrorBenchJson => Some("cli-error-bench-json"),
        super::MsgId::CliErrorTraceJson => Some("cli-error-trace-json"),
        super::MsgId::CliErrorSchemaInspectionJson => Some("cli-error-schema-inspection-json"),
        super::MsgId::CliErrorSchemaInspectionUnsupportedFormat => {
            Some("cli-error-schema-inspection-unsupported-format")
        }
        super::MsgId::CliErrorSchemaInspectionMalformed => {
            Some("cli-error-schema-inspection-malformed")
        }
        super::MsgId::CliErrorSchemaInspectionInvalidSummary => {
            Some("cli-error-schema-inspection-invalid-summary")
        }
        super::MsgId::CliErrorUnknownPrompt => Some("cli-error-unknown-prompt"),
        super::MsgId::CliErrorRead => Some("cli-error-read"),
        super::MsgId::CliErrorReadDir => Some("cli-error-read-dir"),
        super::MsgId::CliErrorWrite => Some("cli-error-write"),
        super::MsgId::CliErrorWriteUnrestored => Some("cli-error-write-unrestored"),
        super::MsgId::CliErrorWatch => Some("cli-error-watch"),
        _ => None,
    }
}
