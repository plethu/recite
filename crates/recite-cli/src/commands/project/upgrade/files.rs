//! The files an upgrade changes: listed as line diffs on a dry run, otherwise written together.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use recite_compiler::authoring::ProjectUpgrade;
use recite_core::schema::{
    ProjectSchema, export_schema_manifest_json, export_schema_manifest_json_with_producer,
};
use similar::{ChangeTag, TextDiff};

use super::{KeyedTexts, recordings};
use crate::commands::project_files::ProjectFiles;
use crate::diagnostics::report_diagnostics;
use crate::error::CliError;
use crate::fs::{display_path, write_staged_together};
use crate::i18n::{Messages, MsgId};

/// One file whose text the upgrade changes.
pub(super) struct Change {
    path: PathBuf,
    /// The path as the report shows it: relative to the project where it lies inside it.
    shown: String,
    before: String,
    after: String,
}

impl Change {
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn new(path: PathBuf, shown: String, before: String, after: String) -> Self {
        Self {
            path,
            shown,
            before,
            after,
        }
    }
}

/// Every changed file: the standalone schema and the manifest's export of it first, then sources
/// and catalogues in key order, then recording sidecars.
pub(super) fn changes(
    project: &ProjectFiles,
    upgrade: &ProjectUpgrade,
    before: &KeyedTexts,
    schema_source: Option<&Path>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<Vec<Change>, CliError> {
    let mut changes = Vec::new();
    let shown = |path: &Path| display_path(path.trim_prefix(&project.root));
    if let (Some(path), Some(source)) = (schema_source, &upgrade.schema_source) {
        let old = read(path)?;
        let new = source.source_text();
        if old != new {
            changes.push(Change {
                path: path.to_owned(),
                shown: shown(path),
                before: old,
                after: new,
            });
            if let Some(schema_path) = &project.schema_path {
                let exported = export(source.schema(), project.schema.as_ref(), stderr, messages)?;
                changes.push(Change {
                    path: schema_path.clone(),
                    shown: shown(schema_path),
                    before: read(schema_path)?,
                    after: exported,
                });
            }
        }
    }
    let after = upgrade.texts.sources.iter().chain(&upgrade.texts.catalogs);
    for (key, text) in after {
        let old = &before.texts;
        let Some(previous) = old.sources.get(key).or_else(|| old.catalogs.get(key)) else {
            continue;
        };
        if let Some(path) = before.paths.get(key)
            && previous != text
        {
            changes.push(Change {
                path: path.clone(),
                shown: shown(path),
                before: previous.clone(),
                after: text.clone(),
            });
        }
    }
    for sidecar in recordings::changes(project, before, upgrade)? {
        let Some(previous) = sidecar.stored.source else {
            continue;
        };
        changes.push(Change {
            path: sidecar.stored.path,
            shown: sidecar.stored.relative,
            before: previous,
            after: sidecar.after,
        });
    }
    Ok(changes)
}

/// Check the originals without staging text or creating directories.
pub(super) fn preflight(changes: &[Change]) -> Result<Vec<(PathBuf, same_file::Handle)>, CliError> {
    changes
        .iter()
        .map(|change| {
            let path = &change.path;
            let write_error = |source| CliError::Write {
                path: path.clone(),
                source,
            };
            let target = fs::canonicalize(path).map_err(write_error)?;
            let metadata = fs::metadata(&target).map_err(write_error)?;
            if !metadata.is_file() || metadata.permissions().readonly() {
                return Err(write_error(io::ErrorKind::PermissionDenied.into()));
            }
            if read(&target)? != change.before {
                return Err(write_error(io::Error::other(
                    "file changed after upgrade planning",
                )));
            }
            let handle = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&target)
                .map_err(write_error)?;
            let handle = same_file::Handle::from_file(handle).map_err(write_error)?;
            Ok((target, handle))
        })
        .collect()
}

pub(super) fn write(changes: &[Change]) -> Result<(), CliError> {
    let files = changes
        .iter()
        .map(|change| (change.path.as_path(), change.after.as_str()))
        .collect::<Vec<_>>();
    write_staged_together(&files)
}

/// Names each changed file and, on a dry run, the lines that change in it.
pub(super) fn report(
    changes: &[Change],
    dry_run: bool,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    for change in changes {
        let file = change.shown.clone();
        if !dry_run {
            writeln!(
                stderr,
                "{}",
                messages.format(MsgId::CliUpgradeChanged, [("file", file)])
            )?;
            continue;
        }
        writeln!(
            stderr,
            "{}",
            messages.format(MsgId::CliUpgradeWouldChange, [("file", file)])
        )?;
        let diff = TextDiff::from_lines(&change.before, &change.after);
        for line in diff.iter_all_changes() {
            let (sign, number) = match line.tag() {
                ChangeTag::Equal => continue,
                ChangeTag::Delete => ('-', line.old_index()),
                ChangeTag::Insert => ('+', line.new_index()),
            };
            let number = number.map_or(0, |index| index + 1);
            let text = line.value().trim_end_matches(['\n', '\r']);
            writeln!(stderr, "  {number:>4} {sign} {text}")?;
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<String, CliError> {
    recite_core::read_text(path).map_err(|source| CliError::Read {
        path: path.to_owned(),
        source,
    })
}

/// The manifest JSON for the declared schema, kept under the producer the project's schema names.
fn export(
    declared: &ProjectSchema,
    project_schema: Option<&ProjectSchema>,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<String, CliError> {
    let producer = project_schema
        .and_then(|schema| schema.producer_metadata.as_ref())
        .and_then(|metadata| metadata.producer.clone());
    let exported = match producer {
        Some(producer) => export_schema_manifest_json_with_producer(declared, producer),
        None => export_schema_manifest_json(declared),
    };
    exported.or_else(|diagnostics| {
        report_diagnostics(stderr, messages, diagnostics.iter())?;
        Err(CliError::Diagnostics)
    })
}
