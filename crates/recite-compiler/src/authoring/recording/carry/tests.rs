use recite_core::recording::{SidecarItem, StoredStatus, Take};

use super::*;

fn item(id: &str, text: &str) -> RecordingItem {
    RecordingItem {
        id: id.to_owned(),
        block: "start".to_owned(),
        file: "a.recite".to_owned(),
        line: 1,
        speaker: None,
        direction: Vec::new(),
        source_forms: vec![text.to_owned()],
        forms: Some(vec![text.to_owned()]),
        revision: Some(RecordingRevision::of(&[text], None, &[])),
    }
}

fn recorded(revision: &RecordingRevision, take: &RecordingRevision) -> SidecarItem {
    SidecarItem {
        status: StoredStatus::Recorded,
        revision: Some(revision.as_str().to_owned()),
        note: None,
        takes: vec![Take {
            reference: "take.wav".to_owned(),
            revision: take.as_str().to_owned(),
            handoff: None,
            by: None,
            date: None,
        }],
    }
}

#[test]
fn current_work_follows_the_rewrite_and_stale_work_stays_stale() {
    let before = [item("greet", "Hi {n}."), item("bye", "Bye.")];
    let after = [item("greet", "Hi {player}."), item("bye", "Bye.")];
    let old = before[0].revision.clone().expect("revision");
    let new = after[0].revision.clone().expect("revision");
    let older = RecordingRevision::of(&["Hello {n}."], None, &[]);
    let mut sidecar = RecordingSidecar::new(None);
    sidecar
        .items
        .insert("greet".to_owned(), recorded(&old, &older));

    let carried = carry_recording_revisions(&sidecar, &before, &after).expect("moves");
    assert_eq!(carried.items["greet"], recorded(&new, &older));
    assert_eq!(carry_recording_revisions(&carried, &before, &after), None);

    let mut unchanged = RecordingSidecar::new(None);
    let bye = before[1].revision.clone().expect("revision");
    unchanged
        .items
        .insert("bye".to_owned(), recorded(&bye, &bye));
    assert_eq!(carry_recording_revisions(&unchanged, &before, &after), None);
}
