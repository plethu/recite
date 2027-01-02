use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::files::Change;
use crate::commands::upgrade::{
    UpgradeRefusal,
    files::{FileIdentity, Snapshot, Source},
};
use crate::error::CliError;

pub(in crate::commands) struct TextPublication<'a>(Vec<Edit<'a>>);

struct Edit<'a> {
    target: PathBuf,
    original: Snapshot,
    after: &'a str,
    backup: Option<TempDir>,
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
                let original = source.snapshot(true)?;
                Ok(Edit {
                    target,
                    original,
                    after: &change.after,
                    backup: None,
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
            edit.original.check_stage_access(target)?;
            let mut staging = tempfile::Builder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                staging.permissions(fs::Permissions::from_mode(0o700));
            }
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
            edit.original = source.snapshot(true)?;
            edit.backup = Some(dir);
        }
        Ok(())
    }

    pub(in crate::commands) fn write(mut self) -> Result<(), CliError> {
        for index in 0..self.0.len() {
            if let Err(error) = self.0[index].replace() {
                let unrestored: Vec<_> = self.0[..index]
                    .iter_mut()
                    .rev()
                    .filter_map(Edit::restore)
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
        }
        Ok(())
    }
}

impl Edit<'_> {
    fn replace(&self) -> Result<(), CliError> {
        let source = Source::read(&self.target)?;
        self.original.verify(&source)?;
        let mut bytes = Vec::new();
        if source.bytes().starts_with("\u{feff}".as_bytes()) {
            bytes.extend_from_slice("\u{feff}".as_bytes());
        }
        bytes.extend_from_slice(self.after.as_bytes());
        source.replace(&bytes)
    }

    fn restore(&mut self) -> Option<(PathBuf, PathBuf)> {
        let dir = self.backup.take()?;
        if fs::rename(dir.path().join("original"), &self.target).is_ok() {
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
