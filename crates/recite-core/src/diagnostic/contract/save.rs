use super::arguments::{BlockCount, BlockCountLandmark};

diagnostic_contracts! {
    primary {
        FALLBACK: BlockCount = ("RECITE_SAVE001", "diagnostic-save-001");
        FALLBACK_BLOCK_REMOVED: BlockCount = ("RECITE_SAVE001", "diagnostic-save-001-block-removed");
        FALLBACK_LANDMARK_REMOVED: BlockCountLandmark =
            ("RECITE_SAVE001", "diagnostic-save-001-landmark-removed");
        FALLBACK_LANDMARK_MOVED: BlockCountLandmark =
            ("RECITE_SAVE001", "diagnostic-save-001-landmark-moved");
        FALLBACK_LANDMARK_AMBIGUOUS: BlockCountLandmark =
            ("RECITE_SAVE001", "diagnostic-save-001-landmark-ambiguous");
        FALLBACK_STATEMENTS_CHANGED: BlockCountLandmark =
            ("RECITE_SAVE001", "diagnostic-save-001-statements-changed");
        FALLBACK_STATEMENTS_CHANGED_START: BlockCount =
            ("RECITE_SAVE001", "diagnostic-save-001-statements-changed-start");
        FALLBACK_BRANCH_REMOVED: BlockCount =
            ("RECITE_SAVE001", "diagnostic-save-001-branch-removed");
    }
}
