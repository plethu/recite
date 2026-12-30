use super::MsgId;

/// What Writer marks for the author to check, and the release it compares saves with.
pub(super) const fn key(id: MsgId) -> Option<&'static str> {
    match id {
        MsgId::WriterFindingCompletions => Some("writer-finding-completions"),
        MsgId::WriterFindingMark => Some("writer-finding-mark"),
        MsgId::WriterFindingRow => Some("writer-finding-row"),
        MsgId::WriterFindingCount => Some("writer-finding-count"),
        MsgId::WriterFindingSaves => Some("writer-finding-saves"),
        MsgId::WriterFindingTranslation => Some("writer-finding-translation"),
        MsgId::WriterFindingProject => Some("writer-finding-project"),
        MsgId::WriterFindingProjectHelp => Some("writer-finding-project-help"),
        MsgId::WriterFindingProjectCount => Some("writer-finding-project-count"),
        MsgId::WriterFindingMore => Some("writer-finding-more"),
        MsgId::WriterReleaseHeading => Some("writer-release-heading"),
        MsgId::WriterReleaseOffer => Some("writer-release-offer"),
        MsgId::WriterReleaseField => Some("writer-release-field"),
        MsgId::WriterReleaseReview => Some("writer-release-review"),
        MsgId::WriterReleaseSet => Some("writer-release-set"),
        MsgId::WriterReleaseHelp => Some("writer-release-help"),
        MsgId::WriterReleaseChange => Some("writer-release-change"),
        MsgId::WriterReleaseApply => Some("writer-release-apply"),
        MsgId::WriterImportPlayable => Some("writer-import-playable"),
        MsgId::WriterImportPlayablePartial => Some("writer-import-playable-partial"),
        MsgId::WriterImportNeedsRepair => Some("writer-import-needs-repair"),
        MsgId::WriterImportRepairHelp => Some("writer-import-repair-help"),
        MsgId::WriterImportSaveForRepair => Some("writer-import-save-for-repair"),
        MsgId::WriterImportSavedForRepair => Some("writer-import-saved-for-repair"),
        _ => None,
    }
}
