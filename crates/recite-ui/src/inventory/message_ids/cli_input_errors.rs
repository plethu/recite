macro_rules! cli_input_errors {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Cli] {
                CliErrorNoInputs => "cli-error-no-inputs",
                CliErrorNoInputsOutsideProject => "cli-error-no-inputs-outside-project",
                CliErrorFormatUnsafe => "cli-error-format-unsafe",
                CliErrorSchemaRequired => "cli-error-schema-required",
                CliErrorBlockRequired => "cli-error-block-required",
                CliErrorOutputRequired => "cli-error-output-required",
                CliErrorStructuredOutputRequired => "cli-error-structured-output-required",
                CliErrorFixturesRequired => "cli-error-fixtures-required",
                CliErrorAssetRequired => "cli-error-asset-required",
                CliErrorSceneAmbiguous => "cli-error-scene-ambiguous",
                CliErrorFixtureAmbiguous => "cli-error-fixture-ambiguous",
                CliErrorCoverageSceneRequired => "cli-error-coverage-scene-required",
                CliErrorCoverageFixturesRequired => "cli-error-coverage-fixtures-required",
                CliErrorCoverageFixturePattern => "cli-error-coverage-fixture-pattern",
                CliHelpArgCoverageAsset => "cli-help-arg-coverage-asset",
                CliErrorBlockUnused => "cli-error-block-unused",
                CliErrorBlockAmbiguous => "cli-error-block-ambiguous",
                CliErrorSceneUnknown => "cli-error-scene-unknown",
                CliErrorFixtureSceneUnknown => "cli-error-fixture-scene-unknown",
                CliErrorRecordOtherScene => "cli-error-record-other-scene",
                CliErrorNoScenes => "cli-error-no-scenes",
                CliErrorPlaySource => "cli-error-play-source",
                CliErrorSceneNeedsProject => "cli-error-scene-needs-project",
                CliErrorSchemaFreshPair => "cli-error-schema-fresh-pair",
                CliErrorSchemaFreshNoSchema => "cli-error-schema-fresh-no-schema",
                CliErrorSchemaFreshNoProducer => "cli-error-schema-fresh-no-producer",
                CliErrorSchemaProducer => "cli-error-schema-producer",
                CliWarningSchemaDiffers => "cli-warning-schema-differs",
                CliWarningFixtureSceneUnnamed => "cli-warning-fixture-scene-unnamed",
                CliWarningFixtureChoicesKeyed => "cli-warning-fixture-choices-keyed",
                CliErrorOutputOverwritesInput => "cli-error-output-overwrites-input",
                CliErrorBlockingEffect => "cli-error-blocking-effect",
                CliErrorBenchJson => "cli-error-bench-json",
                CliErrorTraceJson => "cli-error-trace-json",
                CliErrorSchemaInspectionJson => "cli-error-schema-inspection-json",
                CliErrorSchemaInspectionUnsupportedFormat => "cli-error-schema-inspection-unsupported-format",
                CliErrorSchemaInspectionMalformed => "cli-error-schema-inspection-malformed",
                CliErrorSchemaInspectionInvalidSummary => "cli-error-schema-inspection-invalid-summary",
                CliErrorUnknownPrompt => "cli-error-unknown-prompt",
                CliErrorRead => "cli-error-read",
                CliErrorReadDir => "cli-error-read-dir",
                CliErrorWrite => "cli-error-write",
                CliErrorWriteUnrestored => "cli-error-write-unrestored",
                CliErrorWatch => "cli-error-watch",
            }
        }
    };
}

pub(super) use cli_input_errors;
