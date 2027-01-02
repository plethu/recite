use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use recite_config::{ProjectDiscoveryError, ProjectDiscoveryReport, discover_project};
use recite_core::compiled::{
    ContentFingerprint, DialogueRef, FlatDialogue, canonical_source_fingerprint,
    project_source_candidates,
};
use recite_core::schema::SchemaSource;

use super::batch::Batch;
use crate::commands::project::upgrade;
use crate::commands::project_files::ProjectFiles;
use crate::error::{CliError, SchemaSourceRefusal};
use crate::fs::{display_path, resolve_project_path};
use crate::i18n::{Messages, MsgId};

pub(super) fn run(
    schema_source: Option<&Path>,
    dry_run: bool,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let directory = fs::canonicalize(".").map_err(|source| CliError::Read {
        path: PathBuf::from("."),
        source,
    })?;
    match discover_project(&directory) {
        Ok(discovery) => project(&discovery, schema_source, dry_run, stderr, messages),
        Err(ProjectDiscoveryError::NotFound { .. }) => {
            if let Some(path) = schema_source {
                return Err(CliError::SchemaSource {
                    path: path.to_owned(),
                    refusal: SchemaSourceRefusal::Unneeded,
                });
            }
            binary_folder(&directory, dry_run, stderr, messages)
        }
        Err(source) => Err(CliError::ProjectDiscovery { source }),
    }
}

fn project(
    discovery: &ProjectDiscoveryReport,
    schema_source: Option<&Path>,
    dry_run: bool,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let project = ProjectFiles::from_report(discovery, &[], stderr, messages)?;
    let schema_source = schema_source
        .map(Path::to_owned)
        .or_else(|| discover_schema(&project));
    let text = upgrade::plan_files(&project, discovery, schema_source, stderr, messages)?;
    let fingerprints: BTreeMap<_, _> = project
        .documents
        .iter()
        .map(|(name, source)| {
            (
                project.root.join(name),
                canonical_source_fingerprint(source),
            )
        })
        .collect();
    let assets = project
        .scenes
        .iter()
        .map(|scene| resolve_project_path(&project.root, &scene.asset));
    let batch = Batch::plan(&project.root, assets, |asset, path| {
        stale(asset, path, &project.root, &fingerprints)
    })?;
    batch.run(Some(&text), dry_run, stderr, messages)
}

fn binary_folder(
    directory: &Path,
    dry_run: bool,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let read_error = |source| CliError::Read {
        path: directory.to_owned(),
        source,
    };
    let candidates = fs::read_dir(directory)
        .map_err(read_error)?
        .map(|entry| entry.map(|entry| entry.path()).map_err(read_error))
        .filter(|path| {
            path.as_ref().map_or(true, |path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("recitec"))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if candidates.is_empty() {
        writeln!(
            stderr,
            "{}",
            messages.text(MsgId::CliAssetUpgradeNoCandidates)
        )?;
        return Ok(());
    }
    Batch::plan(directory, candidates, |_, _| false)?.run(None, dry_run, stderr, messages)
}

fn stale(
    asset: &FlatDialogue<'_>,
    path: &Path,
    root: &Path,
    current: &BTreeMap<PathBuf, ContentFingerprint>,
) -> bool {
    let sources = DialogueRef::from(asset).sources();
    sources.len() != current.len()
        || sources.iter().any(|row| {
            row.map_or(true, |row| {
                project_source_candidates(root, path, row.path)
                    .iter()
                    .find_map(|key| current.get(key))
                    .is_none_or(|fingerprint| {
                        fingerprint.algorithm().as_str() != row.algorithm
                            || fingerprint.digest().as_bytes() != row.digest
                    })
            })
        })
}

fn discover_schema(project: &ProjectFiles) -> Option<PathBuf> {
    let schema = project.schema.as_ref()?;
    if schema
        .producer_metadata
        .as_ref()
        .and_then(|metadata| metadata.producer.as_ref())
        .is_some_and(|producer| producer.kind() != "standalone")
    {
        return None;
    }
    let json = project.schema_path.as_ref()?;
    let actual = local_file(json, &project.root)?;
    let directory = actual.parent()?;
    let name = actual.file_name()?.to_str()?.strip_suffix(".schema.json")?;
    let directories = std::iter::once(directory).chain(
        directory
            .ends_with("generated")
            .then(|| directory.parent())
            .flatten(),
    );
    let fingerprint = schema.canonical_fingerprint();
    let matching = directories
        .flat_map(|dir| {
            [
                dir.join(format!("{name}.toml")),
                dir.join(format!("{name}.schema.toml")),
            ]
        })
        .filter_map(|candidate| {
            let path = local_file(&candidate, &project.root)?;
            let text = recite_core::read_text(&path).ok()?;
            let (source, _) = SchemaSource::load_str(display_path(&path), &text)
                .into_result()
                .ok()?;
            (source.schema_fingerprint() == fingerprint).then_some(path)
        })
        .collect::<Vec<_>>();
    match matching.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

fn local_file(path: &Path, root: &Path) -> Option<PathBuf> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let actual = fs::canonicalize(path).ok()?;
    actual.starts_with(root).then_some(actual)
}
