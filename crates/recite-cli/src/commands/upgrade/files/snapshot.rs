#[cfg(target_os = "linux")]
use std::fs::File;
use std::fs::Metadata;
use std::hash::{Hash, Hasher};
#[cfg(target_os = "linux")]
use std::io;
use std::path::Path;

use same_file::Handle;
#[cfg(target_os = "linux")]
use tempfile::NamedTempFile;

use super::{Source, UpgradeRefusal, same_metadata};
#[cfg(target_os = "linux")]
use super::{parent, protection, replacement_io};
use crate::error::CliError;

// The pinned same-file Handle hashes its file key (device/inode or volume/index).
// Retain the key bytes instead of a shortened hash or a live descriptor.
#[derive(Default, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::commands) struct FileIdentity(Vec<u8>);

impl FileIdentity {
    pub(in crate::commands) fn read(handle: &Handle) -> Self {
        let mut key = Self::default();
        handle.hash(&mut key);
        key
    }
}

impl Hasher for FileIdentity {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    fn finish(&self) -> u64 {
        0
    }
}

/// Identity, access and contents recorded by a batch plan without holding its file bytes.
pub(in crate::commands) struct Snapshot {
    identity: FileIdentity,
    metadata: Metadata,
    digest: blake3::Hash,
    #[cfg(windows)]
    dacl: Option<std::ffi::OsString>,
    #[cfg(target_os = "linux")]
    access: Option<protection::linux::Access>,
}

#[cfg(not(target_os = "linux"))]
pub(in crate::commands) struct Replacement;

#[cfg(target_os = "linux")]
pub(in crate::commands) struct Replacement(pub(super) Option<Snapshot>);

#[cfg(target_os = "linux")]
impl Replacement {
    pub(in crate::commands) fn still_published(&self, path: &Path) -> bool {
        self.0
            .as_ref()
            .is_some_and(|expected| expected.matches_displaced(path))
    }
}

impl Snapshot {
    #[cfg(target_os = "linux")]
    pub(in crate::commands) fn staged(file: &File, bytes: &[u8]) -> io::Result<Self> {
        let handle = Handle::from_file(file.try_clone()?)?;
        Ok(Self {
            identity: FileIdentity::read(&handle),
            metadata: file.metadata()?,
            digest: blake3::hash(bytes),
            access: Some(protection::linux::Access::read(file)?),
        })
    }

    #[cfg(any(windows, target_os = "linux"))]
    pub(super) fn matches_displaced(&self, path: &Path) -> bool {
        Source::read(path).is_ok_and(|source| {
            source.metadata.modified().ok() == self.metadata.modified().ok()
                && source.metadata.permissions() == self.metadata.permissions()
                && self.verify_contents_and_access(&source).is_ok()
                && source.recheck().is_ok()
        })
    }

    pub(in crate::commands) fn identity(&self) -> &FileIdentity {
        &self.identity
    }

    /// Test the actual sibling's access controls before publishing a batch.
    pub(in crate::commands) fn check_stage_access(&self, path: &Path) -> Result<(), CliError> {
        #[cfg(target_os = "linux")]
        if let Some(access) = &self.access {
            let failed = |error| replacement_io(path, error);
            let stage = NamedTempFile::new_in(parent(path)).map_err(failed)?;
            access.apply(stage.as_file()).map_err(failed)?;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = path;
        Ok(())
    }

    pub(in crate::commands) fn verify(&self, source: &Source<'_>) -> Result<(), CliError> {
        if !same_metadata(&source.metadata, &self.metadata) {
            return Err(UpgradeRefusal::Changed.at(source.path));
        }
        self.verify_contents_and_access(source)
    }

    // Creating a rollback hard link changes ctime.
    pub(in crate::commands) fn verify_contents_and_access(
        &self,
        source: &Source<'_>,
    ) -> Result<(), CliError> {
        if FileIdentity::read(&source.handle) != self.identity
            || blake3::hash(source.bytes()) != self.digest
        {
            return Err(UpgradeRefusal::Changed.at(source.path));
        }
        #[cfg(target_os = "linux")]
        if let Some(access) = &self.access {
            access
                .verify(source.handle.as_file())
                .map_err(|_| UpgradeRefusal::Changed.at(source.path))?;
        }
        #[cfg(windows)]
        if let Some(expected) = &self.dacl
            && super::protection::windows::descriptor(source.handle.as_file())
                .as_ref()
                .ok()
                != Some(expected)
        {
            return Err(UpgradeRefusal::Changed.at(source.path));
        }
        Ok(())
    }
}

impl Source<'_> {
    pub(in crate::commands) fn snapshot_text(self) -> Result<Snapshot, CliError> {
        #[cfg(not(windows))]
        return self.snapshot(true);
        #[cfg(windows)]
        {
            super::protection::windows::win_path(self.path)?;
            let access = super::protection::windows::descriptor(self.handle.as_file())
                .map_err(|_| UpgradeRefusal::Protected.at(self.path))?;
            let mut snapshot = self.snapshot(true)?;
            snapshot.dacl = Some(access);
            Ok(snapshot)
        }
    }

    pub(in crate::commands) fn snapshot(self, replace: bool) -> Result<Snapshot, CliError> {
        self.recheck()?;
        #[cfg(target_os = "linux")]
        let access = if replace {
            Some(
                protection::linux::Access::read(self.handle.as_file())
                    .map_err(|error| replacement_io(self.path, error))?,
            )
        } else {
            None
        };
        #[cfg(not(target_os = "linux"))]
        let _ = replace;
        Ok(Snapshot {
            identity: FileIdentity::read(&self.handle),
            metadata: self.metadata,
            digest: blake3::hash(&self.bytes),
            #[cfg(windows)]
            dacl: None,
            #[cfg(target_os = "linux")]
            access,
        })
    }
}
