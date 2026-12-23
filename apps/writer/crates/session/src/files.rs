//! Checked, durable replacement shared by native Writer frontends.
use crate::FileError;
use atomic_write_file::AtomicWriteFile;
use recite_core::keep_byte_order_mark;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

/// Preserve accepted source and the unapplied field draft before an explicit reload.
pub fn export_recovery(
    path: &Path,
    recovery: &crate::recovery::Recovery,
) -> Result<PathBuf, FileError> {
    let parent = path.parent().ok_or(FileError::Selection)?;
    let mut copy = tempfile::Builder::new()
        .prefix(".recite-recovered-")
        .suffix(".json")
        .tempfile_in(parent)?;
    serde_json::to_writer_pretty(&mut copy, recovery)?;
    copy.as_file().sync_all()?;
    let (_, path) = copy.keep().map_err(|error| error.error)?;
    sync_directory(parent)?;
    Ok(path)
}

/// Writes a new file whole, and its folder when missing. Fails with `AlreadyExists` rather than
/// replace a file.
pub fn create_new(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist_noclobber(path)
        .map_err(|error| error.error)?;
    // The file is in place, so a failed folder sync must not report that nothing was created.
    let _ = sync_directory(parent);
    Ok(())
}

/// How long a save waits on the editor lock before reporting another holder, as a count of short
/// pauses. A process spawned anywhere in Writer, such as an external editor, holds a copy of every
/// open descriptor until it starts its own program, and with it the lock; that lasts well under
/// the quarter second this allows.
const LOCK_PAUSE: Duration = Duration::from_millis(5);
const LOCK_PAUSES: u32 = 50;

fn lock(file: &fs::File) -> Result<(), FileError> {
    let mut pauses = 0;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(fs::TryLockError::WouldBlock) if pauses < LOCK_PAUSES => {
                pauses += 1;
                thread::sleep(LOCK_PAUSE);
            }
            Err(error) => return Err(FileError::Locked(io::Error::other(error))),
        }
    }
}

pub fn read_regular(path: &Path) -> Result<String, FileError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() {
        return Err(FileError::FileKind);
    }
    Ok(recite_core::read_text(path)?)
}

/// Checked replacement shared by manuscript and standalone declaration sources.
pub fn replace_checked(path: &Path, baseline: &str, source: &str) -> Result<(), FileError> {
    replace_checked_with_sync(path, baseline, source, sync_directory)
}

fn replace_checked_with_sync(
    path: &Path,
    baseline: &str,
    source: &str,
    sync: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), FileError> {
    let parent = path.parent().ok_or(FileError::Selection)?;
    let mut lock_name = path.as_os_str().to_owned();
    lock_name.push(".recite-editor.lock");
    let lock_path = PathBuf::from(lock_name);
    let lock_file = OpenOptions::new()
        .write(true)
        .read(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(FileError::Locked)?;
    lock(&lock_file)?;
    let old = read_regular(path)?;
    // A prior replacement may be visible even though its directory sync failed.
    // Converge under the same lock without rewriting or creating another backup.
    if old == source {
        sync(parent)?;
        return Ok(());
    }
    if old != baseline {
        return Err(FileError::Conflict);
    }
    let permissions = fs::metadata(path)?.permissions();
    if permissions.readonly() {
        return Err(
            io::Error::new(io::ErrorKind::PermissionDenied, "Source file is read-only").into(),
        );
    }
    let mut replacement = AtomicWriteFile::open(path)?;
    replacement.as_file().set_permissions(permissions.clone())?;
    replacement.write_all(&keep_byte_order_mark(path, source.as_bytes())?)?;
    // Keep the last observed source even after successful replacement.
    let mut backup = tempfile::Builder::new()
        .prefix(".recite-editor-backup-")
        .tempfile_in(parent)?;
    backup.as_file().set_permissions(permissions)?;
    backup.write_all(&keep_byte_order_mark(path, old.as_bytes())?)?;
    backup.as_file().sync_all()?;
    if read_regular(path)? != baseline {
        return Err(FileError::Conflict);
    }
    backup.keep().map_err(|error| error.error)?;
    replacement.commit().map_err(FileError::Commit)?;
    sync(parent)?;
    Ok(())
}

pub fn sync_directory(parent: &Path) -> io::Result<()> {
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = parent;
    Ok(())
}

#[cfg(test)]
mod tests;
