/// Messages for `recite export` and `recite stats`, which write the dialogue as a script and
/// measure it.
macro_rules! script_message_ids {
    () => {
        MsgId::CliHelpCommandExport
        | MsgId::CliHelpArgExportTo
        | MsgId::CliExportGuideTarget
        | MsgId::CliErrorExportTarget
        | MsgId::CliHelpArgExportFormat
        | MsgId::CliHelpArgExportOutput
        | MsgId::CliHelpArgScriptLocale
        | MsgId::CliHelpArgScriptScene
        | MsgId::CliHelpArgScriptBlock
        | MsgId::CliHelpCommandStats
        | MsgId::CliHelpArgStatsPace
        | MsgId::CliHelpArgStatsLongest
        | MsgId::CliHelpArgStatsFormat
        | MsgId::CliScriptLanguage
        | MsgId::CliScriptUntranslated
        | MsgId::CliScriptIf
        | MsgId::CliScriptOtherwise
        | MsgId::CliScriptCase
        | MsgId::CliScriptCaseOther
        | MsgId::CliScriptRequires
        | MsgId::CliScriptEnd
        | MsgId::CliScriptEffect
        | MsgId::CliExportWritten
        | MsgId::CliStatsTotal
        | MsgId::CliStatsSpeakersHeading
        | MsgId::CliStatsSpeaker
        | MsgId::CliStatsNoSpeaker
        | MsgId::CliStatsChoices
        | MsgId::CliStatsStretchesHeading
        | MsgId::CliStatsStretch
        | MsgId::CliStatsNoStretches
        | MsgId::CliStatsMinutes
        | MsgId::CliStatsSeconds
        | MsgId::CliErrorBlockUnknown
        | MsgId::CliHelpArgExportAcceptPartial
        | MsgId::CliHelpArgExportGame
        | MsgId::CliGameHandlers
        | MsgId::CliExportStarts
        | MsgId::CliErrorExportOption
        | MsgId::CliErrorExportOutput
    };
}
