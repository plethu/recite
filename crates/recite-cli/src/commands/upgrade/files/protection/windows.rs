use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;

use same_file::Handle;
use tempfile::{NamedTempFile, TempPath};
use windows_permissions::constants::{SeObjectType, SecurityInformation};
use windows_permissions::wrappers::{
    ConvertSecurityDescriptorToStringSecurityDescriptor, GetSecurityInfo,
};

use super::super::{FileIdentity, Replacement, Snapshot, Source, UpgradeRefusal, parent};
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
        let stage = NamedTempFile::new_in(parent(source.path)).map_err(refused)?;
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
        self,
        source: Source<'_>,
        bytes: &[u8],
    ) -> Result<Replacement, CliError> {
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
        let receipt = Snapshot::staged(handle.as_file(), bytes).map_err(refused)?;
        source.recheck()?;
        if descriptor(handle.as_file()).map_err(refused)? != self.access
            || descriptor(source.handle.as_file()).map_err(refused)? != self.access
        {
            return Err(UpgradeRefusal::Protected.at(path));
        }
        drop(source);
        drop(handle);
        // Same-directory rename keeps the staged descriptor, checked equal to the target's.
        self.path
            .persist(path)
            .map_err(|error| refused(error.error))?;
        Ok(Replacement::from_snapshot(Some(receipt)))
    }
}

#[cfg(test)]
mod tests;
