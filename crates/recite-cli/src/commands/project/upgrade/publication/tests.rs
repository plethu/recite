use super::*;
#[cfg(target_os = "linux")]
use crate::commands::upgrade::upgrade_target_for_test;

#[cfg(target_os = "linux")]
#[test]
fn rollback_preserves_a_later_save_and_retains_the_original_for_recovery() {
    use recite_core::compiled::FlatDialogue;

    let legacy =
        include_bytes!("../../../../../../../tests/support/literal_brackets_0_3_1.recitec");
    for saved in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().join("a.recite");
        let last = temp.path().join("z.recite");
        let asset = temp.path().join("dialogue.recitec");
        let original = "\u{feff}old";
        fs::write(&first, original).unwrap();
        fs::write(&last, "old").unwrap();
        fs::write(&asset, legacy).unwrap();
        let change = |path: &Path, before: &str| {
            Change::new(path.to_owned(), String::new(), before.into(), "new".into())
        };
        let changes = [change(&first, "old"), change(&last, "old")];
        let mut text = TextPublication::plan(&changes).unwrap();
        text.prepare().unwrap();
        upgrade_target_for_test(&asset).unwrap();
        let result = text.write_with(|path| {
            assert_eq!(path, first);
            assert_eq!(fs::read_to_string(path).unwrap(), "\u{feff}new");
            if saved {
                fs::write(path, "user save").unwrap();
            }
            fs::write(&last, "later edit").unwrap();
        });
        let recovery = if saved {
            let Err(CliError::WriteUnrestored { backups, .. }) = result else {
                panic!("expected recovery path");
            };
            assert_eq!(backups.len(), 1);
            assert_eq!(backups[0].0, first);
            assert_eq!(fs::read_to_string(&backups[0].1).unwrap(), original);
            assert_eq!(fs::read_to_string(&first).unwrap(), "user save");
            Some(backups[0].1.clone())
        } else {
            assert!(result.is_err());
            assert_eq!(fs::read_to_string(&first).unwrap(), original);
            None
        };
        assert_eq!(fs::read_to_string(&last).unwrap(), "later edit");
        let converted = fs::read(&asset).unwrap();
        FlatDialogue::read(&converted).unwrap();
        let retry = [change(&last, "later edit")];
        let mut text = TextPublication::plan(&retry).unwrap();
        text.prepare().unwrap();
        text.write().unwrap();
        assert_eq!(fs::read_to_string(last).unwrap(), "new");
        assert_eq!(fs::read(asset).unwrap(), converted);
        assert_eq!(
            fs::read_dir(temp.path()).unwrap().count(),
            3 + usize::from(saved)
        );
        if let Some(backup) = recovery {
            assert_eq!(fs::read_to_string(backup).unwrap(), original);
        }
    }
}
