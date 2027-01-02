use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{CWD, RenameFlags, renameat_with};
use tempfile::TempDir;

use crate::commands::upgrade::files::Replacement;

pub(super) fn exchange(
    target: &Path,
    backup: &TempDir,
    receipt: &Replacement,
    before_exchange: impl FnOnce(),
) -> bool {
    if !receipt.still_published(target) {
        return false;
    }

    let original = backup.path().join("original");
    let displaced = backup.path().join("displaced");
    if fs::hard_link(&original, &displaced).is_err() {
        return false;
    }
    let swap = || renameat_with(CWD, &displaced, CWD, target, RenameFlags::EXCHANGE);
    before_exchange();
    if swap().is_err() {
        let _ = fs::remove_file(&displaced);
        return false;
    }
    if receipt.still_published(&displaced) {
        return true;
    }

    // A save won the race. Exchange again so that anything that arrived at the
    // target in the meantime also has a name. Keep every distinct version.
    if swap().is_ok()
        && fs::symlink_metadata(&original).is_ok_and(|original| {
            fs::symlink_metadata(&displaced).is_ok_and(|displaced| {
                original.dev() == displaced.dev() && original.ino() == displaced.ino()
            })
        })
    {
        let _ = fs::remove_file(&displaced);
    }
    false
}
