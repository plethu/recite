/// Messages for `recite coverage` and `recite report`, which show what fixtures reach and what a
/// change does to the dialogue.
macro_rules! report_message_ids {
    () => {
        MsgId::CliHelpCommandCoverage
        | MsgId::CliHelpArgCoverageFixture
        | MsgId::CliHelpArgCoverageRequire
        | MsgId::CliHelpArgCoverageMaxSteps
        | MsgId::CliHelpArgCoverageGenerateMissing
        | MsgId::CliHelpArgCoverageFormat
        | MsgId::CliCoverageSummary
        | MsgId::CliCoverageRunCompleted
        | MsgId::CliCoverageRunStopped
        | MsgId::CliCoverageRunMissingCondition
        | MsgId::CliCoverageRunMissingChoice
        | MsgId::CliCoverageRunConditionValuesUsedUp
        | MsgId::CliCoverageRunChoicesUsedUp
        | MsgId::CliCoverageRunReply
        | MsgId::CliCoverageRunUnacknowledgedEffect
        | MsgId::CliCoverageRunError
        | MsgId::CliCoveragePartial
        | MsgId::CliCoverageBlocks
        | MsgId::CliCoverageLines
        | MsgId::CliCoverageChoices
        | MsgId::CliCoverageArms
        | MsgId::CliCoverageUnobservedHeading
        | MsgId::CliCoverageUnreachableHeading
        | MsgId::CliCoverageUnenteredHeading
        | MsgId::CliCoverageItem
        | MsgId::CliCoverageItemOffered
        | MsgId::CliCoverageKindBlock
        | MsgId::CliCoverageKindLine
        | MsgId::CliCoverageKindChoice
        | MsgId::CliCoverageKindArm
        | MsgId::CliCoverageUnmetHeading
        | MsgId::CliCoverageUnmet
        | MsgId::CliCoverageUnmetNoRun
        | MsgId::CliCoverageUnmetUnknown
        | MsgId::CliCoverageUnmetUnreachable
        | MsgId::CliCoverageStarter
        | MsgId::CliCoverageStarterStuck
        | MsgId::CliCoverageUnreachableBlock
        | MsgId::CliCoverageStarterNone
        | MsgId::CliHelpCommandReport
        | MsgId::CliHelpArgReportSince
        | MsgId::CliHelpArgReportFormat
        | MsgId::CliReportHeading
        | MsgId::CliReportNoChanges
        | MsgId::CliReportLines
        | MsgId::CliReportChoices
        | MsgId::CliReportRemovedIds
        | MsgId::CliReportSaves
        | MsgId::CliReportFallbacks
        | MsgId::CliReportUnreached
        | MsgId::CliReportArms
        | MsgId::CliReportMore
        | MsgId::CliReportNoFixtures
        | MsgId::CliReportTranslations
        | MsgId::CliReportCatalog
        | MsgId::CliHelpArgCoverageAsset
    };
}
