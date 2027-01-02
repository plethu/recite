use std::fs::Metadata;

#[cfg(all(unix, not(target_os = "linux")))]
use std::{io, path::Path};

#[cfg(target_os = "linux")]
pub(super) mod linux;

#[cfg(all(unix, not(target_os = "linux")))]
pub(super) fn check_owner_and_group(metadata: &Metadata, parent: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    use rustix::process::{getegid, geteuid, getgroups};

    // The backend can otherwise keep the temporary file's owner or narrow its group access.
    let group = metadata.gid();
    Ok(metadata.uid() == geteuid().as_raw()
        && (group == getegid().as_raw()
            || group == std::fs::metadata(parent)?.gid()
            || getgroups()?.iter().any(|gid| gid.as_raw() == group)))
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

#[cfg(windows)]
pub(super) mod windows;
