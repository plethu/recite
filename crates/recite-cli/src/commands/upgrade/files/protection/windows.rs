use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use same_file::Handle;
use tempfile::{TempDir, TempPath};
use windows_permissions::constants::{SeObjectType, SecurityInformation};
use windows_permissions::wrappers::{
    ConvertSecurityDescriptorToStringSecurityDescriptor, GetSecurityInfo,
};
use winsafe::{ReplaceFile, co};

use super::super::{FileIdentity, Snapshot, Source, UpgradeRefusal, parent};
use crate::error::CliError;

pub(in super::super) fn descriptor(file: &File) -> io::Result<OsString> {
    let fields =
        SecurityInformation::Owner | SecurityInformation::Group | SecurityInformation::Dacl;
    let value = GetSecurityInfo(
        file,
        SeObjectType::SE_FILE_OBJECT,
        fields
            | SecurityInformation::Label
            | SecurityInformation::Attribute
            | SecurityInformation::Scope,
    )?;
    // Require a present, non-null DACL with only ordinary allow/deny ACEs.
    // Reject other encodings instead of depending on SDDL to preserve their payloads.
    let acl = value.dacl().ok_or(io::ErrorKind::PermissionDenied)?;
    let dacl =
        ConvertSecurityDescriptorToStringSecurityDescriptor(&value, SecurityInformation::Dacl)?;
    let dacl = dacl.to_str().ok_or(io::ErrorKind::PermissionDenied)?;
    let entries = || dacl.split('(').skip(1);
    if !dacl.starts_with("D:")
        || entries().count() != acl.len() as usize
        || entries().any(|ace| !ace.starts_with("A;") && !ace.starts_with("D;"))
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    ConvertSecurityDescriptorToStringSecurityDescriptor(&value, fields | SecurityInformation::Sacl)
}

pub(in crate::commands) struct TextStage {
    path: TempPath,
    key: FileIdentity,
    access: OsString,
}

impl TextStage {
    pub(in crate::commands) fn prepare(source: &Source<'_>) -> Result<Self, CliError> {
        let refused = |_| UpgradeRefusal::Protected.at(source.path);
        let access = descriptor(source.handle.as_file()).map_err(refused)?;
        // Use an ordinary file so no temporary attribute can survive publication.
        win_path(source.path).map_err(refused)?;
        let stage = tempfile::Builder::new()
            .make_in(parent(source.path), |path| {
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .open(path)
            })
            .map_err(refused)?;
        if descriptor(stage.as_file()).map_err(refused)? != access {
            return Err(UpgradeRefusal::Protected.at(source.path));
        }
        let handle =
            Handle::from_file(stage.as_file().try_clone().map_err(refused)?).map_err(refused)?;
        Ok(Self {
            key: FileIdentity::read(&handle),
            path: stage.into_temp_path(),
            access,
        })
    }

    pub(in crate::commands) fn publish(
        mut self,
        source: Source<'_>,
        bytes: &[u8],
        original: &Snapshot,
        backup: TempDir,
    ) -> Result<TempDir, CliError> {
        let path = source.path;
        let refused = |_| UpgradeRefusal::Protected.at(path);
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .custom_flags(OPEN_REPARSE_POINT)
            .open(&self.path)
            .map_err(refused)?;
        let mut handle = Handle::from_file(file).map_err(refused)?;
        let metadata = handle.as_file().metadata().map_err(refused)?;
        if !metadata.is_file()
            || metadata.len() != 0
            || FileIdentity::read(&handle) != self.key
            || descriptor(handle.as_file()).map_err(refused)? != self.access
            || descriptor(source.handle.as_file()).map_err(refused)? != self.access
        {
            return Err(UpgradeRefusal::Protected.at(path));
        }
        source.recheck()?;
        handle.as_file_mut().write_all(bytes).map_err(refused)?;
        handle.as_file().sync_all().map_err(refused)?;
        source.recheck()?;
        if descriptor(handle.as_file()).map_err(refused)? != self.access
            || descriptor(source.handle.as_file()).map_err(refused)? != self.access
        {
            return Err(UpgradeRefusal::Protected.at(path));
        }
        drop(source);
        drop(handle);
        let displaced = backup.path().join("displaced");
        let result = ReplaceFile(
            win_path(path).map_err(refused)?,
            win_path(&self.path).map_err(refused)?,
            Some(win_path(&displaced).map_err(refused)?),
            co::REPLACEFILE::default(),
        );
        if result.is_ok() {
            self.path.disable_cleanup(true);
            if original.matches_displaced(&displaced) {
                let _ = fs::remove_file(&displaced);
                return Ok(backup);
            }
        } else if let Err(error) = result
            && error != co::ERROR::UNABLE_TO_MOVE_REPLACEMENT_2
            && matches!(fs::symlink_metadata(&displaced), Err(error) if error.kind() == io::ErrorKind::NotFound)
        {
            return Err(CliError::Write {
                path: path.to_owned(),
                source: io::Error::other(error),
            });
        }

        // ReplaceFile can move the target aside before returning an error.
        // Keep the original link, anything it displaced and the stage on partial failure.
        let keep_stage = result.is_err();
        self.path.disable_cleanup(true);
        let directory = backup.keep();
        let mut backups = vec![(path.to_owned(), directory.join("original"))];
        if !matches!(fs::symlink_metadata(&displaced), Err(error) if error.kind() == io::ErrorKind::NotFound)
        {
            backups.push((path.to_owned(), displaced));
        }
        if keep_stage {
            backups.push((path.to_owned(), self.path.to_path_buf()));
        }
        Err(CliError::WriteUnrestored {
            path: path.to_owned(),
            source: result.err().map_or_else(
                || io::Error::other(UpgradeRefusal::Changed.at(path)),
                io::Error::other,
            ),
            backups,
        })
    }
}

fn win_path(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests;
