use super::*;
use crate::tests::support::writer::{Writing, mount_writer};
use recite_writer_session::PageIndex;

#[test]
fn five_hundred_twelve_choices_mount_sixteen_controls_and_keep_runtime_indices() {
    use std::fmt::Write as _;
    let mut source = SOURCE.replace("-> END\n", "");
    for index in 0..512 {
        writeln!(
            source,
            "? @reply_{}\n  Choice {index:03}\n  -> END",
            index + 2
        )
        .unwrap();
    }
    let directory = project(&source).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    install(mounted.state_mut()).unwrap();
    mounted.state_mut().session.advance_preview(None).unwrap();
    assert_eq!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .choices
            .len(),
        512
    );
    let shown = mounted.texts();
    assert_eq!(
        shown
            .iter()
            .filter(|label| label.strip_prefix("Choice ").is_some_and(
                |number| number.len() == 3 && number.bytes().all(|byte| byte.is_ascii_digit())
            ))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        16
    );
    mounted.click(&["Next preview choices"]);
    assert!(mounted.texts().iter().any(|label| label == "Choice 016"));
    mounted.click(&[
        "Previous preview choices",
        "Next preview choices",
        "Choice 016",
    ]);
    assert!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .ended
    );
    assert_eq!(mounted.state().trial.choice_page, PageIndex::FIRST);
}

#[test]
fn deferred_effect_pages_keep_every_request_available_without_mounting_the_whole_trace() {
    use std::fmt::Write as _;
    let mut source = SOURCE.replace("-> END\n", "");
    for index in 0..33 {
        writeln!(
            source,
            "! deferred effect_{index}(work, \"quoted\", 7, 1.5, true)"
        )
        .unwrap();
    }
    source.push_str("-> END\n");
    let directory = project(&source).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    install(mounted.state_mut()).unwrap();
    for _ in 0..34 {
        mounted.state_mut().session.advance_preview(None).unwrap();
        if mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .ended
        {
            break;
        }
    }
    assert_eq!(
        mounted
            .state()
            .session
            .model()
            .preview_page()
            .unwrap()
            .effects
            .len(),
        33
    );
    let shown = mounted.texts();
    assert_eq!(
        shown
            .iter()
            .filter(|label| label.starts_with("Deferred effect request"))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        16
    );
    assert!(
        shown
            .iter()
            .any(|label| label
                == "Deferred effect request · effect_0(work, \"quoted\", 7, 1.5, true)")
    );
    mounted.click(&["Next effect requests", "Next effect requests"]);
    let shown = mounted.texts();
    assert_eq!(
        shown
            .iter()
            .filter(|label| label.starts_with("Deferred effect request"))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        1
    );
    assert!(shown.iter().any(|label| label.contains("effect_32(")));
    mounted.click(&["Previous effect requests"]);
    assert_eq!(mounted.state().trial.effect_page, PageIndex::new(1));
}
