/// Messages for `recite id`, `recite block` and `recite project upgrade`, which edit a project's sources in place.
macro_rules! edit_message_ids {
    () => {
        MsgId::CliHelpCommandId
        | MsgId::CliHelpCommandIdCheck
        | MsgId::CliHelpCommandIdAssign
        | MsgId::CliHelpArgIdsDryRun
        | MsgId::CliHelpArgIdsCheck
        | MsgId::CliIdsAssigned
        | MsgId::CliIdsPlanned
        | MsgId::CliIdsMissingCheck
        | MsgId::CliIdsNoneMissing
        | MsgId::CliIdsRemoved
        | MsgId::CliHelpCommandIdRename
        | MsgId::CliHelpCommandIdReassign
        | MsgId::CliHelpArgIdTarget
        | MsgId::CliHelpArgNewId
        | MsgId::CliHelpArgIdPaths
        | MsgId::CliIdsRenamed
        | MsgId::CliIdsReassignedDuplicate
        | MsgId::CliIdsNoCatalogs
        | MsgId::CliErrorStableIdBaseline
        | MsgId::CliErrorStableIdReserved
        | MsgId::CliErrorStableIdMalformed
        | MsgId::CliErrorStableIdInUse
        | MsgId::CliErrorStableIdInCatalog
        | MsgId::CliErrorStableIdUnknown
        | MsgId::CliErrorStableIdAmbiguous
        | MsgId::CliErrorStableIdTarget
        | MsgId::CliErrorStableIdUnchanged
        | MsgId::CliHelpCommandBlock
        | MsgId::CliHelpCommandBlockRename
        | MsgId::CliHelpArgBlockTarget
        | MsgId::CliHelpArgNewBlockName
        | MsgId::CliBlockRenamed
        | MsgId::CliErrorBlockRenameUnknown
        | MsgId::CliErrorBlockRenameAmbiguous
        | MsgId::CliErrorBlockRenameTaken
        | MsgId::CliErrorBlockRenameInvalid
        | MsgId::CliErrorBlockRenameUnchanged
        | MsgId::CliErrorBlockRenameShared
        | MsgId::CliErrorStableIdCatalogMalformed
        | MsgId::CliHelpCommandProjectUpgrade
        | MsgId::CliHelpArgUpgradeSchemaSource
        | MsgId::CliHelpArgUpgradeDryRun
        | MsgId::CliUpgradeMoved
        | MsgId::CliUpgradeWouldMove
        | MsgId::CliUpgradeNothing
        | MsgId::CliUpgradeDeclared
        | MsgId::CliUpgradeWouldDeclare
        | MsgId::CliUpgradeDisagreement
        | MsgId::CliUpgradeHeldUndeclared
        | MsgId::CliUpgradeHeldPlural
        | MsgId::CliUpgradeDeclareHint
        | MsgId::CliErrorSchemaSourceMismatch
        | MsgId::CliUpgradeHeldCount
        | MsgId::CliUpgradeWouldChange
        | MsgId::CliUpgradeChanged
        | MsgId::CliUpgradeFixtureSceneAmbiguous
        | MsgId::CliUpgradeFixtureSceneNone
        | MsgId::CliUpgradeFixtureSceneUnchecked
        | MsgId::CliUpgradeFixtureUnreadable
        | MsgId::CliUpgradeInvalid
        | MsgId::CliErrorSchemaSourceUnneeded
    };
}
