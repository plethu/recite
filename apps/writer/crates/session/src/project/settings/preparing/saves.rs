//! The `[saves] baseline` a project's saves are compared with.
use crate::FileError;
use recite_build::{Baseline, load_baseline_dialogue};
use recite_compiler::authoring::BuildControl;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Table, TomlError, value};

/// Refuse a release the comparison could not use.
pub(super) fn require_release(root: &Path, release: &str) -> Result<(), FileError> {
    let baseline = Baseline::parse(release, root);
    let reason = match load_baseline_dialogue(root, &baseline, &BuildControl::new()) {
        Ok(Some(_)) => return Ok(()),
        Ok(None) => "It has no scenes to compare.".to_owned(),
        Err(error) => error.to_string(),
    };
    Err(FileError::SavesRelease {
        release: release.to_owned(),
        reason,
    })
}

/// `manifest` naming `release`, otherwise as it was written.
pub(super) fn compare_with(manifest: &str, release: &str) -> Result<String, FileError> {
    let mut document = manifest
        .parse::<DocumentMut>()
        .map_err(|error: TomlError| std::io::Error::other(error))?;
    document
        .entry("saves")
        .or_insert_with(|| Item::Table(Table::new()))["baseline"] = value(release);
    Ok(document.to_string())
}

/// The lines of `named` that `saved` lacks.
pub(super) fn added(saved: &str, named: &str) -> String {
    named
        .lines()
        .filter(|line| !line.is_empty() && !saved.lines().any(|kept| kept == *line))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_of_the_manifest_is_left_as_written() -> Result<(), FileError> {
        let manifest = "# Ours\nformat_version = 1\n\n[[scenes]]\nid = \"a\" # first\n";
        let named = compare_with(manifest, "v1")?;
        assert_eq!(named, format!("{manifest}\n[saves]\nbaseline = \"v1\"\n"));
        assert_eq!(added(manifest, &named), "[saves]\nbaseline = \"v1\"");
        let renamed = compare_with(&named, "v2")?;
        assert_eq!(renamed, named.replace("v1", "v2"));
        assert_eq!(added(&named, &renamed), "baseline = \"v2\"");
        Ok(())
    }
}
