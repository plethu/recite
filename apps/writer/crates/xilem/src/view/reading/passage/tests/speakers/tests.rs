//! Speakers in the margin and on the speaker control, by their schema display name.
use super::*;

#[test]
fn a_speaker_reads_by_its_schema_name_while_the_script_keeps_its_id() {
    let mut writer = Writer::from_session(crate::session::Session::examples().unwrap(), None);
    writer
        .follow_location(&recite_writer_session::location::Location {
            document: "floodgate_waterfall.recite".into(),
            ..Default::default()
        })
        .unwrap();
    writer.viewport.width = 1200.;
    let mut mounted = Mounted::new(writer, surface);
    mounted
        .state
        .change(|model| model.select(View::Passage("alarm_line".into())));
    mounted.settle();
    // The margin and the speaker control both use the schema's display name.
    assert!(mounted.contains_text("IVO MARSH"));
    assert!(mounted.contains_text("LÉA"));
    // The speaker control centres its one-line label in its least target.
    let control = bounds_of(&mounted, "Change speaker, Ivo Marsh…");
    let label = text_bounds(&mounted, "IVO MARSH")[0];
    let off_centre = (control.center().y - label.center().y).abs();
    assert!(off_centre <= 1., "{control:?} {label:?}");
    // The script still stores the id.
    let source = mounted.state.session.model().document().source().to_owned();
    assert!(source.contains("speaker=ivo @alarm_line"), "{source}");
}

/// Where the stable id of the line being written is drawn; only that line shows one.
fn shown_id<V: WidgetView<Writer, Widget = Passthrough>>(mounted: &Mounted<Writer, V>) -> Rect {
    let mut found = Vec::new();
    let mut pending = vec![mounted.harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if !widget.ctx().is_stashed()
            && widget.downcast::<ShapedText>().is_some_and(|text| {
                text.inner()
                    .displayed_text()
                    .starts_with(STABLE_ID_FIELD_PREFIX)
            })
        {
            found.push(
                widget
                    .ctx()
                    .window_transform()
                    .transform_rect_bbox(widget.ctx().border_box()),
            );
        }
        pending.extend(widget.children());
    }
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]
}

#[test]
fn a_long_speaker_name_wraps_in_the_margin_and_in_its_control() {
    const NAME: &str = "Harbourmaster Ilse Marrow of the Lower Quay";
    let directory = tempfile::tempdir().unwrap();
    for (file, contents) in [
        (
            "recite.project.toml",
            "format_version = 1\n[project]\ncontent_set = \"test\"\nversion = \"1\"\nschema = \"schema.json\"\n",
        ),
        (
            "schema.json",
            &format!(r#"{{"schema_version":1,"speakers":{{"ilse":{{"display_name":"{NAME}"}}}}}}"#),
        ),
        (
            "scene.recite",
            ":: start default\n> speaker=ilse @first\n  The tide's turned.\n> speaker=ilse @second\n  Bring the boats in.\n> speaker=ilse @third\n  Before the bell.\n-> END\n",
        ),
    ] {
        std::fs::write(directory.path().join(file), contents).unwrap();
    }
    let caps = NAME.to_uppercase();
    // A sheet, and full-bleed paper whose pad is narrower than the control's chevron at 200%.
    for (width, scale) in [(1200., 100), (1200., 200), (460., 100), (460., 200)] {
        let mut writer = open(&directory).unwrap();
        let mut config = writer.config.clone();
        config.writer.presentation = config
            .writer
            .presentation
            .with_value(WriterPresentationField::UiScale, scale)
            .unwrap();
        writer.configure(config);
        writer.viewport.width = width;
        let properties = crate::presentation::Theme::new(&writer.config.writer).properties;
        let mut mounted = Mounted::new(writer, surface);
        mounted.harness.set_default_properties(properties);
        mounted
            .state
            .change(|model| model.select(View::Passage("second".into())));
        mounted.settle();
        let at = format!("{width}px {scale}%");
        // Both the resting line's label and the speaker control of the line being written hold
        // the whole name on more than one line, inside the margin, clear of the lines' words.
        let line = bounds_of(&mounted, "Edit passage 1");
        let words = line.x0 + crate::presentation::control_inset(mounted.state.ui_scale());
        let one_line = f64::from(Sheet::Label.size(Page::of(&mounted.state))) * 2.;
        let labels = text_bounds(&mounted, &caps);
        assert_eq!(labels.len(), 3, "{at}: {labels:?}");
        for label in &labels {
            assert!(label.height() > one_line, "{at}: one line: {label:?}");
            assert!(label.x1 <= words, "{at}: {label:?} {line:?}");
        }
        // The control's words set where a resting label's do, so choosing a line keeps its
        // speaker's lines and place.
        let (resting, chosen, next) = (labels[0], labels[1], labels[2]);
        // The chosen line's id hangs below its wrapped name without reaching the next speaker.
        let id = shown_id(&mounted);
        assert!(id.y1 <= next.y0, "{at}: id {id:?} over {next:?}");
        assert!(
            approx::abs_diff_eq!(resting.x1, chosen.x1, epsilon = 1.)
                && approx::abs_diff_eq!(resting.width(), chosen.width(), epsilon = 1.)
                && approx::abs_diff_eq!(resting.height(), chosen.height(), epsilon = 1.),
            "{at}: {labels:?}"
        );
        // The control holds its wrapped label whole, HARBOURMASTER included, with the room a
        // one-line name has above and below it, so its plate and focus ring stay off the words;
        // its chevron hangs into the paper's pad without leaving the paper.
        let control = bounds_of(&mounted, &format!("Change speaker, {NAME}…"));
        let grid = super::grid(&mounted.state);
        let paper = resting.x1 - grid.margin - grid.pad;
        let room = super::choice::speaker_inset(&mounted.state);
        assert!(room >= 3., "{at}: {room}");
        assert!(
            control.y0 + room <= chosen.y0
                && chosen.y1 + room <= control.y1
                && control.x0 < chosen.x0
                && chosen.x1 <= control.x1
                && control.x0 >= paper - 1.,
            "{at}: {control:?} {labels:?} paper at {paper}"
        );
    }
}
