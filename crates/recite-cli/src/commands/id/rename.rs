//! `id rename` and `id reassign`: deliberate stable-ID changes.
//!
//! Planning belongs to the shared authoring kernel, so the CLI rewrites the
//! header and every catalogue context exactly as an editor rename would. The
//! whole project namespace and every catalogue participate: an ID can only be
//! proven unused against all of them.

use std::io::Write;
use std::path::PathBuf;

use recite_compiler::authoring::{
    AuthoringEditError, AuthoringEditOperation, AuthoringKernel, AuthoringRequest, FixtureSource,
    StableIdRefusal, StableIdTarget,
};
use recite_config::ProjectManifest;
use recite_core::StableId;

use crate::args::IdProjectArgs;
use crate::commands::edit_project::EditProject;
use crate::diagnostics::report_diagnostics;
use crate::error::{CliError, StableIdEditError};
use crate::fs::write_staged;
use crate::i18n::{Messages, MsgId};
use recite_ui::UiArg;

/// How the replacement ID is chosen.
pub(super) enum NewId<'a> {
    Named(&'a str),
    Generated,
}

pub(super) fn run(
    target: &str,
    new_id: &NewId<'_>,
    args: &IdProjectArgs,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = EditProject::load(&args.paths, &args.catalogs, stderr, messages)?;
    let mut kernel = AuthoringKernel::with_unavailable_schema();
    let generation = kernel.snapshot().generation();
    kernel
        .apply(
            AuthoringRequest::new(generation, project.saved(&project.sources), [])
                .with_catalogs(project.saved(&project.catalogs), []),
        )
        .map_err(|_| CliError::Diagnostics)?;
    let snapshot = kernel.snapshot();

    let target = project.target(target)?;
    let planned = match new_id {
        NewId::Named(id) => snapshot.plan_rename_stable_id(&target, id),
        NewId::Generated => snapshot.plan_reassign_stable_id(&target, &mut super::fresh_ids()),
    };
    let plan = match planned {
        Ok(plan) => plan,
        Err(error) => return Err(project.refusal(error, &target, stderr, messages, snapshot)?),
    };

    let mut catalog_edits = 0_usize;
    for edit in plan.edits() {
        if project.catalogs.contains_key(edit.document()) {
            catalog_edits += 1;
        }
    }
    let fixtures = match (plan.operation(), &project.report) {
        (AuthoringEditOperation::RenameStableId { from, to }, Some(report)) => {
            renamed_fixtures(report.manifest(), from, to)?
        }
        _ => Vec::new(),
    };
    for (key, text) in plan.apply(snapshot).map_err(|_| CliError::Diagnostics)? {
        if let Some(path) = project.path(&key) {
            write_staged(path, text.as_bytes())?;
        }
    }
    for (path, text) in &fixtures {
        write_staged(path, text.as_bytes())?;
    }
    match plan.operation() {
        AuthoringEditOperation::ReassignDuplicateStableId { from, to } => writeln!(
            stderr,
            "{}",
            messages.format(
                MsgId::CliIdsReassignedDuplicate,
                [("from", from.to_string()), ("to", to.to_string())]
            )
        )?,
        AuthoringEditOperation::RenameStableId { from, to } => {
            writeln!(
                stderr,
                "{}",
                messages.format(
                    MsgId::CliIdsRenamed,
                    [
                        ("from", UiArg::from(from.to_string())),
                        ("to", UiArg::from(to.to_string())),
                        ("count", UiArg::from(catalog_edits)),
                    ]
                )
            )?;
            if !fixtures.is_empty() {
                writeln!(
                    stderr,
                    "{}",
                    messages.format(
                        MsgId::CliIdsRenamedFixtures,
                        [("count", UiArg::from(fixtures.len()))]
                    )
                )?;
            }
            if project.catalogs.is_empty() {
                crate::diagnostics::report_note(
                    stderr,
                    messages,
                    &messages.text(MsgId::CliIdsNoCatalogs),
                )?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn renamed_fixtures(
    manifest: &ProjectManifest,
    from: &StableId,
    to: &StableId,
) -> Result<Vec<(PathBuf, String)>, CliError> {
    let (fixtures, _) = manifest.discover_fixtures();
    let mut renamed = Vec::new();
    for fixture in fixtures {
        let path = fixture.path().to_owned();
        let text = std::fs::read_to_string(&path).map_err(|source| CliError::Read {
            path: path.clone(),
            source,
        })?;
        if let Some(text) = FixtureSource::read(text).renamed(from.as_str(), to.as_str()) {
            renamed.push((path, text));
        }
    }
    Ok(renamed)
}

/// Stable-ID targets and refusals, spelled against the project's paths.
impl EditProject {
    /// `PATH:LINE` selects a header; anything else names a stable ID.
    fn target(&self, spelled: &str) -> Result<StableIdTarget, CliError> {
        let target_error = || {
            CliError::StableIdEdit(StableIdEditError::Target {
                target: spelled.to_owned(),
            })
        };
        if let Some((path, line)) = spelled.rsplit_once(':') {
            let line = line.parse::<u32>().map_err(|_| target_error())?;
            let path = std::fs::canonicalize(path).map_err(|_| target_error())?;
            let key = self
                .sources
                .iter()
                .find(|(_, (candidate, _))| *candidate == path)
                .map(|(key, _)| key.clone())
                .ok_or_else(target_error)?;
            return Ok(StableIdTarget::line(key, line));
        }
        let id = spelled.trim_prefix(recite_core::STABLE_ID_FIELD_PREFIX);
        StableId::new(id)
            .map(StableIdTarget::Id)
            .map_err(|_| CliError::StableIdEdit(StableIdEditError::Malformed { id: id.to_owned() }))
    }

    /// Maps a planning refusal to a structured CLI error. Source problems
    /// that need an author decision are reported as diagnostics instead.
    fn refusal(
        &self,
        error: AuthoringEditError,
        target: &StableIdTarget,
        stderr: &mut dyn Write,
        messages: &Messages,
        snapshot: &recite_compiler::authoring::AuthoringSnapshot,
    ) -> Result<CliError, CliError> {
        let refusal = match error {
            AuthoringEditError::InvalidStableId {
                id,
                reason: StableIdRefusal::ReservedCharacter(character),
            } => StableIdEditError::Reserved { id, character },
            AuthoringEditError::InvalidStableId { id, .. } => StableIdEditError::Malformed { id },
            AuthoringEditError::StableIdCollision { id, document } => match document {
                Some(catalog) => StableIdEditError::InCatalog {
                    id: id.to_string(),
                    catalog: self.display(&catalog),
                },
                None => StableIdEditError::InUse { id: id.to_string() },
            },
            AuthoringEditError::UnknownStableId { id } => StableIdEditError::Unknown { id },
            AuthoringEditError::AmbiguousStableId { id } => {
                StableIdEditError::Ambiguous { id: id.to_string() }
            }
            AuthoringEditError::MalformedCatalog { document } => {
                StableIdEditError::CatalogMalformed {
                    catalog: self.display(&document),
                }
            }
            AuthoringEditError::NoEdits => StableIdEditError::Unchanged {
                id: match target {
                    StableIdTarget::Id(id) => id.to_string(),
                    _ => String::new(),
                },
            },
            AuthoringEditError::NoSymbol { document, line, .. }
            | AuthoringEditError::AmbiguousSymbol { document, line, .. } => {
                StableIdEditError::Target {
                    target: format!("{}:{line}", self.display(&document)),
                }
            }
            _ => {
                report_diagnostics(stderr, messages, snapshot.diagnostics().iter())?;
                return Ok(CliError::Diagnostics);
            }
        };
        Ok(CliError::StableIdEdit(refusal))
    }
}
