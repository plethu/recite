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
    fs::write(&input, b"new").unwrap();
    File::options()
        .write(true)
        .open(&input)
        .unwrap()
        .set_modified(source.metadata.modified().unwrap())
        .unwrap();
    for (target, action) in [
        (&input, Publication::Replace),
        (&output, Publication::Create),
    ] {
        assert!(matches!(
            source.publish(target, action, b"converted"),
            Err(CliError::AssetUpgrade {
                refusal: UpgradeRefusal::Changed,
                ..
            })
        ));
        assert_eq!(fs::read(&input).unwrap(), b"new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}

#[test]
fn output_appearing_after_planning_is_never_overwritten() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("input.recitec");
    let output = folder.path().join("output.recitec");
    fs::write(&input, b"old").unwrap();
    let source = Source::read(&input).unwrap();
    let publication = source.plan_output(&output, b"converted").unwrap();
    fs::write(&output, b"other").unwrap();
    assert!(matches!(
        source.publish(&output, publication, b"converted"),
        Err(CliError::AssetUpgrade {
            refusal: UpgradeRefusal::OutputConflict,
            ..
        })
    ));
    assert_eq!(fs::read(&output).unwrap(), b"other");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}
