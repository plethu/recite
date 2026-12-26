//! The dialogue sources one command reads, keyed the way the project keys them.
//!
//! Inside a project, every source is keyed by its project-relative slash path, so a
//! cross-file target such as `src/objects.recite::objects` resolves the same way whether the author
//! passes `src`, `.`, an absolute path or a single file, and from any working directory. Validation
//! also reads the project's other sources as context and reports only the named files. Outside a
//! project, keys keep each command's established form. Diagnostics are moved back from keys to
//! paths relative to the working directory before anyone sees them.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use recite_compiler::compile::CompileInput;
use recite_config::{
    DiscoveredDocument, Incomplete, ProjectDiscoveryReport, ProjectSchemaError, discover_project,
};
use recite_core::Diagnostic;

use super::inputs::{collect_input_files, common_path_prefix, compile_path_root};
use super::paths::{canonical_output_path, display_path};
use crate::error::CliError;

/// How sources are keyed when no project contains them.
#[derive(Clone, Copy)]
pub(crate) enum LooseKeys<'a> {
    /// As the author typed the path.
    AsTyped,
    /// Relative to the directory shared by the inputs and the compiled output.
    OutputRoot(&'a Path),
    /// Relative to the directory the inputs share.
    CommonDirectory,
}

pub(crate) struct SourceSet {
    /// The sources the command acts on, in path order.
    pub(crate) named: Vec<KeyedSource>,
    project: Option<ProjectDiscoveryReport>,
    display: BTreeMap<String, String>,
    /// The canonical directory the source keys are relative to, when they share one.
    key_root: Option<PathBuf>,
}

pub(crate) struct KeyedSource {
    pub(crate) path: PathBuf,
    pub(crate) key: String,
    pub(crate) source: String,
}

impl KeyedSource {
    fn discovered(document: &DiscoveredDocument) -> Self {
        Self {
            path: document.path().to_owned(),
            key: document.key().as_str().to_owned(),
            source: document.text().to_owned(),
        }
    }

    pub(crate) fn compile_input(&self) -> CompileInput {
        CompileInput::new(self.key.clone(), self.source.clone())
    }
}

impl SourceSet {
    /// Read the named paths, or with none the sources of the project at the working directory.
    pub(crate) fn read(paths: &[PathBuf], loose: LooseKeys<'_>) -> Result<Self, CliError> {
        if paths.is_empty() {
            return Self::project_sources();
        }
        let files = collect_input_files(paths)?;
        let canonical = canonical_paths(&files)?;
        if let Some((project, root)) = containing_project(&files[0], &canonical) {
            let (files, canonical) = project_inputs(paths, files, canonical, &project, &root);
            if files.is_empty() {
                return Err(CliError::NoInputs);
            }
            return Self::in_project(files, &canonical, project, &root);
        }
        let root = loose_root(&files, &canonical, loose);
        let keys = loose_keys(&files, &canonical, root.as_deref());
        let named = read_keyed(files.into_iter().zip(keys))?;
        Ok(Self::new(named, None, root))
    }

    fn project_sources() -> Result<Self, CliError> {
        let project = super::here::project_here()?;
        let named = project
            .files()?
            .documents()
            .iter()
            .map(KeyedSource::discovered)
            .collect::<Vec<_>>();
        if named.is_empty() {
            return Err(CliError::NoInputs);
        }
        let root = fs::canonicalize(project.manifest().project_root()).ok();
        Ok(Self::new(named, Some(project), root))
    }

    fn in_project(
        files: Vec<PathBuf>,
        canonical: &[PathBuf],
        project: ProjectDiscoveryReport,
        root: &Path,
    ) -> Result<Self, CliError> {
        let keys = canonical
            .iter()
            .map(|path| project_key(root, path))
            .collect::<Vec<_>>();
        let named = read_keyed(files.into_iter().zip(keys))?;
        Ok(Self::new(named, Some(project), Some(root.to_owned())))
    }

    /// The project's other sources, so references into them resolve.
    ///
    /// # Errors
    /// When one can't be read, since a reference into it would look broken.
    pub(crate) fn context(&self) -> Result<Vec<KeyedSource>, CliError> {
        let Some(project) = &self.project else {
            return Ok(Vec::new());
        };
        let named = self
            .named
            .iter()
            .map(|source| source.key.as_str())
            .collect::<BTreeSet<_>>();
        Ok(project
            .files()?
            .documents()
            .iter()
            .filter(|document| !named.contains(document.key().as_str()))
            .map(KeyedSource::discovered)
            .collect())
    }

    fn new(
        named: Vec<KeyedSource>,
        project: Option<ProjectDiscoveryReport>,
        key_root: Option<PathBuf>,
    ) -> Self {
        let discovered = project.iter().flat_map(|project| {
            project
                .files()
                .unwrap_or_else(Incomplete::into_readable)
                .documents()
        });
        let display = discovered
            .map(|document| (document.key().as_str().to_owned(), document.path()))
            .chain(
                named
                    .iter()
                    .map(|source| (source.key.clone(), source.path.as_path())),
            )
            .map(|(key, path)| (key, shown_path(path)))
            .collect();
        Self {
            named,
            project,
            display,
            key_root,
        }
    }

    /// The compiled asset's ID: `output` relative to the directory the source keys share, as a
    /// project build names its targets, else its file name. It never depends on where the
    /// project sits on disk, so saves keyed to the asset survive a rebuild elsewhere.
    pub(crate) fn asset_id(&self, output: &Path) -> String {
        canonical_output_path(output)
            .zip(self.key_root.as_deref())
            .and_then(|(output, root)| output.strip_prefix(root).ok().map(display_path))
            .filter(|id| !id.is_empty())
            .or_else(|| {
                output
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| display_path(output))
    }

    /// The schema the project declares, as a path to read.
    fn declared_schema(&self) -> Result<Option<PathBuf>, ProjectSchemaError> {
        self.project
            .as_ref()
            .map_or(Ok(None), |project| project.manifest().schema_path())
    }

    /// The schema a command checks against: the one passed, or else the project's. The second
    /// value is the project's schema when an explicit one differs from it, for a warning.
    ///
    /// # Errors
    /// When the project's schema is needed and its path is refused.
    pub(crate) fn effective_schema(
        &self,
        explicit: Option<&Path>,
    ) -> Result<SchemaChoice, CliError> {
        let declared = self.declared_schema();
        let Some(explicit) = explicit else {
            return Ok(SchemaChoice {
                path: declared.map_err(|source| CliError::ProjectSchema { source })?,
                differs_from: None,
            });
        };
        Ok(SchemaChoice {
            path: Some(explicit.to_owned()),
            differs_from: declared
                .ok()
                .flatten()
                .filter(|declared| !same_file(explicit, declared)),
        })
    }

    pub(crate) fn named_paths(&self) -> Vec<PathBuf> {
        self.named
            .iter()
            .map(|source| source.path.clone())
            .collect()
    }

    pub(crate) fn named_inputs(&self) -> Vec<CompileInput> {
        self.named.iter().map(KeyedSource::compile_input).collect()
    }

    pub(crate) fn is_named(&self, key: &str) -> bool {
        self.named.iter().any(|source| source.key == key)
    }

    /// Replace source keys in diagnostics with the paths the author can open from here.
    pub(crate) fn relocate(&self, diagnostics: &mut [Diagnostic]) {
        let shown = |file: &mut String| {
            if let Some(path) = self.display.get(file.as_str()) {
                file.clone_from(path);
            }
        };
        for diagnostic in diagnostics {
            shown(&mut diagnostic.span.file);
            for related in &mut diagnostic.related {
                shown(&mut related.span.file);
            }
            for related in &mut diagnostic.related_presentations {
                shown(&mut related.span.file);
            }
        }
    }
}

pub(crate) struct SchemaChoice {
    pub(crate) path: Option<PathBuf>,
    /// The project's declared schema, when the explicit one is a different file.
    pub(crate) differs_from: Option<PathBuf>,
}

fn same_file(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

fn canonical_paths(files: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    files
        .iter()
        .map(|path| {
            fs::canonicalize(path).map_err(|source| CliError::Read {
                path: path.clone(),
                source,
            })
        })
        .collect()
}

/// Inside a project a walked directory skips what discovery excludes (built-in names and the
/// manifest's `excludes`), judged where the file sits as well as where a symlink points. Source
/// roots do not narrow it, because the author named the directory, and kept files are read
/// normally so their errors still surface. A named file is always read.
fn project_inputs(
    paths: &[PathBuf],
    files: Vec<PathBuf>,
    canonical: Vec<PathBuf>,
    project: &ProjectDiscoveryReport,
    root: &Path,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let manifest = project.manifest();
    files
        .into_iter()
        .zip(canonical)
        .filter(|(file, canonical)| {
            let location = file
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok())
                .zip(file.file_name())
                .map(|(parent, name)| parent.join(name));
            paths.contains(file)
                || ![location.as_deref(), Some(canonical.as_path())]
                    .into_iter()
                    .flatten()
                    .any(|path| manifest.is_excluded(&project_key(root, path)))
        })
        .unzip()
}

/// The nearest project above the first source, when every source lies inside it. A malformed
/// manifest is left to the project commands; plain source commands keep working without it.
fn containing_project(
    first: &Path,
    canonical: &[PathBuf],
) -> Option<(ProjectDiscoveryReport, PathBuf)> {
    let start = if first.is_dir() {
        first
    } else {
        first.parent().unwrap_or(first)
    };
    let start = if start.as_os_str().is_empty() {
        Path::new(".")
    } else {
        start
    };
    let project = discover_project(start).ok()?;
    let root = fs::canonicalize(project.manifest().project_root()).ok()?;
    canonical
        .iter()
        .all(|path| path.starts_with(&root))
        .then_some((project, root))
}

fn project_key(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map_or_else(|_| display_path(path), display_path)
}

fn loose_root(files: &[PathBuf], canonical: &[PathBuf], loose: LooseKeys<'_>) -> Option<PathBuf> {
    match loose {
        LooseKeys::AsTyped => None,
        LooseKeys::OutputRoot(output) => compile_path_root(output, files),
        LooseKeys::CommonDirectory => canonical
            .iter()
            .filter_map(|path| path.parent().map(Path::to_owned))
            .reduce(|left, right| common_path_prefix(&left, &right).unwrap_or_default()),
    }
}

fn loose_keys(files: &[PathBuf], canonical: &[PathBuf], root: Option<&Path>) -> Vec<String> {
    files
        .iter()
        .zip(canonical)
        .map(|(file, canonical)| {
            root.and_then(|root| canonical.strip_prefix(root).ok())
                .map(display_path)
                .filter(|key| !key.is_empty())
                .unwrap_or_else(|| display_path(file))
        })
        .collect()
}

fn read_keyed(
    files: impl IntoIterator<Item = (PathBuf, String)>,
) -> Result<Vec<KeyedSource>, CliError> {
    files
        .into_iter()
        .map(|(path, key)| {
            let source = recite_core::read_text(&path).map_err(|source| CliError::Read {
                path: path.clone(),
                source,
            })?;
            Ok(KeyedSource { path, key, source })
        })
        .collect()
}

/// A path relative to the working directory when it lies below it, without a `./` prefix.
fn shown_path(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    std::env::current_dir()
        .ok()
        .and_then(|cwd| fs::canonicalize(cwd).ok())
        .and_then(|cwd| canonical.strip_prefix(cwd).ok().map(Path::to_owned))
        .filter(|relative| !relative.as_os_str().is_empty())
        .map_or_else(
            || display_path(path.trim_prefix(".")),
            |relative| display_path(&relative),
        )
}
