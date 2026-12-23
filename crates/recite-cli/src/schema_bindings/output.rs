//! The files a project's `[bindings]` settings ask for.

use std::fs;
use std::path::{Component, Path, PathBuf};

use recite_config::ProjectManifest;
use recite_core::schema::ProjectSchema;

use super::{BindingsError, unity};
use crate::error::CliError;
use crate::fs::write_staged;

/// A bindings file as the schema says it should be.
pub(crate) struct BindingsFile {
    declared: String,
    path: PathBuf,
    text: String,
}

impl BindingsFile {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The path as recite.project.toml gives it.
    pub(crate) fn declared(&self) -> &str {
        &self.declared
    }

    /// Whether the file on disk matches, ignoring line endings, which git may have changed.
    pub(crate) fn is_current(&self) -> bool {
        fs::read_to_string(&self.path).is_ok_and(|written| written.lines().eq(self.text.lines()))
    }

    /// Leaves a current file alone, so an engine doesn't recompile for nothing.
    pub(crate) fn update(&self) -> Result<bool, CliError> {
        if self.is_current() {
            return Ok(false);
        }
        write_staged(&self.path, self.text.as_bytes())?;
        Ok(true)
    }
}

/// Where `[bindings]` says to write, without generating anything.
pub(crate) fn paths(manifest: &ProjectManifest) -> Vec<PathBuf> {
    let bindings = &manifest.source().manifest().bindings;
    let unity = bindings.unity.iter();
    unity
        .map(|unity| manifest.project_root().join(&unity.path))
        .collect()
}

pub(crate) fn files(
    manifest: &ProjectManifest,
    schema: &ProjectSchema,
) -> Result<Vec<BindingsFile>, BindingsError> {
    let bindings = &manifest.source().manifest().bindings;
    let mut files = Vec::new();
    if let Some(settings) = &bindings.unity {
        files.push(BindingsFile {
            declared: settings.path.clone(),
            path: resolve(manifest.project_root(), &settings.path, "cs")?,
            text: unity(schema, settings.namespace.as_deref())?,
        });
    }
    Ok(files)
}

fn resolve(root: &Path, declared: &str, extension: &'static str) -> Result<PathBuf, BindingsError> {
    let path = Path::new(declared);
    let inside = path
        .components()
        .all(|component| matches!(component, Component::Normal(_) | Component::CurDir));
    if inside && path.extension().is_some_and(|found| found == extension) {
        return Ok(root.join(path));
    }
    Err(BindingsError::Path {
        path: declared.to_owned(),
        extension,
    })
}
