use std::{
    fs::{File, Metadata},
    io,
    path::Path,
};

#[cfg(unix)]
pub(super) fn replaceable_owner(metadata: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    // The replacement can otherwise retain its creator as owner after a failed chown.
    metadata.uid() == rustix::process::geteuid().as_raw()
}

#[cfg(not(unix))]
pub(super) fn replaceable_owner(_: &Metadata) -> bool {
    true
}

#[cfg(unix)]
pub(super) fn same_access_metadata(current: &Metadata, baseline: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;

    // ACL edits can leave the mode and mtime unchanged.
    current.uid() == baseline.uid()
        && current.gid() == baseline.gid()
        && current.ctime() == baseline.ctime()
        && current.ctime_nsec() == baseline.ctime_nsec()
}

#[cfg(not(unix))]
pub(super) fn same_access_metadata(_: &Metadata, _: &Metadata) -> bool {
    true
}

#[cfg(target_os = "linux")]
pub(super) fn can_keep_acl_group(
    file: &File,
    metadata: &Metadata,
    parent: &Path,
) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    use rustix::fs::fgetxattr_query;
    use rustix::io::Errno;

    match fgetxattr_query(file, "system.posix_acl_access") {
        Ok(_) => {
            let directory = std::fs::metadata(parent)?;
            // A different owning group can change the meaning of a named group ACL.
            // Require the staging file to start with the right group so chown cannot
            // leave the ACL attached to a different principal.
            Ok(directory.gid() == metadata.gid()
                && (directory.mode() & 0o2000 != 0
                    || rustix::process::getegid().as_raw() == metadata.gid()))
        }
        Err(Errno::NODATA | Errno::OPNOTSUPP) => Ok(true),
        Err(error) => Err(error.into()),
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn can_keep_acl_group(_: &File, _: &Metadata, _: &Path) -> io::Result<bool> {
    Ok(true)
}
