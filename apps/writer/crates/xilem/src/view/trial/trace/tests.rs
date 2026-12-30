use super::*;
use crate::tests::support;
use crate::tests::support::mounted::{Logic, ViewHarness, mount_with};
use recite_config::WriterPresentationField;
use recite_writer_session::PageIndex;
use recite_writer_session::preview::trace::{FieldIndex, RECORDS, RecordIndex};
use xilem::masonry::{accesskit::Role, testing::TestHarnessParams};
use xilem::views::sized_box;

const SOURCE: &str = ":: start default\n> @ffee6p8\n  A repeated delivery.\n-> start\n";

#[test]
fn trace_render_cost_depends_on_visible_records_not_retained_history() {
    let mut measurements = Vec::new();
    for advances in [1_026, 10_260] {
        let directory = support::project(SOURCE).unwrap();
        let mut writer = support::open(&directory).unwrap();
        writer
            .session
            .edit(|model| {
                model.start_preview()?;
                for _ in 0..advances {
                    model.advance_preview(None)?;
                }
                Ok(())
            })
            .unwrap();
        writer.trial.visible = true;
        writer.trial.trace.open = true;
        writer.trial.trace.place = Place::List {
            page: PageIndex::new(10),
        };
        let mut mounted = mount_with(
            writer,
            |writer: &mut Writer| sized_box(flex_col((panel(writer, false),))),
            TestHarnessParams::DEFAULT.with_size((1000, 900)),
        );
        let harness = mounted.harness_mut();
        let tree = harness.access_tree();
        let mut pending = vec![tree.state().root()];
        let mut nodes = 0;
        let mut records = Vec::new();
        while let Some(node) = pending.pop() {
            nodes += 1;
            if node.role() == Role::Button
                && let Some(label) = node.label()
                && label.starts_with("Open trace record")
            {
                records.push(label);
            }
            pending.extend(node.children());
        }
        assert_eq!(records.len(), RECORDS);
        assert!(
            records
                .iter()
                .any(|caption| caption.starts_with("Open trace record 81 · Line delivered"))
        );
        measurements.push(nodes);
    }
    assert_eq!(
        measurements[0], measurements[1],
        "trace node counts {measurements:?}"
    );
    assert!(
        measurements.iter().all(|nodes| *nodes <= 88),
        "record controls stay within the measured budget"
    );
    eprintln!("trace node counts: {measurements:?}");
}

#[test]
fn selected_argument_render_cost_is_independent_of_argument_count_and_text_length() {
    let mut measurements = Vec::new();
    let mut record_measurements = Vec::new();
    for (arguments, length) in [(32, 10_000), (1_026, 200_000)] {
        let value = "駅🚉".repeat(length);
        let rest = vec!["actor"; arguments].join(", ");
        let source = format!(
            ":: start default\n:if accepts(\"{value}\", {rest})\n  > @ffee6p8\n    Accepted.\n-> END\n"
        );
        let directory = support::project(&source).unwrap();
        let mut writer = support::open(&directory).unwrap();
        writer.session.edit(|model| model.start_preview()).unwrap();
        let record = writer
            .session
            .model()
            .preview_trace()
            .unwrap()
            .events()
            .len()
            - 1;
        writer.trial.visible = true;
        writer.trial.trace.open = true;
        let mut mounted = mount_with(
            writer,
            |writer: &mut Writer| sized_box(flex_col((panel(writer, false),))),
            TestHarnessParams::DEFAULT.with_size((1000, 900)),
        );
        for place in [
            Place::Value(ValuePosition {
                record: RecordIndex::new(record),
                field: FieldIndex::new(4),
                part: PageIndex::new(3),
            }),
            Place::Record {
                index: RecordIndex::new(record),
                page: PageIndex::FIRST,
            },
        ] {
            mounted.state_mut().trial.trace.place = place;
            let (nodes, values) = rendered_values(&mut mounted);
            assert!(
                values
                    .iter()
                    .any(|text| text.starts_with("Argument 1 · String")),
                "{values:?}"
            );
            if matches!(place, Place::Record { .. }) {
                assert!(values.iter().any(|text| text == "Function"));
                assert!(values.iter().any(|text| text == "accepts"));
                assert!(values.iter().any(|text| text == "Argument 2 · Identifier"));
                assert!(values.iter().all(|text| text.len() <= 163));
                record_measurements.push(nodes);
            } else {
                let part = Section::Events
                    .record(
                        mounted.state().session.model().preview_trace().unwrap(),
                        record,
                    )
                    .unwrap()
                    .field(4)
                    .unwrap()
                    .part(PageIndex::new(3));
                assert!(value.contains(&part.value));
                assert!(!part.value.is_empty() && part.value.len() <= 1_003);
                assert!(values.iter().all(|text| text.len() <= 1_003));
                measurements.push(nodes);
            }
        }
    }
    assert_eq!(
        measurements[0], measurements[1],
        "argument node counts: {measurements:?}"
    );
    assert!(
        measurements.iter().all(|nodes| *nodes <= 72),
        "field controls stay within the measured budget"
    );
    eprintln!("argument node counts: {measurements:?}");
    assert_eq!(
        record_measurements[0], record_measurements[1],
        "record node counts: {record_measurements:?}"
    );
    assert!(record_measurements.iter().all(|nodes| *nodes <= 128));
    eprintln!("argument record node counts: {record_measurements:?}");
}

/// The trace panel as shown: how many accessibility nodes it mounts, and every value they hold.
fn rendered_values(mounted: &mut ViewHarness<Writer, impl Logic<Writer>>) -> (usize, Vec<String>) {
    mounted.settle();
    let tree = mounted.harness().access_tree();
    let mut pending = vec![tree.state().root()];
    let mut nodes = 0;
    let mut values = Vec::new();
    while let Some(node) = pending.pop() {
        nodes += 1;
        if let Some(value) = node.value() {
            values.push(value);
        }
        pending.extend(node.children());
    }
    (nodes, values)
}

#[test]
fn trace_list_record_and_complete_value_render_at_personal_scales() {
    let argument = "A captured argument remains fully inspectable. ".repeat(80);
    let source = format!(
        ":: start default\n:if accepts(\"{argument}\")\n  > @ffee6p8\n    Accepted.\n-> END\n"
    );
    for scale in [100, 200] {
        for (stage, place) in [
            (
                "list",
                Place::List {
                    page: PageIndex::FIRST,
                },
            ),
            (
                "record",
                Place::Record {
                    index: RecordIndex::new(0),
                    page: PageIndex::FIRST,
                },
            ),
            (
                "value",
                Place::Value(ValuePosition {
                    record: RecordIndex::new(0),
                    field: FieldIndex::new(4),
                    part: PageIndex::new(1),
                }),
            ),
        ] {
            let directory = support::project(&source).unwrap();
            let mut writer = support::open(&directory).unwrap();
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(WriterPresentationField::UiScale, scale)
                .unwrap();
            writer.session.edit(|model| model.start_preview()).unwrap();
            writer.trial.trace.open = true;
            writer.trial.trace.place = place;
            let background = writer.palette.canvas;
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| sized_box(flex_col((panel(writer, false),))).padding(24.px()),
                TestHarnessParams::default()
                    .with_size((1000, 1800))
                    .with_background(background),
            );
            let harness = mounted.harness_mut();
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_TRACE_NATIVE") {
                harness
                    .render()
                    .save(format!("{prefix}-{scale}-{stage}.png"))
                    .unwrap();
            }
        }
    }
}
