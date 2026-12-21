use std::fs;
use std::path::{Path, PathBuf};

use crate::error::CliError;

pub(crate) fn reject_output_input_alias(
    output: &Path,
    input_files: &[PathBuf],
) -> Result<(), CliError> {
    let Some(output) = canonical_output_path(output) else {
        return Ok(());
    };

    for input in input_files {
        let Ok(input_canonical) = fs::canonicalize(input) else {
            continue;
        };
        if output == input_canonical || same_file::is_same_file(&output, input).unwrap_or(false) {
            return Err(CliError::OutputOverwritesInput {
                output,
                input: input.clone(),
            });
        }
    }

    Ok(())
}

/// Where `output` will be written, with symlinks resolved: the deepest existing ancestor is
/// canonicalised and the missing rest appended, so the answer does not depend on whether the
/// output's directories exist yet.
pub(super) fn canonical_output_path(output: &Path) -> Option<PathBuf> {
    let mut existing = output;
    let mut missing = Vec::new();
    loop {
        let candidate = if existing.as_os_str().is_empty() {
            Path::new(".")
        } else {
            existing
        };
        if let Ok(canonical) = fs::canonicalize(candidate) {
            return Some(
                missing
                    .into_iter()
                    .rev()
                    .fold(canonical, |path, name| path.join(name)),
            );
        }
        missing.push(candidate.file_name()?);
        existing = candidate.parent()?;
    }
}

pub(crate) fn display_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub(crate) fn resolve_project_path(project_root: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_owned()
    } else {
        project_root.join(path)
    }
}

/// Whether two paths name one file, which may not be built yet.
pub(crate) fn same_file(left: &Path, right: &Path) -> bool {
    let key = |path: &Path| {
        std::fs::canonicalize(path)
            .or_else(|_| std::path::absolute(path))
            .ok()
    };
    left == right || key(left) == key(right)
}
