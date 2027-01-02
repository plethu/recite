use super::*;

#[test]
fn checks_wire_and_addressable_input_sizes_without_allocating() {
    let supported = u64::from(u32::MAX).min(u64::try_from(isize::MAX).unwrap());
    assert_eq!(input_size(supported), usize::try_from(supported).ok());
    assert_eq!(input_size(supported + 1), None);
    assert_eq!(input_size(u64::MAX), None);
}

#[test]
fn changed_input_prevents_publication_and_cleans_the_stage() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("input.recitec");
    let output = folder.path().join("output.recitec");
    fs::write(&input, b"old").unwrap();
    let source = Source::read(&input).unwrap();
    source.check_replace(false).unwrap();
    let copy_source = Source::read(&input).unwrap();
    fs::write(&input, b"new").unwrap();
    File::options()
        .write(true)
        .open(&input)
        .unwrap()
        .set_modified(source.metadata.modified().unwrap())
        .unwrap();
    for result in [
        source.replace(b"converted"),
        copy_source.publish_new(&output, b"converted"),
    ] {
        assert!(matches!(
            result,
            Err(CliError::AssetUpgrade {
                refusal: UpgradeRefusal::Changed,
                ..
            })
        ));
    }
    assert_eq!(fs::read(&input).unwrap(), b"new");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn output_appearing_after_planning_is_never_overwritten() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("input.recitec");
    let output = folder.path().join("output.recitec");
    fs::write(&input, b"old").unwrap();
    let source = Source::read(&input).unwrap();
    assert!(source.plan_output(&output, b"converted").unwrap() == Publication::Create);
    fs::write(&output, b"other").unwrap();
    assert!(matches!(
        source.publish_new(&output, b"converted"),
        Err(CliError::AssetUpgrade {
            refusal: UpgradeRefusal::OutputConflict,
            ..
        })
    ));
    assert_eq!(fs::read(&output).unwrap(), b"other");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[cfg(windows)]
#[test]
fn final_recheck_releases_the_input_for_exclusive_open() {
    use std::os::windows::fs::OpenOptionsExt;

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("input.recitec");
    fs::write(&path, b"old").unwrap();
    let source = Source::read(&path).unwrap();
    let exclusive = || File::options().read(true).share_mode(0).open(&path);
    assert!(exclusive().is_err());
    source.recheck_and_close().unwrap();
    assert!(exclusive().is_ok());
}

#[cfg(target_os = "linux")]
#[test]
fn fifo_swapped_in_after_preflight_is_refused() {
    use std::os::unix::fs::FileTypeExt;

    use rustix::fs::{CWD, Mode, mkfifoat};

    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("input.recitec");
    fs::write(&input, b"old").unwrap();
    let source = Source::read(&input).unwrap();
    source.check_replace(false).unwrap();
    fs::remove_file(&input).unwrap();
    mkfifoat(CWD, &input, Mode::RUSR | Mode::WUSR).unwrap();

    let error = source.replace(b"converted").unwrap_err();
    assert!(
        matches!(
            error,
            CliError::AssetUpgrade {
                refusal: UpgradeRefusal::Changed | UpgradeRefusal::NotRegular,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(fs::symlink_metadata(&input).unwrap().file_type().is_fifo());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[cfg(target_os = "linux")]
#[test]
fn source_permissions_changed_after_preflight_are_not_replaced() {
    use std::os::unix::fs::PermissionsExt;

    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("input.recitec");
    fs::write(&input, b"old").unwrap();
    fs::set_permissions(&input, fs::Permissions::from_mode(0o640)).unwrap();
    let source = Source::read(&input).unwrap();
    source.check_replace(false).unwrap();
    fs::set_permissions(&input, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(
        source.replace(b"converted"),
        Err(CliError::AssetUpgrade {
            refusal: UpgradeRefusal::Changed,
            ..
        })
    ));
    assert_eq!(fs::read(&input).unwrap(), b"old");
    assert_eq!(
        fs::metadata(&input).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}
