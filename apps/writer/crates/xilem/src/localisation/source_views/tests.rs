use super::*;
use crate::tests::support::mounted::mount_with;
use recite_config::WriterPresentationField;
use recite_core::po::PoDocument;
use recite_writer_app::localisation::refresh::UpdateIndex;
use recite_writer_model::SpeakerNames;
use recite_writer_session::localisation::catalogue::RefreshPreview;
use std::fmt::Write as _;
use std::sync::Arc;
use xilem::masonry::{accesskit::Role, testing::TestHarnessParams};

#[test]
fn source_review_and_language_selection_render_at_personal_scales() {
    for scale in [100, 200] {
        for stage in ["languages", "selected-language", "source-review"] {
            let (_directory, mut writer, mut driver) = fixture();
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(WriterPresentationField::UiScale, scale)
                .unwrap();
            if stage == "source-review" {
                writer.session.edit(|model| {
                    model.set_draft("The last tram crosses the harbour; this source is applied but remains unsaved.".into());
                    model.apply()
                }).unwrap();
                writer.review_catalogue_sources();
                driver.finish(&mut writer);
            } else {
                writer.new_catalogue();
                writer.localisation.creation.query = "fr".into();
                writer.search_catalogue_languages();
                if stage == "selected-language" {
                    writer.localisation.creation.selected = "fr-CA".into();
                }
            }
            let background = writer.palette.canvas;
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| crate::view::writer(writer),
                TestHarnessParams::default()
                    .with_size((1280, 800))
                    .with_background(background),
            );
            let harness = mounted.harness_mut();
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_CATALOGUE_SOURCES") {
                let stem = format!("{prefix}-{scale}-{stage}");
                harness.render().save(format!("{stem}.png")).unwrap();
                super::visual::reveal(
                    harness,
                    if stage == "source-review" {
                        "Apply source updates to PO"
                    } else {
                        "Create catalogue"
                    },
                );
                harness
                    .render()
                    .save(format!("{stem}-actions.png"))
                    .unwrap();
            }
        }
    }
}

#[test]
fn source_refresh_review_cost_depends_on_shown_rows_not_entries_or_source_length() {
    let mut measurements = Vec::new();
    for (count, length) in [(1_026, 10_000), (10_260, 200_000)] {
        let (_directory, mut writer, _driver) = fixture();
        let mut before = String::new();
        let mut after = String::new();
        for index in 0..count {
            let _ = write!(
                before,
                "msgctxt \"line_{index}\"\nmsgid \"Original {index}\"\nmsgstr \"Translated\"\n\n"
            );
            let source = if index == 0 {
                "x".repeat(length)
            } else {
                format!("Updated {index}")
            };
            let _ = write!(
                after,
                "msgctxt \"line_{index}\"\nmsgid \"{source}\"\nmsgstr \"\"\n\n"
            );
        }
        let owner = writer.localisation.slot.owner_mut().unwrap();
        owner.catalogue.document = Arc::new(PoDocument::parse(before).unwrap());
        let preview = RefreshPreview::prepare(&owner.catalogue, after).unwrap();
        assert_eq!(preview.changes.len(), count);
        let refresh = refresh::Refresh::new(preview, &SpeakerNames::default());
        assert!(refresh.rows.iter().all(|row| {
            let bounded = |value: &Option<String>| {
                value
                    .as_ref()
                    .is_none_or(|value| value.chars().count() <= 1_001)
            };
            bounded(&row.source.before) && bounded(&row.source.after) && bounded(&row.detail)
        }));
        writer.localisation.refresh = Some(refresh);
        writer.localisation.destination = Destination::Refresh;
        let mut mounted = mount_with(
            writer,
            |writer: &mut Writer| crate::view::writer(writer),
            TestHarnessParams::DEFAULT.with_size((1280, 800)),
        );
        let harness = mounted.harness_mut();
        let tree = harness.access_tree();
        let mut pending = vec![tree.state().root()];
        let (mut nodes, mut apply) = (0, 0);
        while let Some(node) = pending.pop() {
            nodes += 1;
            apply += usize::from(
                node.role() == Role::Button
                    && node.label().as_deref() == Some("Apply source updates to PO"),
            );
            pending.extend(node.children());
        }
        assert_eq!(apply, 1);
        measurements.push(nodes);
        println!(
            "{count} changes / {length} source characters: {nodes} mounted nodes, one Apply action"
        );
    }
    assert_eq!(measurements[0], measurements[1]);
}

#[test]
fn source_updates_are_rows_that_accept_or_keep_and_open_their_diff() {
    let (_directory, mut writer, _driver) = fixture();
    let before = "msgctxt \"a\"\nmsgid \"One\"\nmsgstr \"Un\"\n\nmsgctxt \"b\"\nmsgid \"Two\"\nmsgstr \"Deux\"\n";
    let after = "msgctxt \"a\"\nmsgid \"One!\"\nmsgstr \"\"\n\nmsgctxt \"b\"\nmsgid \"Two!\"\nmsgstr \"\"\n";
    let owner = writer.localisation.slot.owner_mut().unwrap();
    owner.catalogue.document = Arc::new(PoDocument::parse(before).unwrap());
    let preview = RefreshPreview::prepare(&owner.catalogue, after.into()).unwrap();
    writer.localisation.refresh = Some(refresh::Refresh::new(preview, &SpeakerNames::default()));
    writer.localisation.destination = Destination::Refresh;
    writer.keep_source_update(UpdateIndex::new(0), true);
    writer.toggle_source_update(UpdateIndex::new(1));
    let refresh = writer.localisation.refresh.as_ref().unwrap();
    assert!(refresh.is_kept(UpdateIndex::new(0)) && !refresh.is_kept(UpdateIndex::new(1)));
    assert!(refresh.kept.contains("a"));
    assert!(
        refresh.open.contains(&UpdateIndex::new(1)) && !refresh.open.contains(&UpdateIndex::new(0))
    );
    let mut mounted = mount_with(
        writer,
        |writer: &mut Writer| crate::view::writer(writer),
        TestHarnessParams::DEFAULT.with_size((1280, 800)),
    );
    let harness = mounted.harness_mut();
    let tree = harness.access_tree();
    let mut pending = vec![tree.state().root()];
    let (mut keeps, mut accepts, mut diffs) = (0, 0, 0);
    let mut names = std::collections::BTreeSet::new();
    while let Some(node) = pending.pop() {
        let label = node.label().or_else(|| node.value()).unwrap_or_default();
        keeps += usize::from(label.starts_with("Keep · "));
        accepts += usize::from(label.starts_with("Accept · "));
        if label.starts_with("Keep · ") || label.starts_with("Accept · ") {
            // A compact pair centred in its row, never stretched to the row's height.
            let height = node.bounding_box().map_or(0., |bounds| bounds.height());
            assert!((24. ..=34.).contains(&height), "{label}: {height}");
        }
        diffs += usize::from(node.role() == Role::Label && label == "Previous source");
        if node.role() == Role::Button || label.contains(" · ") {
            names.insert(label);
        }
        pending.extend(node.children());
    }
    assert_eq!((keeps, accepts, diffs), (2, 2, 1));
    // Each row leads with its source line, and its name and its choices name the line apart.
    for name in [
        "Changed · Two! · b",
        "Accept · Changed · One! · a",
        "Keep · Changed · Two! · b",
    ] {
        assert!(names.contains(name), "{name} in {names:?}");
    }
    let writer = mounted.state_mut();
    writer.toggle_source_update(UpdateIndex::new(1));
    writer.keep_source_update(UpdateIndex::new(0), false);
    let refresh = writer.localisation.refresh.as_ref().unwrap();
    assert!(refresh.open.is_empty() && refresh.kept.is_empty());
}
