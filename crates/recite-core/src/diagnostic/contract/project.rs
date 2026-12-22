use super::arguments::{
    AssetSource, AssetVersion, BlockId, ChoiceId, ChoiceIdCondition, ChoiceIdSceneId, Condition,
    Detail, Function, SceneId, SceneIdAsset, SceneIdAssetDetail, SceneIdBlock, SceneIdParticipant,
    SceneIdParticipantAsset, Suggestion,
};

diagnostic_contracts! {
    primary {
        MALFORMED_MANIFEST: Detail = ("RECITE_PROJECT001", "diagnostic-project-001");
        DUPLICATE_SCENE_ID: SceneId = ("RECITE_PROJECT002", "diagnostic-project-002");
        MISSING_COMPILED_ASSET: SceneIdAsset = ("RECITE_PROJECT003", "diagnostic-project-003");
        UNKNOWN_START_BLOCK: SceneIdBlock = ("RECITE_PROJECT004", "diagnostic-project-004");
        MISSING_PARTICIPANTS: SceneId = ("RECITE_PROJECT005", "diagnostic-project-005");
        MISSING_SOURCE_ASSET: AssetSource = ("RECITE_PROJECT006", "diagnostic-project-006");
        UNSUPPORTED_ASSET_VERSION: AssetVersion = ("RECITE_PROJECT007", "diagnostic-project-007");
        MALFORMED_COMPILED_ASSET: SceneIdAssetDetail =
            ("RECITE_PROJECT007", "diagnostic-project-007-malformed");
        UNKNOWN_PARTICIPANT: SceneIdParticipant = ("RECITE_PROJECT008", "diagnostic-project-008");
        COMPILED_ASSET_PARTICIPANT: SceneIdParticipantAsset =
            ("RECITE_PROJECT008", "diagnostic-project-008-compiled-asset");
        UNKNOWN_FIXTURE_CHOICE: ChoiceId = ("RECITE_PROJECT009", "diagnostic-project-009");
        FIXTURE_CHOICE_OUTSIDE_SCENE: ChoiceIdSceneId =
            ("RECITE_PROJECT010", "diagnostic-project-010");
        MALFORMED_FIXTURE: Detail = ("RECITE_PROJECT011", "diagnostic-project-011");
        UNKNOWN_FIXTURE_SCENE: SceneId = ("RECITE_PROJECT012", "diagnostic-project-012");
        BRANCH_NEVER_RUNS: Condition = ("RECITE_PROJECT013", "diagnostic-project-013");
        CHOICE_NEVER_AVAILABLE: ChoiceIdCondition =
            ("RECITE_PROJECT014", "diagnostic-project-014");
        SCENE_CANNOT_END: BlockId = ("RECITE_PROJECT015", "diagnostic-project-015");
        SILENT_LOOP: BlockId = ("RECITE_PROJECT016", "diagnostic-project-016");
    }
    auxiliary {
        DUPLICATE_SCENE_RELATED: () = "diagnostic-project-002-related";
        UNKNOWN_FIXTURE_CHOICE_SUGGESTION: Suggestion = "diagnostic-project-009-help-suggestion";
        FIXTURE_CHOICE_RELATED: () = "diagnostic-project-010-related";
        UNKNOWN_FIXTURE_SCENE_SUGGESTION: Suggestion = "diagnostic-project-012-help-suggestion";
        BRANCH_NEVER_RUNS_RELATED: Condition = "diagnostic-project-013-related";
        BRANCH_NEVER_RUNS_SCHEMA: Function = "diagnostic-project-013-help-schema";
        SILENT_LOOP_RELATED: Condition = "diagnostic-project-016-related";
    }
}
