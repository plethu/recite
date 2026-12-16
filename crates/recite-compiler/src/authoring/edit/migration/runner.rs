//! Running every migration over a project, each against the files the previous one left.

use std::collections::BTreeMap;

use recite_core::schema::{ProjectSchema, SchemaSource, SchemaSourceEditError};
use recite_core::{Diagnostic, DocumentKey};

use super::{MigrationOutcome, ProjectMigration};
use crate::authoring::{
    AuthoringEditError, AuthoringError, AuthoringKernel, AuthoringRequest, CancellationToken,
    SavedDocument, UpgradeSchemaAccess,
};

/// The schema a project upgrade validates against, and whether it may declare what it needs.
#[derive(Clone, Debug)]
pub enum UpgradeSchema {
    /// No schema: nothing is checked against declarations, and none are needed.
    None,
    /// A generated schema: lines needing a declaration it lacks keep their old spelling.
    ReadOnly(Box<ProjectSchema>),
    /// A standalone schema: declarations the upgrade needs are added to it.
    Editable(Box<SchemaSource>),
}

impl UpgradeSchema {
    fn schema(&self) -> Option<&ProjectSchema> {
        match self {
            Self::None => None,
            Self::ReadOnly(schema) => Some(schema),
            Self::Editable(source) => Some(source.schema()),
        }
    }

    const fn access(&self) -> UpgradeSchemaAccess {
        match self {
            Self::Editable(_) => UpgradeSchemaAccess::Editable,
            Self::None | Self::ReadOnly(_) => UpgradeSchemaAccess::ReadOnly,
        }
    }
}

/// A project's sources and catalogues, keyed as the authoring kernel keys them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectTexts {
    pub sources: BTreeMap<DocumentKey, String>,
    pub catalogs: BTreeMap<DocumentKey, String>,
}

/// Every migration's outcome, with the files as they stand after all of them.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ProjectUpgrade {
    pub texts: ProjectTexts,
    /// The standalone schema with any declarations added; `Some` only for an editable schema.
    pub schema_source: Option<SchemaSource>,
    /// One outcome per migration, in [`ProjectMigration::ALL`] order.
    pub outcomes: Vec<MigrationOutcome>,
}

impl ProjectUpgrade {
    /// Whether any migration rewrote a file or declared something.
    #[must_use]
    pub fn changes_anything(&self) -> bool {
        self.outcomes
            .iter()
            .any(|outcome| outcome.plan().is_some() || !outcome.schema_edits().is_empty())
    }
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ProjectUpgradeError {
    /// The project has errors that no remaining migration removes.
    #[error("the project has errors to fix before `{}` can run", migration.id())]
    Blocked {
        migration: ProjectMigration,
        diagnostics: Vec<Diagnostic>,
    },
    #[error(transparent)]
    Kernel(#[from] AuthoringError),
    #[error(transparent)]
    Edit(#[from] AuthoringEditError),
    #[error("the `{}` migration couldn't add its declarations to the schema: {source}", migration.id())]
    Schema {
        migration: ProjectMigration,
        source: SchemaSourceEditError,
    },
    /// The migrations left the project with errors no migration removes, so nothing they planned
    /// can be written.
    #[error("the upgraded project would have errors")]
    Invalid { diagnostics: Vec<Diagnostic> },
}

/// Runs every migration in order, without writing anything, and checks that the project they leave
/// has no errors.
pub fn upgrade_project(
    mut texts: ProjectTexts,
    mut schema: UpgradeSchema,
) -> Result<ProjectUpgrade, ProjectUpgradeError> {
    let mut outcomes = Vec::with_capacity(ProjectMigration::ALL.len());
    for migration in ProjectMigration::ALL {
        let kernel = kernel(&texts, schema.schema())?;
        let snapshot = kernel.snapshot();
        let blockers = snapshot
            .query(&CancellationToken::new())
            .migration_blockers(migration)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        if !blockers.is_empty() {
            return Err(ProjectUpgradeError::Blocked {
                migration,
                diagnostics: blockers,
            });
        }
        let outcome = snapshot.plan_migration(migration, schema.access())?;
        if let Some(plan) = outcome.plan() {
            for (key, text) in plan.apply(snapshot)? {
                let target = if texts.catalogs.contains_key(&key) {
                    &mut texts.catalogs
                } else {
                    &mut texts.sources
                };
                target.insert(key, text);
            }
        }
        if let UpgradeSchema::Editable(source) = &mut schema {
            for edit in outcome.schema_edits() {
                source
                    .apply_edit(edit)
                    .map_err(|source| ProjectUpgradeError::Schema { migration, source })?;
            }
        }
        outcomes.push(outcome);
    }
    // An error a migration removes can remain on a line that migration held back.
    let final_kernel = kernel(&texts, schema.schema())?;
    let errors = final_kernel
        .snapshot()
        .query(&CancellationToken::new())
        .migration_blockers(ProjectMigration::ALL[0])
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    if !errors.is_empty() {
        return Err(ProjectUpgradeError::Invalid {
            diagnostics: errors,
        });
    }
    Ok(ProjectUpgrade {
        texts,
        schema_source: match schema {
            UpgradeSchema::Editable(source) => Some(*source),
            UpgradeSchema::None | UpgradeSchema::ReadOnly(_) => None,
        },
        outcomes,
    })
}

fn kernel(
    texts: &ProjectTexts,
    schema: Option<&ProjectSchema>,
) -> Result<AuthoringKernel, AuthoringError> {
    let mut kernel = match schema {
        Some(schema) => AuthoringKernel::with_schema(schema.clone())?,
        None => AuthoringKernel::new(),
    };
    let saved = |documents: &BTreeMap<DocumentKey, String>| {
        documents
            .iter()
            .map(|(key, text)| SavedDocument::new(key.clone(), text.as_str()))
            .collect::<Vec<_>>()
    };
    let generation = kernel.snapshot().generation();
    kernel.apply(
        AuthoringRequest::new(generation, saved(&texts.sources), [])
            .with_catalogs(saved(&texts.catalogs), []),
    )?;
    Ok(kernel)
}
