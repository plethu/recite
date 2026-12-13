use crate::tests::support;
use crate::tests::support::writer::{Writing, mount_writer};

#[test]
fn status_phrases_are_separate_accessible_labels_without_separators() {
    let directory = support::project(":: start default\n> @ffee6p8\n  Hello.\n-> END\n").unwrap();
    let writer = support::open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.state_mut().status = "Saved".into();
    let names = mounted.texts();
    for phrase in ["Saved to disk", "no problems", "Saved"] {
        assert!(
            names.iter().any(|name| name == phrase),
            "{phrase}: {names:?}"
        );
    }
    assert!(
        !names
            .iter()
            .any(|name| name == "·" || name.starts_with("· ") || name.ends_with(" ·")),
        "{names:?}"
    );
}
