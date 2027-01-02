use super::*;
use windows_permissions::{LocalBox, SecurityDescriptor, wrappers::SetSecurityInfo};

#[test]
fn ordinary_text_can_replace_but_restricted_text_cannot_use_a_broader_stage() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("scene.recite");
    std::fs::write(&path, b"old").unwrap();
    let source = Source::read(&path).unwrap();
    let stage = TextStage::prepare(&source).unwrap();
    let receipt = stage.publish(source, b"ordinary").unwrap();
    assert!(receipt.still_published(&path));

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
    assert_eq!(std::fs::read(&path).unwrap(), b"ordinary");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}
