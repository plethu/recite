use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::super::diagnostics::{DiscoveryDiagnostic, ProjectDiscoveryError};
use super::super::enumerate::{Coverage, DiscoveredRoot, covers, enumerate_root};
use super::super::glob::{GlobPattern, normalize_relative, validate_relative_pattern};
use super::super::selection::{
    CATALOG_SUFFIX, FIXTURE_SUFFIX, enumerate_selected, literal_base, parse_selection_pattern,
};
use super::search::find_manifest;
use super::{PROJECT_MANIFEST_FORMAT_VERSION, ProjectDiscoveryReport, ProjectManifest};
use recite_core::project::{ProjectFormat, ProjectManifestSource};

pub(super) fn discover_project(
    path: impl AsRef<Path>,
) -> Result<ProjectDiscoveryReport, ProjectDiscoveryError> {
    let (project_root, manifest_path, source_text) = read_manifest(path.as_ref())?;
    discover_source(project_root, manifest_path, &source_text)
}

/// The `[format]` table of the first manifest at or above `path`, read without discovering the
/// project's files.
pub(super) fn project_format(path: &Path) -> Result<ProjectFormat, ProjectDiscoveryError> {
    match read_manifest(path) {
        Ok((_, manifest_path, source_text)) => Ok(load_manifest(&manifest_path, &source_text)?
            .manifest()
            .format
            .clone()),
        Err(ProjectDiscoveryError::NotFound { .. }) => Ok(ProjectFormat::default()),
        Err(error) => Err(error),
    }
}

/// The project root, manifest path and manifest text of the first manifest at or above `path`.
fn read_manifest(path: &Path) -> Result<(PathBuf, PathBuf, String), ProjectDiscoveryError> {
    let (project_root, manifest_path) = find_manifest(path)?;
    let source_text =
        std::fs::read(&manifest_path).map_err(|error| ProjectDiscoveryError::Read {
            path: manifest_path.clone(),
            message: error.to_string(),
        })?;
    let source_text =
        recite_core::decode_text(source_text).map_err(|_| ProjectDiscoveryError::NonUtf8 {
            path: manifest_path.clone(),
        })?;
    Ok((project_root, manifest_path, source_text))
}

/// A manifest parsed and checked for a supported `format_version`.
fn load_manifest(
    manifest_path: &Path,
    source_text: &str,
) -> Result<ProjectManifestSource, ProjectDiscoveryError> {
    let loaded = recite_core::project::ProjectManifest::load_str_with_spans(
        manifest_path.to_string_lossy().into_owned(),
        source_text,
    );
    let source = loaded
        .source
        .ok_or_else(|| ProjectDiscoveryError::Malformed {
            path: manifest_path.to_owned(),
            detail: loaded
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.message.clone())
                .unwrap_or_else(|| "manifest parser returned no source".to_owned()),
            diagnostics: loaded.diagnostics,
        })?;
    match source.manifest().format_version {
        Some(PROJECT_MANIFEST_FORMAT_VERSION) => Ok(source),
        Some(found) => Err(ProjectDiscoveryError::UnsupportedFormatVersion {
            path: manifest_path.to_owned(),
            found,
            expected: PROJECT_MANIFEST_FORMAT_VERSION,
        }),
        None => Err(ProjectDiscoveryError::MissingFormatVersion {
            path: manifest_path.to_owned(),
            expected: PROJECT_MANIFEST_FORMAT_VERSION,
        }),
    }
}

pub(in crate::project) fn discover_source(
    project_root: PathBuf,
    manifest_path: PathBuf,
    source_text: &str,
) -> Result<ProjectDiscoveryReport, ProjectDiscoveryError> {
    let source = load_manifest(&manifest_path, source_text)?;
    let manifest = source.manifest();

    let mut roots = Vec::new();
    for (index, relative) in manifest.discovery.source_roots.iter().enumerate() {
        if let Err(reason) = validate_relative_pattern(relative) {
            return Err(ProjectDiscoveryError::InvalidSourceRoot {
                path: manifest_path,
                root: relative.clone(),
                reason,
            });
        }
        let candidate = project_root.join(relative);
        let canonical = match std::fs::canonicalize(&candidate) {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(ProjectDiscoveryError::InvalidSourceRoot {
                    path: manifest_path,
                    root: relative.clone(),
                    reason: format!("root does not exist: {error}"),
                });
            }
            Err(error) => {
                return Err(ProjectDiscoveryError::InvalidSourceRoot {
                    path: manifest_path,
                    root: relative.clone(),
                    reason: format!("root cannot be resolved: {error}"),
                });
            }
        };
        if !canonical.starts_with(&project_root) {
            return Err(ProjectDiscoveryError::InvalidSourceRoot {
                path: manifest_path,
                root: relative.clone(),
                reason: "root resolves outside the project".to_owned(),
            });
        }
        if !canonical.is_dir() {
            return Err(ProjectDiscoveryError::InvalidSourceRoot {
                path: manifest_path,
                root: relative.clone(),
                reason: "root is not a directory".to_owned(),
            });
        }
        if roots
            .iter()
            .any(|root: &DiscoveredRoot| root.path() == canonical)
        {
            return Err(ProjectDiscoveryError::DuplicateRoot {
                path: canonical,
                manifest: manifest_path,
            });
        }
        roots.push(DiscoveredRoot {
            index,
            relative: normalize_relative(relative),
            path: canonical,
        });
    }

    let mut excludes = Vec::new();
    let mut normalized_excludes = Vec::new();
    for pattern in &manifest.discovery.excludes {
        if let Err(reason) = validate_relative_pattern(pattern) {
            return Err(ProjectDiscoveryError::InvalidExclude {
                path: manifest_path,
                pattern: pattern.clone(),
                reason,
            });
        }
        let pattern = normalize_relative(pattern);
        excludes.push(GlobPattern::parse(&pattern).map_err(|reason| {
            ProjectDiscoveryError::InvalidExclude {
                path: manifest_path.clone(),
                pattern: pattern.clone(),
                reason,
            }
        })?);
        normalized_excludes.push(pattern);
    }

    let mut catalog_patterns = Vec::new();
    for pattern in &manifest.discovery.catalogs {
        let invalid = |reason| ProjectDiscoveryError::InvalidCatalog {
            path: manifest_path.clone(),
            pattern: pattern.clone(),
            reason,
        };
        validate_relative_pattern(pattern).map_err(invalid)?;
        let normalized = normalize_relative(pattern);
        let glob =
            parse_selection_pattern(&normalized, CATALOG_SUFFIX, "catalogue").map_err(invalid)?;
        catalog_patterns.push((normalized, glob));
    }
    let mut fixture_patterns = Vec::new();
    for pattern in &manifest.discovery.fixtures {
        let invalid = |reason| ProjectDiscoveryError::InvalidFixture {
            path: manifest_path.clone(),
            pattern: pattern.clone(),
            reason,
        };
        validate_relative_pattern(pattern).map_err(invalid)?;
        let normalized = normalize_relative(pattern);
        let glob =
            parse_selection_pattern(&normalized, FIXTURE_SUFFIX, "fixture").map_err(invalid)?;
        fixture_patterns.push((normalized, glob));
    }
    // An exclude that covers a root or a catalogue base would silently empty it.
    let starts = roots
        .iter()
        .map(|root| ("source root", root.relative().to_owned()))
        .chain(
            catalog_patterns
                .iter()
                .map(|(source, _)| ("catalogue pattern base", literal_base(source))),
        )
        .chain(
            fixture_patterns
                .iter()
                .map(|(source, _)| ("fixture pattern base", literal_base(source))),
        )
        .filter(|(_, start)| !start.is_empty() && start != ".");
    for (kind, start) in starts {
        if let Some((pattern, _)) = normalized_excludes
            .iter()
            .zip(&excludes)
            .find(|(_, glob)| covers(glob, &start))
        {
            return Err(ProjectDiscoveryError::InvalidExclude {
                path: manifest_path,
                pattern: pattern.clone(),
                reason: format!("covers the {kind} `{start}`, which would then select nothing"),
            });
        }
    }

    let mut diagnostics = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        if let Some(owner) = roots[..index].iter().find(|earlier| {
            root.path().starts_with(earlier.path()) || earlier.path().starts_with(root.path())
        }) {
            diagnostics.push(DiscoveryDiagnostic::OverlappingRoot {
                path: root.path().to_owned(),
                owner: owner.path().to_owned(),
            });
        }
    }

    let mut documents = Vec::new();
    let mut seen = BTreeMap::new();
    for root in &roots {
        enumerate_root(
            &project_root,
            root,
            &excludes,
            &mut documents,
            &mut diagnostics,
            &mut seen,
        );
    }
    documents.sort_by(|left, right| left.key().cmp(right.key()));
    let catalogs = enumerate_selected(
        &project_root,
        &catalog_patterns,
        CATALOG_SUFFIX,
        &excludes,
        &mut diagnostics,
    );
    diagnostics.sort_by_key(ToString::to_string);
    let coverage = if diagnostics
        .iter()
        .any(|diagnostic| !diagnostic.is_warning())
    {
        Coverage::Partial
    } else {
        Coverage::Complete
    };

    Ok(ProjectDiscoveryReport {
        manifest: ProjectManifest {
            project_root,
            manifest_path,
            source,
            roots,
            excludes: normalized_excludes,
            exclude_patterns: excludes,
            catalogs: catalog_patterns,
            fixtures: fixture_patterns,
        },
        documents,
        catalogs,
        diagnostics,
        coverage,
    })
}
