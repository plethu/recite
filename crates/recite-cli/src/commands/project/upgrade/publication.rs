use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::files::Change;
use crate::commands::upgrade::{
    UpgradeRefusal,
    files::{FileIdentity, Replacement, Snapshot, Source},
};
use crate::error::CliError;

pub(in crate::commands) struct TextPublication<'a>(Vec<Edit<'a>>);

struct Edit<'a> {
    target: PathBuf,
    original: Snapshot,
    after: &'a str,
    backup: Option<TempDir>,
    #[cfg(windows)]
    stage: Option<crate::commands::upgrade::files::TextStage>,
}

impl<'a> TextPublication<'a> {
    pub(super) fn plan(changes: &'a [Change]) -> Result<Self, CliError> {
        let edits = changes
            .iter()
            .map(|change| {
                let target = fs::canonicalize(&change.path)
                    .map_err(|source| write_error(&change.path, source))?;
                let source = Source::read(&target)?;
                let original = std::str::from_utf8(source.bytes()).map_err(|error| {
                    write_error(&target, io::Error::new(io::ErrorKind::InvalidData, error))
                })?;
                if original.trim_prefix('\u{feff}') != change.before {
                    return Err(UpgradeRefusal::Changed.at(&target));
                }
                source.check_replace(true)?;
                let original = source.snapshot_text()?;
                Ok(Edit {
                    target,
                    original,
                    after: &change.after,
                    backup: None,
                    #[cfg(windows)]
                    stage: None,
                })
            })
            .collect::<Result<_, CliError>>()?;
        Ok(Self(edits))
    }

    pub(in crate::commands) fn targets(&self) -> impl Iterator<Item = (&PathBuf, &FileIdentity)> {
        self.0
            .iter()
            .map(|edit| (&edit.target, edit.original.identity()))
    }

    /// Make private rollback links before publishing any asset. A copy would risk losing ACLs.
    pub(in crate::commands) fn prepare(&mut self) -> Result<(), CliError> {
        for edit in &mut self.0 {
            let target = &edit.target;
            let failed = |source| write_error(target, source);
            let source = Source::read(target)?;
            edit.original.verify(&source)?;
            #[cfg(not(windows))]
            edit.original.check_stage_access(target)?;
            #[cfg(windows)]
            {
                edit.stage = Some(crate::commands::upgrade::files::TextStage::prepare(
                    &source,
                )?);
            }
            let staging = tempfile::Builder::new();
            #[cfg(unix)]
            let staging = {
                let mut staging = staging;
                use std::os::unix::fs::PermissionsExt;
                staging.permissions(fs::Permissions::from_mode(0o700));
                staging
            };
            let dir = staging
                .tempdir_in(
                    target
                        .parent()
                        .ok_or_else(|| failed(io::ErrorKind::NotADirectory.into()))?,
                )
                .map_err(failed)?;
            let backup = dir.path().join("original");
            link_original(target, &backup)?;
            let source = Source::read(target)?;
            edit.original.verify_contents_and_access(&source)?;
            let saved = same_file::Handle::from_path(&backup).map_err(failed)?;
            if &FileIdentity::read(&saved) != edit.original.identity() {
                return Err(UpgradeRefusal::Changed.at(target));
            }
            edit.original = source.snapshot_text()?;
            edit.backup = Some(dir);
        }
        Ok(())
    }

    pub(in crate::commands) fn write(self) -> Result<(), CliError> {
        self.write_with(|_| {})
    }

    fn write_with(mut self, mut after_replace: impl FnMut(&Path)) -> Result<(), CliError> {
        let mut receipts = Vec::with_capacity(self.0.len());
        for index in 0..self.0.len() {
            let error = match self.0[index].replace() {
                Ok(receipt) => {
                    receipts.push(receipt);
                    after_replace(&self.0[index].target);
                    continue;
                }
                Err(error) => error,
            };
            let unrestored: Vec<_> = self.0[..index]
                .iter_mut()
                .zip(&receipts)
                .rev()
                .filter_map(|(edit, receipt)| edit.restore(receipt))
                .collect();
            return if unrestored.is_empty() {
                Err(error)
            } else {
                Err(CliError::WriteUnrestored {
                    path: self.0[index].target.clone(),
                    source: io::Error::other(error),
                    backups: unrestored,
                })
            };
        }
        Ok(())
    }
}

impl Edit<'_> {
    fn replace(&mut self) -> Result<Replacement, CliError> {
        let source = Source::read(&self.target)?;
        self.original.verify(&source)?;
        let mut bytes = Vec::new();
        if source.bytes().starts_with("\u{feff}".as_bytes()) {
            bytes.extend_from_slice("\u{feff}".as_bytes());
        }
        bytes.extend_from_slice(self.after.as_bytes());
        #[cfg(not(windows))]
        return source.replace_text(&bytes);
        #[cfg(windows)]
        self.stage
            .take()
            .ok_or_else(|| UpgradeRefusal::Changed.at(&self.target))?
            .publish(source, &bytes)
    }

    fn restore(&mut self, receipt: &Replacement) -> Option<(PathBuf, PathBuf)> {
        let dir = self.backup.take()?;
        if receipt.still_published(&self.target)
            && fs::rename(dir.path().join("original"), &self.target).is_ok()
        {
            None
        } else {
            Some((self.target.clone(), dir.keep().join("original")))
        }
    }
}

pub(super) fn link_original(target: &Path, backup: &Path) -> Result<(), CliError> {
    fs::hard_link(target, backup).map_err(|error| UpgradeRefusal::RollbackLink(error).at(target))
}

fn write_error(path: &Path, source: io::Error) -> CliError {
    CliError::Write {
        path: path.to_owned(),
        source,
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
