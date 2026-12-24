use crate::tests::support::writer::{Writing, mount_writer};
use crate::tests::support::{
    self,
    worker::{Replies as _, mount_worker},
};
use std::{fs, time::Duration};

const SOURCE: &str = ":: start default\n> speaker=rhea @intro\n  The lantern flickerd.\n-> END\n";
const ADD: &str = "Add “flickerd” to the project dictionary";
/// The first check builds Harper's dictionary, which takes several seconds in a debug build on a
/// busy runner.
const FIRST_CHECK: Duration = Duration::from_secs(120);

#[test]
fn prose_findings_are_counted_listed_and_offer_their_fixes()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = support::project(SOURCE)?;
    let manifest = directory.path().join("recite.project.toml");
    let mut text = fs::read_to_string(&manifest)?;
    text.push_str("[prose]\nenabled = true\ndictionaries = [\"words.txt\"]\n");
    fs::write(&manifest, text)?;
    let writer = support::open(&directory)?;
    let mut mounted = mount_writer(writer);
    // Writer's prose worker checks the document it opened.
    let mut labels = mounted.texts();
    while !labels
        .iter()
        .any(|label| label == "1 spelling or grammar note")
    {
        assert!(
            mounted.wait_for_message(FIRST_CHECK),
            "the prose worker answers: {labels:?}"
        );
        labels = mounted.texts();
    }
    // Prose findings are notes: counted apart from problems, which there are none of.
    for label in [
        "no problems",
        "1 spelling or grammar note",
        "Line 3 · Possible misspelling “flickerd”",
        ADD,
    ] {
        assert!(
            labels.iter().any(|name| name == label),
            "{label}: {labels:?}"
        );
    }
    assert!(
        labels.iter().any(|name| name.starts_with("Replace with “")),
        "{labels:?}"
    );
    mounted.click(&[ADD]);
    assert_eq!(
        fs::read_to_string(directory.path().join("words.txt"))?,
        "flickerd\n"
    );
    Ok(())
}

#[test]
fn the_worker_checks_the_open_document_and_delivers_its_findings()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = support::project(SOURCE)?;
    let manifest = directory.path().join("recite.project.toml");
    let mut text = fs::read_to_string(&manifest)?;
    text.push_str("[prose]\nenabled = true\n");
    fs::write(&manifest, text)?;
    // Mounting the worker stores its sender, which sends the first check at once.
    let mut worker = mount_worker(support::open(&directory)?, super::worker);
    worker.reply_within(FIRST_CHECK);
    let problems = worker.state_mut().problems();
    assert_eq!(problems.len(), 1);
    let finding = problems
        .get(0)
        .and_then(|problem| problem.prose.map(|prose| prose.finding));
    assert_eq!(
        finding.map(|finding| finding.text.as_str()),
        Some("flickerd")
    );
    assert!(format!("{:?}", super::Output(None)).contains("ProseOutput"));
    drop(worker);
    Ok(())
}
