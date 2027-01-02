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
    source.check_replace().unwrap();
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
