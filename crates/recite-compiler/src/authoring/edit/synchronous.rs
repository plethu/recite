use super::{AuthoringEditError, AuthoringEditPlan};
use super::{MigrationOutcome, ProjectMigration, StableIdTarget, UpgradeSchemaAccess};
use crate::authoring::CancellationToken;
use crate::authoring::{AuthoringSnapshot, SourceRange};
use recite_core::{DocumentKey, Indent, SourcePosition, StableIdGenerator};

/// Synchronous edit planning against a completed snapshot. Each method runs
/// the matching [`crate::authoring::AuthoringQuery`] plan without cancellation.
impl AuthoringSnapshot {
    /// Plans applying the "did you mean" suggestion of the diagnostic a range touches.
    pub fn plan_apply_suggestion_in_range(
        &self,
        key: &DocumentKey,
        range: SourceRange,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_apply_suggestion_in_range(key, range)
    }
    /// Plans moving header dialogue into the body for the diagnostic a range touches.
    pub fn plan_move_header_prose_in_range(
        &self,
        key: &DocumentKey,
        range: SourceRange,
        indent: Indent,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_move_header_prose_in_range(key, range, indent)
    }
    pub fn plan_migration(
        &self,
        migration: ProjectMigration,
        access: UpgradeSchemaAccess,
    ) -> Result<MigrationOutcome, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_migration(migration, access)
    }
    pub fn plan_rename_stable_id(
        &self,
        target: &StableIdTarget,
        new_id: &str,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_rename_stable_id(target, new_id)
    }
    pub fn plan_reassign_stable_id(
        &self,
        target: &StableIdTarget,
        ids: &mut StableIdGenerator,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_reassign_stable_id(target, ids)
    }
    pub fn plan_rename_block(
        &self,
        key: &DocumentKey,
        position: SourcePosition,
        new_name: &str,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_rename_block(key, position, new_name)
    }
    pub fn plan_insert_missing_ids(
        &self,
        ids: &mut StableIdGenerator,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_insert_missing_ids(ids)
    }
    pub fn plan_insert_missing_id(
        &self,
        key: &DocumentKey,
        position: SourcePosition,
        ids: &mut StableIdGenerator,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_insert_missing_id(key, position, ids)
    }
    pub fn plan_insert_missing_ids_for_document(
        &self,
        key: &DocumentKey,
        ids: &mut StableIdGenerator,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_insert_missing_ids_for_document(key, ids)
    }
    pub fn plan_insert_missing_ids_in_range(
        &self,
        key: &DocumentKey,
        range: SourceRange,
        ids: &mut StableIdGenerator,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_insert_missing_ids_in_range(key, range, ids)
    }
    pub fn plan_create_block_stub(
        &self,
        key: &DocumentKey,
        position: SourcePosition,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_create_block_stub(key, position)
    }
    pub fn plan_create_block_stub_in_range(
        &self,
        key: &DocumentKey,
        range: SourceRange,
    ) -> Result<AuthoringEditPlan, AuthoringEditError> {
        self.query(&CancellationToken::new())
            .plan_create_block_stub_in_range(key, range)
    }
}
