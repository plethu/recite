use std::fs::Metadata;
use std::path::Path;

use same_file::Handle;
#[cfg(target_os = "linux")]
use tempfile::NamedTempFile;

use super::{Source, UpgradeRefusal, same_metadata};
#[cfg(target_os = "linux")]
use super::{parent, protection, replacement_io};
use crate::error::CliError;

/// Identity, access and contents recorded by a batch plan without holding its file bytes.
pub(in super::super) struct Snapshot {
    handle: Handle,
    metadata: Metadata,
    digest: blake3::Hash,
    #[cfg(target_os = "linux")]
    access: Option<protection::linux::Access>,
}

impl Snapshot {
    pub(in super::super) fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Test the actual sibling's access controls before publishing a batch.
    pub(in super::super) fn check_stage_access(&self, path: &Path) -> Result<(), CliError> {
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

    pub(in super::super) fn verify(&self, source: &Source<'_>) -> Result<(), CliError> {
        if source.handle != self.handle
            || !same_metadata(&source.metadata, &self.metadata)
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
    pub(in super::super) fn snapshot(self, replace: bool) -> Result<Snapshot, CliError> {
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
            handle: self.handle,
            metadata: self.metadata,
            digest: blake3::hash(&self.bytes),
            #[cfg(target_os = "linux")]
            access,
        })
    }
}
