use super::*;
use crate::i18n::UiLocale;

#[test]
fn a_late_changed_input_reports_partial_publication_and_can_retry() {
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("a.recitec");
    let last = temp.path().join("z.recitec");
    let legacy = include_bytes!("../../../../../../tests/support/literal_brackets_0_3_1.recitec");
    for path in [&first, &last] {
        fs::write(path, legacy).unwrap();
    }
    struct ChangeOnNotice<'a> {
        path: &'a Path,
        output: Vec<u8>,
    }
    impl Write for ChangeOnNotice<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.output.is_empty() {
                fs::write(self.path, b"changed after planning")?;
            }
            self.output.write(bytes)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let plan = || Batch::plan(temp.path(), [first.clone(), last.clone()], |_, _| false).unwrap();
    let messages = Messages::load(&UiLocale::default()).unwrap();
    let mut stderr = ChangeOnNotice {
        path: &last,
        output: Vec::new(),
    };
    assert!(
        plan()
            .run(None, false, false, &mut stderr, &messages)
            .is_err()
    );
    assert!(
        String::from_utf8(stderr.output)
            .unwrap()
            .contains("Some changes were already applied")
    );
    let converted = fs::read(&first).unwrap();
    FlatDialogue::read(&converted).unwrap();
    assert_eq!(fs::read(&last).unwrap(), b"changed after planning");
    fs::write(&last, legacy).unwrap();
    plan()
        .run(None, false, false, &mut Vec::new(), &messages)
        .unwrap();
    assert_eq!(fs::read(last).unwrap(), converted);
}
