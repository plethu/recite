use super::*;
use crate::tests::support::mounted::{Logic, ViewHarness, mount_with};
use crate::tests::support::writer::{Writing, mount_writer};
use crate::tests::support::{open, project};
use masonry::{accesskit::Role, testing::TestHarnessParams};
use std::fmt::Write as _;

/// A scene that binds `count` preview values, with the preview configured to show them.
fn bound(count: usize) -> (tempfile::TempDir, Writer) {
    let bindings = (0..count)
        .map(|index| format!("bind=(name{index:03}:string=$person{index:03})"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut source = format!(":: start default\n> {bindings} @ffee6p8\n  Hello");
    for index in 0..count {
        write!(source, " {{name{index:03}}}").unwrap();
    }
    source.push_str(".\n-> END\n");
    let directory = project(&source).unwrap();
    let mut writer = open(&directory).unwrap();
    writer.trial.settings.open = true;
    writer.trial.visible = true;
    writer.set_source_language_only(false);
    writer.set_preview_language_query("fr".into());
    (directory, writer)
}

/// The configured slip `writer` shows, mounted alone in a window tall enough for all of it.
fn slip(writer: Writer) -> ViewHarness<Writer, impl Logic<Writer>> {
    mount_with(
        writer,
        |writer: &mut Writer| sized_box(editor(writer, (false, false), writer.script_width())),
        TestHarnessParams::DEFAULT.with_size((900, 1000)),
    )
}

/// How many nodes the slip mounts for `count` bound values, checking it shows a page of four.
fn slip_nodes(count: usize) -> usize {
    let (_directory, writer) = bound(count);
    let mounted = slip(writer);
    let tree = mounted.harness().access_tree();
    let mut pending = vec![tree.state().root()];
    let mut fields = 0;
    let mut nodes = 0;
    while let Some(node) = pending.pop() {
        nodes += 1;
        if node.role() == Role::TextInput
            && node
                .label()
                .is_some_and(|label| label.starts_with("Preview value:"))
        {
            fields += 1;
        }
        pending.extend(node.children());
    }
    assert_eq!(fields, 4);
    nodes
}

#[test]
fn interpolation_control_cost_is_fixed_and_paging_keeps_values() {
    let small = slip_nodes(32);
    let large = slip_nodes(320);
    assert_eq!(
        small, large,
        "control count must not grow with total bindings"
    );
    assert!(
        large <= 132,
        "configured preview controls: {small}/{large} nodes"
    );
    let (_directory, mut writer) = bound(320);
    writer
        .trial
        .settings
        .values
        .insert("person000".into(), "Retained".into());
    let mut mounted = mount_writer(writer);
    mounted.click(&["More preview values"]);
    let shown = mounted.texts();
    assert!(
        shown
            .iter()
            .any(|label| label == "Preview value: person004")
    );
    assert!(
        !shown
            .iter()
            .any(|label| label == "Preview value: person000")
    );
    mounted.click(&["Previous preview values"]);
    assert_eq!(
        mounted.state().trial.settings.values["person000"],
        "Retained"
    );
}

/// Every text field the configured slip mounts: its name and its placeholder.
fn fields(mounted: &mut ViewHarness<Writer, impl Logic<Writer>>) -> Vec<(String, Option<String>)> {
    mounted.settle();
    let tree = mounted.harness().access_tree();
    let mut pending = vec![tree.state().root()];
    let mut fields = Vec::new();
    while let Some(node) = pending.pop() {
        if node.role() == Role::TextInput {
            fields.push((
                node.label().unwrap_or_default(),
                node.placeholder().map(ToOwned::to_owned),
            ));
        }
        pending.extend(node.children());
    }
    fields
}

#[test]
fn source_only_hides_the_language_search_and_the_wording_placeholder_names_the_default() {
    let directory = project(":: start default\n> @ffee6p8\n  Hello.\n-> END\n").unwrap();
    let mut writer = open(&directory).unwrap();
    writer.trial.settings.open = true;
    writer.trial.visible = true;
    let mut mounted = slip(writer);
    let source_only = fields(&mut mounted);
    assert!(
        source_only
            .iter()
            .any(|(name, placeholder)| name == "Preview wording"
                && placeholder.as_deref() == Some("Default")),
        "{source_only:?}"
    );
    assert!(
        !source_only
            .iter()
            .any(|(name, _)| name == "Find preview language")
    );
    mounted.state_mut().set_source_language_only(false);
    assert!(
        fields(&mut mounted)
            .iter()
            .any(|(name, _)| name == "Find preview language")
    );
}

#[test]
fn the_slip_hangs_under_the_head_only_while_one_value_fits_below_it() {
    use recite_writer_app::trial::InputsAnchor;
    // One whole value with its label and hint, the help line and the slip's own head.
    assert_eq!(floor(1.), 227.);
    assert_eq!(floor(2.), 352.);
    let anchor = |head, height| {
        Some(InputsAnchor {
            x: Some(0),
            head,
            height,
        })
    };
    // The minimum window at 100% has room under the head; 200% at 1200×800 and 1280×720 do not.
    assert_eq!(hang(anchor(243, 650), 1.), Some(243.));
    assert_eq!(hang(anchor(275, 530), 2.), None);
    assert_eq!(hang(anchor(290, 440), 2.), None);
    // Exactly enough room still hangs; one pixel less lies over the head.
    assert_eq!(hang(anchor(100, 100 + 227 + 4), 1.), Some(100.));
    assert_eq!(hang(anchor(100, 100 + 227 + 3), 1.), None);
    // Before the host has measured, the slip lies over the head rather than guessing.
    assert_eq!(hang(None, 1.), None);
}
