use std::fs::Metadata;
use std::hash::{Hash, Hasher};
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
    #[cfg(target_os = "linux")]
    access: Option<protection::linux::Access>,
}

impl Snapshot {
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
        Ok(())
    }
}

impl Source<'_> {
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
            #[cfg(target_os = "linux")]
            access,
        })
    }
}
