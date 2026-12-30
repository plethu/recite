//! Publish only a reviewed conversion, into a directory that does not yet exist.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Resolve a new Writer destination outside the source folder.
pub fn destination(source: &Path, output: &Path) -> Result<PathBuf, String> {
    let name = output.file_name().ok_or("Name a new destination folder.")?;
    let parent = fs::canonicalize(
        output
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )
    .map_err(|error| format!("Choose an existing parent folder. {error}"))?;
    let source =
        fs::canonicalize(source).map_err(|error| format!("The source is unavailable. {error}"))?;
    if source.is_dir() && parent.starts_with(&source) {
        return Err("Choose a destination outside the source folder.".into());
    }
    let destination = parent.join(name);
    match fs::symlink_metadata(&destination) {
        Ok(_) => Err("That destination already exists. Choose a new folder name.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(destination),
        Err(error) => Err(format!("Cannot check the destination. {error}")),
    }
}

/// Keep a reviewed tree private while preparing it on the destination filesystem.
pub fn workspace(parent: &Path) -> io::Result<tempfile::TempDir> {
    let mut workspace = tempfile::Builder::new();
    workspace.prefix(".recite-conversion-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        workspace.permissions(fs::Permissions::from_mode(0o700));
    }
    workspace.tempdir_in(parent)
}

/// Move a staged tree into place without replacing any existing entry.
/// If the filesystem lacks an exclusive rename, leave the destination untouched.
/// Copying and then rolling back by name could delete a concurrent replacement.
pub fn publish(staged: &Path, output: &Path) -> io::Result<()> {
    renamest::rename_exclusive(staged, output)
}

#[cfg(test)]
mod tests;
