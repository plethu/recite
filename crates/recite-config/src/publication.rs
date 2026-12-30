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

/// Publish a private staged tree in a new directory on the same filesystem.
#[cfg(any(target_os = "linux", target_vendor = "apple"))]
pub fn publish(staged: &Path, output: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, staged, CWD, output, RenameFlags::NOREPLACE).map_err(io::Error::from)
}

/// Publish a private staged tree in a new directory.
#[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
pub fn publish(staged: &Path, output: &Path) -> io::Result<()> {
    fallback::copy(staged, output)
}

#[cfg(any(test, not(any(target_os = "linux", target_vendor = "apple"))))]
mod fallback {
    use super::*;

    pub(super) enum Created {
        Folder(PathBuf),
        File(PathBuf),
    }

    pub(super) fn copy(staged: &Path, output: &Path) -> io::Result<()> {
        let mut created = Vec::new();
        let result = copy_folder(staged, output, &mut created);
        if result.is_err() {
            rollback(created);
        }
        result
    }

    pub(super) fn rollback(created: Vec<Created>) {
        // Never remove a whole tree. A different process may have added its own entries.
        for entry in created.into_iter().rev() {
            let _ = match entry {
                Created::Folder(path) => fs::remove_dir(path),
                Created::File(path) => fs::remove_file(path),
            };
        }
    }

    fn copy_folder(staged: &Path, output: &Path, created: &mut Vec<Created>) -> io::Result<()> {
        fs::create_dir(output)?;
        created.push(Created::Folder(output.to_owned()));
        for entry in fs::read_dir(staged)? {
            let entry = entry?;
            let path = output.join(entry.file_name());
            let kind = entry.file_type()?;
            if kind.is_dir() {
                copy_folder(&entry.path(), &path, created)?;
            } else if kind.is_file() {
                let mut destination = fs::File::create_new(&path)?;
                created.push(Created::File(path));
                io::copy(&mut fs::File::open(entry.path())?, &mut destination)?;
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unexpected converted file type",
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
