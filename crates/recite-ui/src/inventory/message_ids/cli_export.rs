macro_rules! cli_export {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Cli] {
                CliHelpCommandExport => "cli-help-command-export",
                CliHelpArgExportTo => "cli-help-arg-export-to",
                CliExportGuideTarget => "cli-export-guide-target",
                CliErrorExportTarget => "cli-error-export-target",
                CliHelpArgExportFormat => "cli-help-arg-export-format",
                CliHelpArgExportOutput => "cli-help-arg-export-output",
                CliHelpArgScriptLocale => "cli-help-arg-script-locale",
                CliHelpArgScriptScene => "cli-help-arg-script-scene",
                CliHelpArgScriptBlock => "cli-help-arg-script-block",
                CliHelpCommandStats => "cli-help-command-stats",
                CliHelpArgStatsPace => "cli-help-arg-stats-pace",
                CliHelpArgStatsLongest => "cli-help-arg-stats-longest",
                CliHelpArgStatsFormat => "cli-help-arg-stats-format",
                CliScriptLanguage => "cli-script-language",
                CliScriptUntranslated => "cli-script-untranslated",
                CliScriptIf => "cli-script-if",
                CliScriptOtherwise => "cli-script-otherwise",
                CliScriptCase => "cli-script-case",
                CliScriptCaseOther => "cli-script-case-other",
                CliScriptRequires => "cli-script-requires",
                CliScriptEnd => "cli-script-end",
                CliScriptEffect => "cli-script-effect",
                CliExportWritten => "cli-export-written",
                CliStatsTotal => "cli-stats-total",
                CliStatsSpeakersHeading => "cli-stats-speakers-heading",
                CliStatsSpeaker => "cli-stats-speaker",
                CliStatsNoSpeaker => "cli-stats-no-speaker",
                CliStatsChoices => "cli-stats-choices",
                CliStatsStretchesHeading => "cli-stats-stretches-heading",
                CliStatsStretch => "cli-stats-stretch",
                CliStatsNoStretches => "cli-stats-no-stretches",
                CliStatsMinutes => "cli-stats-minutes",
                CliStatsSeconds => "cli-stats-seconds",
                CliErrorBlockUnknown => "cli-error-block-unknown",
                CliHelpArgExportAcceptPartial => "cli-help-arg-export-accept-partial",
                CliHelpArgExportGame => "cli-help-arg-export-game",
                CliGameHandlers => "cli-game-handlers",
                CliExportStarts => "cli-export-starts",
                CliErrorExportOption => "cli-error-export-option",
                CliErrorExportOutput => "cli-error-export-output",
            }
        }
    };
}

pub(super) use cli_export;
