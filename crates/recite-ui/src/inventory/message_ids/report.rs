/// Messages for `recite coverage` and `recite report`, which show what fixtures reach and what a
/// change does to the dialogue.
pub(super) const fn key(id: super::MsgId) -> Option<&'static str> {
    match id {
        super::MsgId::CliHelpCommandCoverage => Some("cli-help-command-coverage"),
        super::MsgId::CliHelpArgCoverageFixture => Some("cli-help-arg-coverage-fixture"),
        super::MsgId::CliHelpArgCoverageRequire => Some("cli-help-arg-coverage-require"),
        super::MsgId::CliHelpArgCoverageMaxSteps => Some("cli-help-arg-coverage-max-steps"),
        super::MsgId::CliHelpArgCoverageGenerateMissing => {
            Some("cli-help-arg-coverage-generate-missing")
        }
        super::MsgId::CliHelpArgCoverageFormat => Some("cli-help-arg-coverage-format"),
        super::MsgId::CliCoverageSummary => Some("cli-coverage-summary"),
        super::MsgId::CliCoverageRunCompleted => Some("cli-coverage-run-completed"),
        super::MsgId::CliCoverageRunStopped => Some("cli-coverage-run-stopped"),
        super::MsgId::CliCoverageRunMissingCondition => Some("cli-coverage-run-missing-condition"),
        super::MsgId::CliCoverageRunMissingChoice => Some("cli-coverage-run-missing-choice"),
        super::MsgId::CliCoverageRunConditionValuesUsedUp => {
            Some("cli-coverage-run-condition-values-used-up")
        }
        super::MsgId::CliCoverageRunChoicesUsedUp => Some("cli-coverage-run-choices-used-up"),
        super::MsgId::CliCoverageRunReply => Some("cli-coverage-run-reply"),
        super::MsgId::CliCoverageRunUnacknowledgedEffect => {
            Some("cli-coverage-run-unacknowledged-effect")
        }
        super::MsgId::CliCoverageRunError => Some("cli-coverage-run-error"),
        super::MsgId::CliCoveragePartial => Some("cli-coverage-partial"),
        super::MsgId::CliCoverageBlocks => Some("cli-coverage-blocks"),
        super::MsgId::CliCoverageLines => Some("cli-coverage-lines"),
        super::MsgId::CliCoverageChoices => Some("cli-coverage-choices"),
        super::MsgId::CliCoverageArms => Some("cli-coverage-arms"),
        super::MsgId::CliCoverageUnobservedHeading => Some("cli-coverage-unobserved-heading"),
        super::MsgId::CliCoverageUnreachableHeading => Some("cli-coverage-unreachable-heading"),
        super::MsgId::CliCoverageUnenteredHeading => Some("cli-coverage-unentered-heading"),
        super::MsgId::CliCoverageItem => Some("cli-coverage-item"),
        super::MsgId::CliCoverageItemOffered => Some("cli-coverage-item-offered"),
        super::MsgId::CliCoverageKindBlock => Some("cli-coverage-kind-block"),
        super::MsgId::CliCoverageKindLine => Some("cli-coverage-kind-line"),
        super::MsgId::CliCoverageKindChoice => Some("cli-coverage-kind-choice"),
        super::MsgId::CliCoverageKindArm => Some("cli-coverage-kind-arm"),
        super::MsgId::CliCoverageUnmetHeading => Some("cli-coverage-unmet-heading"),
        super::MsgId::CliCoverageUnmet => Some("cli-coverage-unmet"),
        super::MsgId::CliCoverageUnmetNoRun => Some("cli-coverage-unmet-no-run"),
        super::MsgId::CliCoverageUnmetUnknown => Some("cli-coverage-unmet-unknown"),
        super::MsgId::CliCoverageUnmetUnreachable => Some("cli-coverage-unmet-unreachable"),
        super::MsgId::CliCoverageStarter => Some("cli-coverage-starter"),
        super::MsgId::CliCoverageStarterStuck => Some("cli-coverage-starter-stuck"),
        super::MsgId::CliCoverageUnreachableBlock => Some("cli-coverage-unreachable-block"),
        super::MsgId::CliCoverageStarterNone => Some("cli-coverage-starter-none"),
        super::MsgId::CliHelpCommandReport => Some("cli-help-command-report"),
        super::MsgId::CliHelpArgReportSince => Some("cli-help-arg-report-since"),
        super::MsgId::CliHelpArgReportFormat => Some("cli-help-arg-report-format"),
        super::MsgId::CliReportHeading => Some("cli-report-heading"),
        super::MsgId::CliReportNoChanges => Some("cli-report-no-changes"),
        super::MsgId::CliReportLines => Some("cli-report-lines"),
        super::MsgId::CliReportChoices => Some("cli-report-choices"),
        super::MsgId::CliReportRemovedIds => Some("cli-report-removed-ids"),
        super::MsgId::CliReportSaves => Some("cli-report-saves"),
        super::MsgId::CliReportFallbacks => Some("cli-report-fallbacks"),
        super::MsgId::CliReportUnreached => Some("cli-report-unreached"),
        super::MsgId::CliReportArms => Some("cli-report-arms"),
        super::MsgId::CliReportMore => Some("cli-report-more"),
        super::MsgId::CliReportNoFixtures => Some("cli-report-no-fixtures"),
        super::MsgId::CliReportTranslations => Some("cli-report-translations"),
        super::MsgId::CliReportCatalog => Some("cli-report-catalog"),
        super::MsgId::CliHelpArgCoverageAsset => Some("cli-help-arg-coverage-asset"),
        _ => None,
    }
}
