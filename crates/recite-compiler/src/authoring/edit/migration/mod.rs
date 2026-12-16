//! The migrations that move a project across Recite's breaking changes.
//!
//! Each migration finds the old spelling it replaces, so a project needs no record of the release
//! it was written for, and running one again changes nothing. They run in [`ProjectMigration::ALL`]
//! order, each against the project the previous ones left.

use recite_core::schema::{InputDefinition, SchemaSourceEdit};
use recite_core::{Diagnostic, DiagnosticPresentationContract, DiagnosticSeverity};

use super::inputs_upgrade::plan_inputs_upgrade;
use super::{AuthoringEditError, AuthoringEditPlan, InputsUpgrade, UpgradeSchemaAccess};
use crate::authoring::AuthoringQuery;

mod runner;

pub use runner::{
    ProjectTexts, ProjectUpgrade, ProjectUpgradeError, UpgradeSchema, upgrade_project,
};

/// One breaking change and the rewrite that carries a project across it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectMigration {
    /// `bind=` lines and choices read the game's inputs instead.
    Inputs,
}

impl ProjectMigration {
    /// Every migration, oldest first.
    pub const ALL: [Self; 1] = [Self::Inputs];

    /// The name reports and commands use.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Inputs => "inputs",
        }
    }

    /// Errors this migration removes. Once a release turns the old spelling into an error, the
    /// project has that error until the migration runs, so it must not stop the upgrade.
    const fn resolves(self) -> &'static [&'static DiagnosticPresentationContract] {
        match self {
            Self::Inputs => &[],
        }
    }

    fn resolves_diagnostic(self, diagnostic: &Diagnostic) -> bool {
        self.resolves()
            .iter()
            .any(|contract| *contract.code() == diagnostic.code)
    }
}

/// What one migration plans for the project. Exhaustive, so a new migration can't ship without
/// each host deciding how to report it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MigrationOutcome {
    Inputs(InputsUpgrade),
}

impl MigrationOutcome {
    /// The source and catalogue edits, or `None` when nothing changes.
    #[must_use]
    pub fn plan(&self) -> Option<&AuthoringEditPlan> {
        match self {
            Self::Inputs(upgrade) => upgrade.plan.as_ref(),
        }
    }

    /// Declarations the project's standalone schema needs for the planned edits.
    #[must_use]
    pub fn schema_edits(&self) -> Vec<SchemaSourceEdit> {
        match self {
            Self::Inputs(upgrade) => upgrade
                .declarations
                .iter()
                .map(|declaration| SchemaSourceEdit::AddInput {
                    name: declaration.name.clone(),
                    definition: InputDefinition::new(declaration.value_type),
                })
                .collect(),
        }
    }
}

impl AuthoringQuery<'_> {
    /// Plans one migration. A project with errors is refused, except errors that this or a later
    /// migration removes: a broken line has no meaning to keep.
    pub fn plan_migration(
        &self,
        migration: ProjectMigration,
        access: UpgradeSchemaAccess,
    ) -> Result<MigrationOutcome, AuthoringEditError> {
        self.checkpoint()?;
        if !self.project_complete {
            return Err(AuthoringEditError::IncompleteProject);
        }
        if !self.migration_blockers(migration).is_empty() {
            return Err(AuthoringEditError::ProjectHasErrors);
        }
        match migration {
            ProjectMigration::Inputs => {
                plan_inputs_upgrade(self, access).map(MigrationOutcome::Inputs)
            }
        }
    }

    /// The errors that stop `migration`: those no migration from it onwards removes.
    #[must_use]
    pub fn migration_blockers(&self, migration: ProjectMigration) -> Vec<&Diagnostic> {
        let remaining = ProjectMigration::ALL
            .iter()
            .skip_while(|candidate| **candidate != migration)
            .collect::<Vec<_>>();
        self.diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .filter(|diagnostic| {
                !remaining
                    .iter()
                    .any(|candidate| candidate.resolves_diagnostic(diagnostic))
            })
            .collect()
    }
}
