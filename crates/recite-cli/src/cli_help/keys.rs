use crate::i18n::MsgId;

pub(super) fn command_key(path: &str) -> Option<MsgId> {
    if path.is_empty() {
        return Some(MsgId::CliHelpAbout);
    }
    MsgId::from_key(&format!("cli-help-command-{path}"))
}

pub(super) fn argument_key(path: &str, id: &str) -> Option<MsgId> {
    let id = id.replace('_', "-");
    if !path.is_empty()
        && let Some(specific) = MsgId::from_key(&format!("cli-help-arg-{path}-{id}"))
    {
        return Some(specific);
    }
    if let Some(key) = legacy_key(path, &id) {
        return Some(key);
    }
    MsgId::from_key(&format!("cli-help-arg-{id}")).or(match id.as_str() {
        "paths" => Some(MsgId::CliHelpArgPathsProject),
        "format" => Some(MsgId::CliHelpArgExportFormat),
        _ => None,
    })
}

// Keep resource keys stable for locales whose translations predate full-path lookup.
fn legacy_key(path: &str, id: &str) -> Option<MsgId> {
    Some(match (path, id) {
        ("block-rename", "block") => MsgId::CliHelpArgBlockTarget,
        ("block-rename", "new-name") => MsgId::CliHelpArgNewBlockName,
        ("catalog-refresh" | "catalog-status", "catalogs") => MsgId::CliHelpArgCatalogInclude,
        ("catalog-status", "check") => MsgId::CliHelpArgCatalogCheck,
        ("catalog-status" | "recording-status", "format") => MsgId::CliHelpArgCatalogFormat,
        ("compile", "output") => MsgId::CliHelpArgOutputCompile,
        ("explain", "code") => MsgId::CliHelpArgDiagnosticCode,
        ("export" | "stats", "blocks") => MsgId::CliHelpArgScriptBlock,
        ("export" | "stats", "locale") => MsgId::CliHelpArgScriptLocale,
        ("export" | "stats", "scenes") => MsgId::CliHelpArgScriptScene,
        ("extract", "output") => MsgId::CliHelpArgOutputExtract,
        ("id-assign", "check") => MsgId::CliHelpArgIdsCheck,
        ("id-assign", "dry-run") => MsgId::CliHelpArgIdsDryRun,
        ("id-reassign" | "id-rename", "catalogs") => MsgId::CliHelpArgCatalog,
        ("id-reassign" | "id-rename", "target") => MsgId::CliHelpArgIdTarget,
        ("import", "inputs") => MsgId::CliHelpArgImportInput,
        ("import", "output") => MsgId::CliHelpArgImportOutputDir,
        ("play", "catalog") => MsgId::CliHelpArgDialogueCatalog,
        ("play", "locale") => MsgId::CliHelpArgDialogueLocale,
        ("play", "target") => MsgId::CliHelpArgAssetPlay,
        ("project-upgrade", "dry-run") => MsgId::CliHelpArgUpgradeDryRun,
        ("project-upgrade", "schema-source") => MsgId::CliHelpArgUpgradeSchemaSource,
        ("project-validate", "fresh") => MsgId::CliHelpArgProjectFresh,
        ("prose-check", "fix") => MsgId::CliHelpArgProseFix,
        ("prose-check", "dry-run") => MsgId::CliHelpArgProseDryRun,
        ("recording-export", "blocks") => MsgId::CliHelpArgRecordingBlock,
        ("recording-export", "states") => MsgId::CliHelpArgRecordingState,
        ("recording-status", "check") => MsgId::CliHelpArgRecordingCheck,
        ("recording-import", "file") => MsgId::CliHelpArgRecordingFile,
        ("recording-import", "apply") => MsgId::CliHelpArgRecordingApply,
        ("recording-export", "handoff") => MsgId::CliHelpArgRecordingHandoff,
        ("recording-export", "output") => MsgId::CliHelpArgRecordingOutput,
        ("recording-export" | "recording-import", "format") => MsgId::CliHelpArgRecordingFormat,
        ("recording-export" | "recording-import" | "recording-status", "locale") => {
            MsgId::CliHelpArgRecordingLocale
        }
        ("run" | "trace", "asset") => MsgId::CliHelpArgAssetRun,
        ("save-impact", "baseline") => MsgId::CliHelpArgSaveBaseline,
        ("save-impact", "candidate") => MsgId::CliHelpArgSaveCandidate,
        ("save-impact", "since") => MsgId::CliHelpArgSaveSince,
        ("save-impact", "check") => MsgId::CliHelpArgSaveCheck,
        ("save-impact" | "save-inspect", "format") => MsgId::CliHelpArgSaveFormat,
        ("save-inspect", "asset") => MsgId::CliHelpArgSaveAsset,
        ("save-inspect", "save") => MsgId::CliHelpArgSaveFile,
        ("schema-check", "project-root") => MsgId::CliHelpArgSchemaFreshRoot,
        ("schema-export", "output") => MsgId::CliHelpArgOutputSchema,
        ("schema-export" | "schema-inspect", "schema") => MsgId::CliHelpArgSchemaInspection,
        ("validate" | "compile" | "extract", "schema") => MsgId::CliHelpArgSchemaProject,
        ("watch", "baseline") => MsgId::CliHelpArgWatchSaveBaseline,
        ("block-rename" | "id-reassign" | "id-rename", "paths") => MsgId::CliHelpArgIdPaths,
        ("run" | "trace" | "play" | "coverage", "block") => MsgId::CliHelpArgBlockProject,
        _ => return None,
    })
}
