/// Messages for `recite id`, `recite block` and `recite project upgrade`, which edit a project's sources in place.
pub(super) const fn key(id: super::MsgId) -> Option<&'static str> {
    match id {
        super::MsgId::CliHelpCommandId => Some("cli-help-command-id"),
        super::MsgId::CliHelpCommandIdCheck => Some("cli-help-command-id-check"),
        super::MsgId::CliHelpCommandIdAssign => Some("cli-help-command-id-assign"),
        super::MsgId::CliHelpArgIdsDryRun => Some("cli-help-arg-ids-dry-run"),
        super::MsgId::CliHelpArgIdsCheck => Some("cli-help-arg-ids-check"),
        super::MsgId::CliIdsAssigned => Some("cli-ids-assigned"),
        super::MsgId::CliIdsPlanned => Some("cli-ids-planned"),
        super::MsgId::CliIdsMissingCheck => Some("cli-ids-missing-check"),
        super::MsgId::CliIdsNoneMissing => Some("cli-ids-none-missing"),
        super::MsgId::CliIdsRemoved => Some("cli-ids-removed"),
        super::MsgId::CliHelpCommandIdRename => Some("cli-help-command-id-rename"),
        super::MsgId::CliHelpCommandIdReassign => Some("cli-help-command-id-reassign"),
        super::MsgId::CliHelpArgIdTarget => Some("cli-help-arg-id-target"),
        super::MsgId::CliHelpArgNewId => Some("cli-help-arg-new-id"),
        super::MsgId::CliHelpArgIdPaths => Some("cli-help-arg-id-paths"),
        super::MsgId::CliIdsRenamed => Some("cli-ids-renamed"),
        super::MsgId::CliIdsRenamedFixtures => Some("cli-ids-renamed-fixtures"),
        super::MsgId::CliIdsReassignedDuplicate => Some("cli-ids-reassigned-duplicate"),
        super::MsgId::CliIdsNoCatalogs => Some("cli-ids-no-catalogs"),
        super::MsgId::CliErrorStableIdBaseline => Some("cli-error-stable-id-baseline"),
        super::MsgId::CliErrorStableIdReserved => Some("cli-error-stable-id-reserved"),
        super::MsgId::CliErrorStableIdMalformed => Some("cli-error-stable-id-malformed"),
        super::MsgId::CliErrorStableIdInUse => Some("cli-error-stable-id-in-use"),
        super::MsgId::CliErrorStableIdInCatalog => Some("cli-error-stable-id-in-catalog"),
        super::MsgId::CliErrorStableIdUnknown => Some("cli-error-stable-id-unknown"),
        super::MsgId::CliErrorStableIdAmbiguous => Some("cli-error-stable-id-ambiguous"),
        super::MsgId::CliErrorStableIdTarget => Some("cli-error-stable-id-target"),
        super::MsgId::CliErrorStableIdUnchanged => Some("cli-error-stable-id-unchanged"),
        super::MsgId::CliErrorStableIdCatalogMalformed => {
            Some("cli-error-stable-id-catalog-malformed")
        }
        super::MsgId::CliHelpCommandBlock => Some("cli-help-command-block"),
        super::MsgId::CliHelpCommandBlockRename => Some("cli-help-command-block-rename"),
        super::MsgId::CliHelpArgBlockTarget => Some("cli-help-arg-block-target"),
        super::MsgId::CliHelpArgNewBlockName => Some("cli-help-arg-new-block-name"),
        super::MsgId::CliBlockRenamed => Some("cli-block-renamed"),
        super::MsgId::CliErrorBlockRenameUnknown => Some("cli-error-block-rename-unknown"),
        super::MsgId::CliErrorBlockRenameAmbiguous => Some("cli-error-block-rename-ambiguous"),
        super::MsgId::CliErrorBlockRenameTaken => Some("cli-error-block-rename-taken"),
        super::MsgId::CliErrorBlockRenameInvalid => Some("cli-error-block-rename-invalid"),
        super::MsgId::CliErrorBlockRenameUnchanged => Some("cli-error-block-rename-unchanged"),
        super::MsgId::CliErrorBlockRenameShared => Some("cli-error-block-rename-shared"),
        super::MsgId::CliHelpCommandProjectUpgrade => Some("cli-help-command-project-upgrade"),
        super::MsgId::CliHelpArgUpgradeSchemaSource => Some("cli-help-arg-upgrade-schema-source"),
        super::MsgId::CliHelpArgUpgradeDryRun => Some("cli-help-arg-upgrade-dry-run"),
        super::MsgId::CliUpgradeMoved => Some("cli-upgrade-moved"),
        super::MsgId::CliUpgradeWouldMove => Some("cli-upgrade-would-move"),
        super::MsgId::CliUpgradeNamed => Some("cli-upgrade-named"),
        super::MsgId::CliUpgradeWouldName => Some("cli-upgrade-would-name"),
        super::MsgId::CliUpgradeNothing => Some("cli-upgrade-nothing"),
        super::MsgId::CliUpgradeDeclared => Some("cli-upgrade-declared"),
        super::MsgId::CliUpgradeWouldDeclare => Some("cli-upgrade-would-declare"),
        super::MsgId::CliUpgradeDisagreement => Some("cli-upgrade-disagreement"),
        super::MsgId::CliUpgradeHeldUndeclared => Some("cli-upgrade-held-undeclared"),
        super::MsgId::CliUpgradeHeldPlural => Some("cli-upgrade-held-plural"),
        super::MsgId::CliUpgradeDeclareHint => Some("cli-upgrade-declare-hint"),
        super::MsgId::CliErrorSchemaSourceMismatch => Some("cli-error-schema-source-mismatch"),
        super::MsgId::CliUpgradeHeldCount => Some("cli-upgrade-held-count"),
        super::MsgId::CliUpgradeWouldChange => Some("cli-upgrade-would-change"),
        super::MsgId::CliUpgradeChanged => Some("cli-upgrade-changed"),
        super::MsgId::CliUpgradeFixtureSceneAmbiguous => {
            Some("cli-upgrade-fixture-scene-ambiguous")
        }
        super::MsgId::CliUpgradeFixtureSceneNone => Some("cli-upgrade-fixture-scene-none"),
        super::MsgId::CliUpgradeFixtureSceneUnchecked => {
            Some("cli-upgrade-fixture-scene-unchecked")
        }
        super::MsgId::CliUpgradeFixtureUnreadable => Some("cli-upgrade-fixture-unreadable"),
        super::MsgId::CliUpgradeFixtureChoicesKeyed => Some("cli-upgrade-fixture-choices-keyed"),
        super::MsgId::CliUpgradeFixtureChoicesNoScene => {
            Some("cli-upgrade-fixture-choices-no-scene")
        }
        super::MsgId::CliUpgradeFixtureLoops => Some("cli-upgrade-fixture-loops"),
        super::MsgId::CliUpgradeInvalid => Some("cli-upgrade-invalid"),
        super::MsgId::CliErrorSchemaSourceUnneeded => Some("cli-error-schema-source-unneeded"),
        _ => None,
    }
}
