#![allow(unused_imports)]
use super::*;
use crate::tests::support::writer::{Writing, mount_writer};
use crate::tests::support::{open, project};
use recite_core::DocumentKey;
use recite_writer_model::{Passage, PassageKind, ScriptBlock, ScriptEntry, View, Workbench};
use std::fmt::Write;
use std::sync::Arc;

#[test]
fn default_beat_metadata_follows_the_selected_authored_beat() {
    let directory = project(":: start default\n-> later\n:: later\n-> END\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    assert!(mounted.state().reading.is_default);
    mounted
        .state_mut()
        .change(|model| model.select(View::Source));
    mounted.click(&["Start · start"]);
    assert!(
        mounted.state().reading.is_default,
        "retained block metadata survives Source"
    );
    mounted.click(&["later · end"]);
    assert!(!mounted.state().reading.is_default);
    mounted.click(&["Start · start"]);
    assert!(mounted.state().reading.is_default);
}

#[test]
fn blank_document_creates_a_beat_and_edits_its_frozen_first_line() {
    let directory = project("# Keep this comment.\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    assert_eq!(mounted.state().status, "Ready");
    assert!(
        !mounted
            .texts()
            .iter()
            .any(|label| label == "Repair source draft")
    );
    assert!(mounted.texts().iter().any(|label| label == "No beats yet"));
    mounted.click(&["Add beat", "Edit passage 1"]);
    let first = mounted.state().session.model().view().clone();
    assert!(matches!(first, View::Passage(_)));
    mounted.state_mut().change(|model| {
        model.set_draft("An opening line.".into());
        Ok(())
    });
    mounted.click(&["Workspace", "Apply draft", "Add reply"]);
    let reply = mounted.state().session.model().view().clone();
    assert_ne!(first, reply);
    let source = mounted.state().session.model().document().source();
    assert!(source.starts_with("# Keep this comment."));
    assert!(source.contains("An opening line."));
    mounted.click(&["Undo applied"]);
    assert_eq!(
        mounted
            .state()
            .session
            .model()
            .document()
            .passage_snapshot()
            .unwrap()
            .len(),
        1
    );
    mounted.click(&["Edit passage 1"]);
    assert_eq!(mounted.state().session.model().view(), &first);
    assert_eq!(mounted.state().session.model().draft(), "An opening line.");
}

#[test]
fn empty_and_effect_only_beats_have_distinct_reading_states() {
    let directory = project(":: start default\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.click(&["Start · start"]);
    assert!(
        mounted
            .texts()
            .iter()
            .any(|label| label.starts_with("No dialogue yet."))
    );
    mounted.click(&["Add line"]);
    assert!(mounted.texts().iter().any(|label| label == "Manuscript"));
    drop(mounted);
    let directory = project(":: start default\n!blocking overlay(work)\n-> END\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.click(&["Start · start · end"]);
    let labels = mounted.texts();
    // An effect reads as its call, its source line beside it as a source label.
    assert!(
        labels
            .iter()
            .any(|label| label == "Overlays (work) now, then waits for the game")
    );
    assert!(
        labels
            .iter()
            .any(|label| label == "!blocking overlay(work)")
    );
    // The end-mark's colon devices are images named with the glyph they replace.
    assert!(labels.iter().any(|label| label == "END"));
    assert_eq!(labels.iter().filter(|label| *label == "◆").count(), 2);
    assert!(
        !labels
            .iter()
            .any(|label| label.starts_with("No dialogue yet."))
    );
}

#[test]
fn structural_actions_preserve_rejected_prose_and_offer_external_repair_for_syntax() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    let source = mounted.state().session.model().document().source_snapshot();
    let selection = mounted.state().session.model().view().clone();
    mounted.state_mut().change(|model| {
        model.set_draft("-> syntax".into());
        Ok(())
    });
    mounted.click(&[
        "Add line",
        "Add reply",
        "Workspace",
        "Read beat",
        "Add beat",
    ]);
    assert_eq!(mounted.state().session.model().view(), &selection);
    assert_eq!(mounted.state().session.model().draft(), "-> syntax");
    assert!(Arc::ptr_eq(
        &source,
        &mounted.state().session.model().document().source_snapshot()
    ));
    mounted.state_mut().change(|model| {
        model.set_draft("-> syntax".into());
        Ok(())
    });
    mounted.click(&["Workspace", "Apply draft"]);
    assert!(mounted.state().status.contains("your editor"));
    assert_eq!(mounted.state().session.model().draft(), "-> syntax");
}

#[test]
fn incomplete_and_ambiguous_headers_remain_visible_without_authorizing_edits() {
    for source in [
        ":: start default\n->\n",
        ":: start default\n> @ffee6p8\n  First.\n-> END\n:: start\n> @rthh7ab\n  Second.\n-> END\n",
    ] {
        let directory = project(source).unwrap();
        let writer = open(&directory).unwrap();
        let mut mounted = mount_writer(writer);
        let selection = mounted.state().session.model().view().clone();
        let names = mounted.texts();
        let header = names
            .iter()
            .find(|name| name.to_lowercase().contains("start · start"))
            .unwrap();
        mounted.click(&[header]);
        assert_eq!(mounted.state().session.model().view(), &selection);
        assert_eq!(mounted.state().session.model().document().source(), source);
        assert!(mounted.state().status.contains("your editor"));
    }
}

#[test]
fn ten_thousand_line_reading_is_paged_and_reused_while_typing() {
    let mut source = ":: start default\n".to_owned();
    for index in 0..10_000 {
        writeln!(&mut source, "> @line_{index}\n  Line {index}.").unwrap();
    }
    source.push_str("-> END\n");
    let directory = project(&source).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.click(&["Workspace", "Read beat"]);
    let rows = mounted.state().reading.rows.clone();
    let source = mounted.state().reading.source.clone().unwrap();
    assert_eq!(rows.len(), 10_001);
    let shown = mounted.texts();
    assert_eq!(
        shown
            .iter()
            .filter(|name| name.starts_with("Edit passage "))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        16
    );
    mounted.click(&["Edit passage 1"]);
    for index in 0..20 {
        mounted.state_mut().change(|model| {
            model.set_draft(format!("Typed {index}"));
            Ok(())
        });
        assert!(Arc::ptr_eq(&rows, &mounted.state().reading.rows));
        assert!(Arc::ptr_eq(
            &source,
            mounted.state().reading.source.as_ref().unwrap()
        ));
    }
    mounted.click(&[
        "Workspace",
        "Discard draft",
        "Workspace",
        "Read beat",
        "Next beat entries",
    ]);
    assert!(Arc::ptr_eq(&rows, &mounted.state().reading.rows));
    let shown = mounted.texts();
    assert!(shown.iter().any(|name| name == "Edit passage 9"));
    assert!(!shown.iter().any(|name| name == "Edit passage 1"));
    assert_eq!(
        shown
            .iter()
            .filter(|name| name.starts_with("Edit passage "))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        16
    );
}

#[test]
fn paged_conditional_entries_keep_their_context_and_plural_fragments_stay_read_only() {
    let mut source = ":: start default\n:if ready()\n".to_owned();
    for index in 0..20 {
        writeln!(&mut source, "  > @line_{index}\n    Line {index}.").unwrap();
    }
    source.push_str(":else\n  > bind=(count:int=$count) @m3ffvrt\n    One letter.\n    | Many letters.\n-> END\n");
    let directory = project(&source).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.click(&[
        "Workspace",
        "Read beat",
        "Next beat entries",
        "Next beat entries",
    ]);
    let names = mounted.texts();
    assert!(names.iter().any(|name| name == "Within :if ready()"));
    assert!(names.iter().any(|name| name == "Within Otherwise"));
    assert!(
        names
            .iter()
            .any(|name| name.contains("Source fragment (read only) · Many letters."))
    );
    assert!(!names.iter().any(|name| name == "Manuscript"));
    assert_eq!(mounted.state().session.model().document().source(), source);
    mounted.click(&["Previous beat entries", "Previous beat entries"]);
    assert_eq!(mounted.state().reading.window.start(), 0);
}

#[test]
fn preserved_source_selection_distinguishes_readable_script_and_repair() {
    let directory = project(recite_writer_model::FIXTURE).unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted
        .state_mut()
        .change(|model| model.select(View::Source));
    let names = mounted.texts();
    assert!(
        names
            .iter()
            .any(|name| name.starts_with("Choose a beat in the outline"))
    );
    assert!(!names.iter().any(|name| name == "SOURCE NEEDS REPAIR"));
    drop(mounted);
    let directory = project(":: start default\n->\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted
        .state_mut()
        .change(|model| model.select(View::Block("start".into())));
    assert!(mounted.state().reading.error.is_some());
    assert!(
        mounted
            .texts()
            .iter()
            .any(|name| name == "SOURCE NEEDS REPAIR")
    );
}
#[path = "inline/tests.rs"]
mod inline;

#[test]
fn add_line_inserts_after_the_line_being_written_and_lands_in_the_new_line() {
    let directory =
        project(":: start default\n> @a1\n  First.\n\n> @a2\n  Second.\n-> END\n").unwrap();
    let writer = open(&directory).unwrap();
    let mut mounted = mount_writer(writer);
    mounted.click(&["Start · start · end"]);
    mounted
        .state_mut()
        .change(|model| model.select(View::Passage("a1".into())));
    mounted.click(&["Add line"]);
    let source = mounted
        .state()
        .session
        .model()
        .document()
        .source()
        .to_owned();
    let View::Passage(added) = mounted.state().session.model().view().clone() else {
        panic!("the new line is selected");
    };
    assert!(!["a1", "a2"].contains(&added.as_str()));
    let at = |needle: &str| source.find(needle).unwrap();
    assert!(at("First.") < at(&format!("@{added}")) && at(&format!("@{added}")) < at("Second."));
}
