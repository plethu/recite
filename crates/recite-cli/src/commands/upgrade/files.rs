use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::Path;

use same_file::Handle;
use tempfile::NamedTempFile;

use super::UpgradeRefusal;
use crate::error::CliError;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Publication {
    Unchanged,
    Create,
    Replace,
}

pub(super) struct Source<'a> {
    path: &'a Path,
    handle: Handle,
    metadata: Metadata,
    bytes: Vec<u8>,
}

impl<'a> Source<'a> {
    pub(super) fn read(path: &'a Path) -> Result<Self, CliError> {
        let (mut handle, metadata) = open_regular(path)?
            .ok_or_else(|| read_error(path, io::Error::from(io::ErrorKind::NotFound)))?;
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
        Ok(Self {
            path,
            handle,
            metadata,
            bytes,
        })
    }

    pub(super) fn bytes(&self) -> &[u8] {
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
        let parent = parent(path);
        if !fs::metadata(parent)
            .map_err(|error| write_error(parent, error))?
            .is_dir()
        {
            return Err(write_error(
                parent,
                io::Error::from(io::ErrorKind::NotADirectory),
            ));
        }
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
        *handle == self.handle
            && metadata.len() == self.metadata.len()
            && metadata.modified().ok() == self.metadata.modified().ok()
            && metadata.permissions() == self.metadata.permissions()
    }

    pub(super) fn publish(
        &self,
        path: &Path,
        action: Publication,
        bytes: &[u8],
    ) -> Result<(), CliError> {
        let mut stage =
            NamedTempFile::new_in(parent(path)).map_err(|error| write_error(path, error))?;
        stage
            .write_all(bytes)
            .map_err(|error| write_error(path, error))?;
        if action == Publication::Replace {
            stage
                .as_file()
                .set_permissions(self.metadata.permissions())
                .map_err(|error| write_error(path, error))?;
        }
        stage
            .as_file()
            .sync_all()
            .map_err(|error| write_error(path, error))?;
        self.recheck()?;
        match action {
            Publication::Create => stage.persist_noclobber(path),
            Publication::Replace => stage.persist(path),
            Publication::Unchanged => return Ok(()),
        }
        .map_err(|failure| {
            if action == Publication::Create && failure.error.kind() == io::ErrorKind::AlreadyExists
            {
                UpgradeRefusal::OutputConflict.at(path)
            } else {
                write_error(path, failure.error)
            }
        })?;
        Ok(())
    }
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
    let file = open_file(path).map_err(|error| read_error(path, error))?;
    let metadata = file.metadata().map_err(|error| read_error(path, error))?;
    if !metadata.is_file() {
        return Err(UpgradeRefusal::NotRegular.at(path));
    }
    let handle = Handle::from_file(file).map_err(|error| read_error(path, error))?;
    Ok(Some((handle, metadata)))
}

#[cfg(unix)]
fn open_file(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, open};

    // A file swapped in after symlink_metadata could be a symlink or FIFO.
    open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(io::Error::from)
}

#[cfg(windows)]
fn open_file(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

    File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(any(unix, windows)))]
fn open_file(path: &Path) -> io::Result<File> {
    File::open(path)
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
