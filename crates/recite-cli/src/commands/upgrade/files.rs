use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::Path;

use same_file::Handle;
use tempfile::NamedTempFile;

use super::UpgradeRefusal;
use crate::error::CliError;

mod protection;
mod snapshot;

#[cfg(windows)]
pub(in crate::commands) use protection::windows::TextStage;
pub(in crate::commands) use snapshot::Snapshot;
pub(in crate::commands) use snapshot::{FileIdentity, Replacement};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Publication {
    Unchanged,
    Create,
    Replace,
}

pub(in crate::commands) struct Source<'a> {
    path: &'a Path,
    handle: Handle,
    metadata: Metadata,
    bytes: Vec<u8>,
}

impl<'a> Source<'a> {
    pub(in crate::commands) fn read(path: &'a Path) -> Result<Self, CliError> {
        Self::read_if_present(path)?
            .ok_or_else(|| read_error(path, io::Error::from(io::ErrorKind::NotFound)))
    }

    pub(super) fn read_if_present(path: &'a Path) -> Result<Option<Self>, CliError> {
        let Some((mut handle, metadata)) = open_regular(path)? else {
            return Ok(None);
        };
        let len = input_size(metadata.len()).ok_or_else(|| UpgradeRefusal::TooLarge.at(path))?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len)
            .map_err(|error| read_error(path, io::Error::other(error)))?;
        let mut reader = handle.as_file_mut().take(metadata.len());
        reader
            .read_to_end(&mut bytes)
            .map_err(|error| read_error(path, error))?;
        if bytes.len() != len
            || !at_eof(handle.as_file_mut()).map_err(|error| read_error(path, error))?
        {
            return Err(UpgradeRefusal::Changed.at(path));
        }
        Ok(Some(Self {
            path,
            handle,
            metadata,
            bytes,
        }))
    }

    pub(in crate::commands) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(super) fn plan_output(&self, path: &Path, bytes: &[u8]) -> Result<Publication, CliError> {
        if let Some((mut handle, metadata)) = open_regular(path)? {
            if handle == self.handle {
                return Err(CliError::OutputOverwritesInput {
                    output: path.to_owned(),
                    input: self.path.to_owned(),
                });
            }
            if metadata.len() == bytes.len() as u64
                && matches_bytes(handle.as_file_mut(), bytes)
                    .map_err(|error| read_error(path, error))?
            {
                return Ok(Publication::Unchanged);
            }
            return Err(UpgradeRefusal::OutputConflict.at(path));
        }
        check_staging_directory(parent(path))?;
        Ok(Publication::Create)
    }

    pub(super) fn recheck(&self) -> Result<(), CliError> {
        let changed = || UpgradeRefusal::Changed.at(self.path);
        let (mut current, metadata) = open_regular(self.path)?.ok_or_else(changed)?;
        if !self.matches_snapshot(&current, &metadata)
            || !matches_bytes(current.as_file_mut(), &self.bytes)
                .map_err(|error| read_error(self.path, error))?
        {
            return Err(changed());
        }
        // The path could have been replaced while the original handle was being read.
        let (current, metadata) = open_regular(self.path)?.ok_or_else(changed)?;
        if !self.matches_snapshot(&current, &metadata) {
            return Err(changed());
        }
        Ok(())
    }

    fn matches_snapshot(&self, handle: &Handle, metadata: &Metadata) -> bool {
        *handle == self.handle && same_metadata(metadata, &self.metadata)
    }

    pub(in crate::commands) fn check_replace(&self, dry_run: bool) -> Result<(), CliError> {
        if self.metadata.permissions().readonly() {
            return Err(UpgradeRefusal::Protected.at(self.path));
        }
        check_staging_directory(parent(self.path))?;
        let handle = open_file(self.path, true)
            .and_then(Handle::from_file)
            .map_err(|error| replacement_io(self.path, error))?;
        let metadata = handle
            .as_file()
            .metadata()
            .map_err(|error| replacement_io(self.path, error))?;
        if !self.matches_snapshot(&handle, &metadata) {
            return Err(UpgradeRefusal::Changed.at(self.path));
        }
        #[cfg(all(unix, not(target_os = "linux")))]
        if !protection::check_owner_and_group(&metadata, parent(self.path))
            .map_err(|error| replacement_io(self.path, error))?
        {
            return Err(UpgradeRefusal::Protected.at(self.path));
        }
        #[cfg(target_os = "linux")]
        if dry_run {
            protection::linux::Access::read(self.handle.as_file())
                .map_err(|error| replacement_io(self.path, error))?;
            protection::linux::plan(&metadata, parent(self.path))
                .map_err(|error| replacement_io(self.path, error))?;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = dry_run;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub(in crate::commands) fn replace(self, bytes: &[u8]) -> Result<(), CliError> {
        self.replace_linux(bytes, false).map(|_| ())
    }

    #[cfg(not(windows))]
    pub(in crate::commands) fn replace_text(self, bytes: &[u8]) -> Result<Replacement, CliError> {
        #[cfg(target_os = "linux")]
        return self
            .replace_linux(bytes, true)
            .map(Replacement::from_snapshot);
        #[cfg(not(target_os = "linux"))]
        self.replace(bytes)
            .map(|()| Replacement::from_snapshot(None))
    }

    #[cfg(target_os = "linux")]
    fn replace_linux(self, bytes: &[u8], record: bool) -> Result<Option<Snapshot>, CliError> {
        let path = self.path;
        let failed = |error| replacement_io(path, error);
        let file = self.handle.as_file();
        let access = protection::linux::Access::read(file).map_err(failed)?;
        if !self.matches_snapshot(&self.handle, &file.metadata().map_err(failed)?) {
            return Err(UpgradeRefusal::Changed.at(path));
        }
        let stage = stage_bytes(path, bytes, |file| access.apply(file)).map_err(failed)?;
        self.recheck()?;
        access.verify_replacement(file, &stage).map_err(failed)?;
        let receipt = if record {
            Some(Snapshot::staged(stage.as_file(), bytes).map_err(failed)?)
        } else {
            None
        };
        stage
            .persist(path)
            .map_err(|failure| failed(failure.error))?;

        use rustix::fs::{Mode, OFlags, open};
        if let Ok(directory) = open(
            parent(path),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            let _ = File::from(directory).sync_all();
        }
        Ok(receipt)
    }

    #[cfg(not(target_os = "linux"))]
    pub(in crate::commands) fn replace(self, bytes: &[u8]) -> Result<(), CliError> {
        let path = self.path;
        let mut refusal = None;
        let result = safe_text_file::replace(path, bytes, || {
            refusal = self.recheck_and_close().err();
            if refusal.is_some() {
                Err(safe_text_file::Error::Changed)
            } else {
                Ok(())
            }
        });
        if let Some(error) = refusal {
            return Err(error);
        }
        result.map_err(|error| UpgradeRefusal::Replacement(error).at(path))
    }

    #[cfg(not(target_os = "linux"))]
    fn recheck_and_close(self) -> Result<(), CliError> {
        // ReplaceFileW must run after both the original and recheck handles are closed.
        self.recheck()
    }

    pub(super) fn publish_new(&self, path: &Path, bytes: &[u8]) -> Result<(), CliError> {
        let stage =
            stage_bytes(path, bytes, |_| Ok(())).map_err(|error| write_error(path, error))?;
        self.recheck()?;
        stage.persist_noclobber(path).map_err(|failure| {
            if failure.error.kind() == io::ErrorKind::AlreadyExists {
                UpgradeRefusal::OutputConflict.at(path)
            } else {
                write_error(path, failure.error)
            }
        })?;
        Ok(())
    }
}

fn stage_bytes(
    path: &Path,
    bytes: &[u8],
    prepare: impl FnOnce(&File) -> io::Result<()>,
) -> io::Result<NamedTempFile> {
    let mut stage = NamedTempFile::new_in(parent(path))?;
    prepare(stage.as_file())?;
    stage.write_all(bytes)?;
    stage.as_file().sync_all()?;
    Ok(stage)
}

fn replacement_io(path: &Path, error: io::Error) -> CliError {
    if error.kind() == io::ErrorKind::PermissionDenied {
        UpgradeRefusal::Protected.at(path)
    } else {
        UpgradeRefusal::ReplacementIo(error).at(path)
    }
}

fn same_metadata(current: &Metadata, baseline: &Metadata) -> bool {
    current.len() == baseline.len()
        && current.modified().ok() == baseline.modified().ok()
        && current.permissions() == baseline.permissions()
        && protection::same_access_metadata(current, baseline)
}

fn input_size(len: u64) -> Option<usize> {
    u32::try_from(len).ok()?;
    usize::try_from(isize::try_from(len).ok()?).ok()
}

fn open_regular(path: &Path) -> Result<Option<(Handle, Metadata)>, CliError> {
    let entry = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(read_error(path, error)),
    };
    if !entry.is_file() {
        return Err(UpgradeRefusal::NotRegular.at(path));
    }
    let file = open_file(path, false).map_err(|error| read_error(path, error))?;
    let metadata = file.metadata().map_err(|error| read_error(path, error))?;
    if !metadata.is_file() {
        return Err(UpgradeRefusal::NotRegular.at(path));
    }
    let handle = Handle::from_file(file).map_err(|error| read_error(path, error))?;
    Ok(Some((handle, metadata)))
}

#[cfg(unix)]
fn open_file(path: &Path, write: bool) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, open};

    // A file swapped in after symlink_metadata could be a symlink or FIFO.
    let access = if write {
        OFlags::WRONLY
    } else {
        OFlags::RDONLY
    };
    open(
        path,
        access | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(io::Error::from)
}

#[cfg(windows)]
fn open_file(path: &Path, write: bool) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

    File::options()
        .read(!write)
        .write(write)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(any(unix, windows)))]
fn open_file(path: &Path, write: bool) -> io::Result<File> {
    File::options().read(!write).write(write).open(path)
}

fn matches_bytes(reader: &mut File, bytes: &[u8]) -> io::Result<bool> {
    let mut buffer = [0; 8192];
    for chunk in bytes.chunks(buffer.len()) {
        match reader.read_exact(&mut buffer[..chunk.len()]) {
            Ok(()) if buffer[..chunk.len()] == *chunk => {}
            Ok(()) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    at_eof(reader)
}

fn at_eof(reader: &mut File) -> io::Result<bool> {
    match reader.read_exact(&mut [0]) {
        Ok(()) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(true),
        Err(error) => Err(error),
    }
}

pub(super) fn check_staging_directory(directory: &Path) -> Result<(), CliError> {
    let failed = |error| write_error(directory, error);
    if !fs::metadata(directory).map_err(failed)?.is_dir() {
        return Err(failed(io::ErrorKind::NotADirectory.into()));
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::{Access, AtFlags, CWD, accessat};
        accessat(
            CWD,
            directory,
            Access::WRITE_OK | Access::EXEC_OK,
            AtFlags::EACCESS,
        )
        .map_err(|error| failed(error.into()))?;
    }
    Ok(())
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn read_error(path: &Path, source: io::Error) -> CliError {
    CliError::Read {
        path: path.to_owned(),
        source,
    }
}

fn write_error(path: &Path, source: io::Error) -> CliError {
    CliError::Write {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests;
