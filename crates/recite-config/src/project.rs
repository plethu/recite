//! Shared project manifest discovery and deterministic source enumeration.
//!
//! This module owns the path and filesystem contract used by authoring clients.
//! It deliberately does not parse dialogue or speak an editor protocol; those
//! concerns remain in the compiler and LSP crates respectively.

mod check;
mod deprecated;
mod diagnostics;
mod enumerate;
mod glob;
mod incomplete;
mod manifest;
mod schema;
mod selection;
mod starter;

/// Portable UTF-8 byte limit per file or directory name in a generated project.
pub const MAX_PROJECT_NAME_BYTES: usize = 255;

pub use starter::{StarterProjectError, create_starter_project, starter_files, starter_slug};

pub use check::{DeclaredSchema, ProjectCheck};
pub use schema::{LoadedProjectSchema, ProjectSchemaError};

pub use diagnostics::{DiscoveryDiagnostic, ProjectDiscoveryError};
pub use enumerate::{
    Coverage, DiscoveredDocument, DiscoveredRoot, allows_unscoped_source_path,
    discover_unscoped_sources, is_excluded_source_name,
};
pub use glob::GlobPattern;
pub use incomplete::Incomplete;
pub use manifest::{
    PROJECT_MANIFEST_FILE, PROJECT_MANIFEST_FORMAT_VERSION, ProjectDiscoveryReport, ProjectFiles,
    ProjectManifest, discover_project, find_project_root, project_format,
};
pub use recite_core::{DocumentKey, DocumentKeyError};
pub use selection::DiscoveredFile;

#[cfg(feature = "host")]
mod settings;
#[cfg(feature = "host")]
pub use settings::{ProjectSettings, ProjectSettingsError};

fn project_relative_key(project_root: &std::path::Path, path: &std::path::Path) -> Option<String> {
    let relative = path.strip_prefix(project_root).ok()?;
    let mut key = String::new();
    for component in relative.components() {
        let component = component.as_os_str().to_str()?;
        if !key.is_empty() {
            key.push('/');
        }
        key.push_str(component);
    }
    Some(key)
}

/// [`project_relative_key`] with any bytes that aren't UTF-8 replaced. It says whether a path could
/// be one the project uses, so only those need a real key.
fn approximate_key(project_root: &std::path::Path, path: &std::path::Path) -> Option<String> {
    let relative = path.strip_prefix(project_root).ok()?;
    let components = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy());
    Some(components.collect::<Vec<_>>().join("/"))
}

#[cfg(test)]
mod tests;
