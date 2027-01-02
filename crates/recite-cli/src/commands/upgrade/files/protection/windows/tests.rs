use super::*;
use windows_permissions::{LocalBox, SecurityDescriptor, wrappers::SetSecurityInfo};

#[test]
fn a_path_with_an_unpaired_surrogate_reports_an_encoding_error() {
    use std::os::windows::ffi::OsStringExt;

    let name = OsString::from_wide(&[0xd800]);
    assert!(matches!(
        win_path(Path::new(&name)),
        Err(CliError::AssetUpgrade {
            refusal: UpgradeRefusal::NonUtf8Path,
            ..
        })
    ));
}

#[test]
fn protected_stage_preserves_the_descriptor_creation_time_and_named_stream() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scene.recite");
    let stream = dir.path().join("scene.recite:notes");
    fs::write(&path, b"old").unwrap();
    fs::write(&stream, b"keep this alternate stream").unwrap();
    let source = Source::read(&path).unwrap();
    let creation_time = source
        .handle
        .as_file()
        .metadata()
        .unwrap()
        .created()
        .unwrap();
    let access = descriptor(source.handle.as_file()).unwrap();
    let stage = TextStage::prepare(&source).unwrap();
    let backup = tempfile::tempdir_in(&dir).unwrap();
    fs::hard_link(&path, backup.path().join("original")).unwrap();
    let original = source.snapshot_text().unwrap();
    let backup = stage
        .publish(Source::read(&path).unwrap(), b"ordinary", &original, backup)
        .unwrap();
    drop(backup);

    let source = Source::read(&path).unwrap();
    assert_eq!(source.bytes(), b"ordinary");
    assert_eq!(descriptor(source.handle.as_file()).unwrap(), access);
    assert_eq!(
        source
            .handle
            .as_file()
            .metadata()
            .unwrap()
            .created()
            .unwrap(),
        creation_time
    );
    assert_eq!(fs::read(stream).unwrap(), b"keep this alternate stream");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn restricted_text_cannot_use_a_broader_stage() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scene.recite");
    fs::write(&path, b"old").unwrap();
    const WRITE_DAC: u32 = 0x0004_0000;
    const READ_CONTROL: u32 = 0x0002_0000;
    let mut file = OpenOptions::new()
        .access_mode(WRITE_DAC | READ_CONTROL)
        .open(&path)
        .unwrap();
    let owner = GetSecurityInfo(
        &file,
        SeObjectType::SE_FILE_OBJECT,
        SecurityInformation::Owner,
    )
    .unwrap();
    let restricted: LocalBox<SecurityDescriptor> =
        format!("D:P(A;;FA;;;{})", owner.owner().unwrap())
            .parse()
            .unwrap();
    SetSecurityInfo(
        &mut file,
        SeObjectType::SE_FILE_OBJECT,
        SecurityInformation::Dacl | SecurityInformation::ProtectedDacl,
        None,
        None,
        restricted.dacl(),
        None,
    )
    .unwrap();
    drop(file);
    let source = Source::read(&path).unwrap();
    assert!(TextStage::prepare(&source).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}
