macro_rules! cli_errors {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Cli] {
                CliErrorPlayEof => "cli-error-play-eof",
                CliErrorPlayInvalidInput => "cli-error-play-invalid-input",
                CliErrorPlayInterrupted => "cli-error-play-interrupted",
                CliErrorPlayTuiRequiresTerminal => "cli-error-play-tui-requires-terminal",
                CliErrorUiConfigRead => "cli-error-ui-config-read",
                CliErrorUiConfigToml => "cli-error-ui-config-toml",
                CliErrorUiLocaleInvalid => "cli-error-ui-locale-invalid",
                CliErrorDialogueCatalogConflict => "cli-error-dialogue-catalog-conflict",
                CliErrorDialogueCatalogPluralFormsConflict => "cli-error-dialogue-catalog-plural-forms-conflict",
                CliErrorDialogueCatalogMalformed => "cli-error-dialogue-catalog-malformed",
                CliErrorDialogueCatalogMissingLocale => "cli-error-dialogue-catalog-missing-locale",
                CliErrorDialogueCatalogSpecInvalid => "cli-error-dialogue-catalog-spec-invalid",
                CliErrorDialogueLocaleInvalid => "cli-error-dialogue-locale-invalid",
                CliErrorGeneric => "cli-error-generic",
                CliErrorDiagnosticRendering => "cli-error-diagnostic-rendering",
                CliErrorDiagnosticCodeMalformed => "cli-error-diagnostic-code-malformed",
                CliErrorDiagnosticCodeUnknown => "cli-error-diagnostic-code-unknown",
                CliErrorUiCatalog => "cli-error-ui-catalog",
                CliErrorBench => "cli-error-bench",
                CliErrorBenchmark => "cli-error-benchmark",
                CliErrorDialogueCatalogReasonExpectedDirective => "cli-error-dialogue-catalog-reason-expected-directive",
                CliErrorDialogueCatalogReasonExpectedQuotedString => "cli-error-dialogue-catalog-reason-expected-quoted-string",
                CliErrorDialogueCatalogReasonMissingContext => "cli-error-dialogue-catalog-reason-missing-context",
                CliErrorDialogueCatalogReasonMissingId => "cli-error-dialogue-catalog-reason-missing-id",
                CliErrorDialogueCatalogReasonMissingTranslation => "cli-error-dialogue-catalog-reason-missing-translation",
                CliErrorDialogueCatalogReasonInvalidHeader => "cli-error-dialogue-catalog-reason-invalid-header",
                CliErrorDialogueCatalogReasonInvalidPluralRule => "cli-error-dialogue-catalog-reason-invalid-plural-rule",
                CliErrorDialogueCatalogReasonInvalidStableId => "cli-error-dialogue-catalog-reason-invalid-stable-id",
                CliErrorDialogueCatalogReasonDuplicateField => "cli-error-dialogue-catalog-reason-duplicate-field",
                CliErrorDialogueCatalogReasonDuplicateEntry => "cli-error-dialogue-catalog-reason-duplicate-entry",
                CliErrorDialogueCatalogReasonInvalidFieldOrder => "cli-error-dialogue-catalog-reason-invalid-field-order",
                CliErrorDialogueCatalogReasonPlaceholderMismatch => "cli-error-dialogue-catalog-reason-placeholder-mismatch",
                CliErrorDialogueCatalogReasonPluralEntriesUnsupported => "cli-error-dialogue-catalog-reason-plural-entries-unsupported",
                CliErrorDialogueCatalogReasonQuotedContinuationWithoutField => "cli-error-dialogue-catalog-reason-quoted-continuation-without-field",
                CliErrorDialogueCatalogReasonUnexpectedTextAfterQuotedString => "cli-error-dialogue-catalog-reason-unexpected-text-after-quoted-string",
                CliErrorDialogueCatalogReasonUnterminatedQuotedString => "cli-error-dialogue-catalog-reason-unterminated-quoted-string",
                CliErrorDialogueCatalogReasonUnsupportedEscape => "cli-error-dialogue-catalog-reason-unsupported-escape",
                CliErrorDecodeAsset => "cli-error-decode-asset",
                CliErrorAssetMetadata => "cli-error-asset-metadata",
                CliErrorAssetNotFile => "cli-error-asset-not-file",
                CliErrorMalformedCompiledAsset => "cli-error-malformed-compiled-asset",
                CliErrorDiagnostics => "cli-error-diagnostics",
                CliErrorFixtureChoiceIndex => "cli-error-fixture-choice-index",
                CliErrorFixtureChoiceNotInPrompt => "cli-error-fixture-choice-not-in-prompt",
                CliErrorAmbiguousFixtureChoice => "cli-error-ambiguous-fixture-choice",
                CliErrorFixtureToml => "cli-error-fixture-toml",
                CliErrorMissingPath => "cli-error-missing-path",
            }
        }
    };
}

pub(super) use cli_errors;
