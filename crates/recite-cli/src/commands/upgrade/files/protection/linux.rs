use std::fs::{self, File, Metadata, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use rustix::fs::{XattrFlags, fchown, fgetxattr, fgetxattr_query, fremovexattr, fsetxattr};
use rustix::io::Errno;
use rustix::process::{Gid, Uid, getegid, geteuid, getgroups};

const ACL: &str = "system.posix_acl_access";
const LABEL: &str = "security.selinux";

#[derive(Debug, Eq, PartialEq)]
pub(in super::super) struct Access {
    owner: Uid,
    group: Gid,
    mode: u32,
    acl: Option<Vec<u8>>,
    label: Option<Vec<u8>>,
}

impl Access {
    pub(in super::super) fn read(file: &File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        Ok(Self {
            owner: Uid::from_raw(metadata.uid()),
            group: Gid::from_raw(metadata.gid()),
            mode: metadata.mode() & 0o7777,
            acl: attribute(file, ACL)?,
            label: attribute(file, LABEL)?,
        })
    }

    pub(in super::super) fn apply(&self, stage: &File) -> io::Result<()> {
        stage.set_permissions(Permissions::from_mode(0o000))?;
        let metadata = stage.metadata()?;
        let owner = (self.owner.as_raw() != metadata.uid()).then_some(self.owner);
        let group = (self.group.as_raw() != metadata.gid()).then_some(self.group);
        if owner.is_some() || group.is_some() {
            fchown(stage, owner, group)?;
        }
        set_attribute(stage, LABEL, self.label.as_deref())?;
        // With an extended ACL, chmod alone would grant the owning group the ACL mask.
        set_attribute(stage, ACL, self.acl.as_deref())?;
        if self.acl.is_some() && stage.metadata()?.mode() & 0o777 != self.mode & 0o777 {
            return Err(io::Error::other(
                "staged ACL and source mode are inconsistent",
            ));
        }
        stage.set_permissions(Permissions::from_mode(self.mode))?;
        self.verify(stage)
    }

    pub(in super::super) fn verify(&self, file: &File) -> io::Result<()> {
        if Self::read(file)? != *self {
            return Err(io::Error::other(
                "mode, ownership, ACL or SELinux label differs",
            ));
        }
        Ok(())
    }

    pub(in super::super) fn verify_replacement(
        &self,
        source: &File,
        stage: &tempfile::NamedTempFile,
    ) -> io::Result<()> {
        self.verify_stage(stage)?;
        // Coarse ctime can miss a revoked ACL entry that leaves the mode unchanged.
        self.verify(source)
    }

    fn verify_stage(&self, stage: &tempfile::NamedTempFile) -> io::Result<()> {
        self.verify(stage.as_file())?;
        let held = stage.as_file().metadata()?;
        let named = fs::symlink_metadata(stage.path())?;
        if named.is_symlink() || (held.dev(), held.ino()) != (named.dev(), named.ino()) {
            return Err(io::Error::other("staged file changed before publication"));
        }
        Ok(())
    }
}

pub(in super::super) fn plan(source: &Metadata, parent: &Path) -> io::Result<()> {
    let user = geteuid();
    if user.is_root() {
        return Ok(());
    }
    let directory = fs::metadata(parent)?;
    let group = source.gid();
    // The directory group can be inherited, depending on its mode and mount options.
    if source.uid() == user.as_raw()
        && (group == getegid().as_raw()
            || group == directory.gid()
            || getgroups()?.iter().any(|gid| gid.as_raw() == group))
    {
        return Ok(());
    }
    Err(io::ErrorKind::PermissionDenied.into())
}

fn attribute(file: &File, name: &str) -> io::Result<Option<Vec<u8>>> {
    let Some(size) = attribute_size(fgetxattr_query(file, name))? else {
        return Ok(None);
    };
    let mut bytes = vec![0; size];
    let used = fgetxattr(file, name, bytes.as_mut_slice())?;
    if used > size {
        return Err(Errno::RANGE.into());
    }
    bytes.truncate(used);
    Ok(Some(bytes))
}

fn attribute_size(result: Result<usize, Errno>) -> io::Result<Option<usize>> {
    match result {
        Ok(size) => Ok(Some(size)),
        Err(Errno::NODATA | Errno::OPNOTSUPP) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn set_attribute(file: &File, name: &str, expected: Option<&[u8]>) -> io::Result<()> {
    if attribute(file, name)?.as_deref() != expected {
        match expected {
            Some(value) => fsetxattr(file, name, value, XattrFlags::empty())?,
            None => fremovexattr(file, name)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
