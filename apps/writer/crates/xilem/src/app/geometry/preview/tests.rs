use super::*;

fn preview_bounds(mounted: &ViewHarness<App, impl Logic<App>>) -> Rect {
    labelled_bounds(mounted, "Conversation preview")
}

fn labelled_bounds(mounted: &ViewHarness<App, impl Logic<App>>, name: &str) -> Rect {
    let mut pending = vec![mounted.root_widget()];
    while let Some(widget) = pending.pop() {
        if support::native_label(mounted.harness(), widget.id()).as_deref() == Some(name) {
            return widget
                .ctx()
                .window_transform()
                .transform_rect_bbox(widget.ctx().border_box());
        }
        pending.extend(widget.children());
    }
    panic!("no widget labelled {name}");
}

/// Room under the head for the Configure preview slip to hang, as the host measures it at
/// 1280×720, so the head stays in reach; tests of the slip lying over the head set their own.
fn hang_slip(mounted: &mut ViewHarness<App, impl Logic<App>>) {
    mounted
        .state_mut()
        .writer
        .as_mut()
        .unwrap()
        .trial
        .settings
        .anchor = Some(recite_writer_app::trial::InputsAnchor {
        x: Some(0),
        head: 100,
        height: 1000,
    });
    mounted.settle();
}

#[test]
fn configuring_preview_uses_the_workspace_and_restores_retained_writing_and_reference() {
    for scale in [100, 200] {
        let directory = support::project(recite_writer_model::FIXTURE).unwrap();
        let mut writer = support::open(&directory).unwrap();
        writer.publish_reference().unwrap();
        let mut config = writer.config.clone();
        config.writer.presentation = config
            .writer
            .presentation
            .with_value(WriterPresentationField::UiScale, scale)
            .unwrap();
        writer.configure(config.clone());
        let mut app = App::with_writer(writer);
        app.preferences.config = config;
        let mut mounted = mount(app, page);
        mounted
            .harness_mut()
            .process_window_event(WindowEvent::Resize((1280, 720).into()));
        mounted.settle();
        let field = mounted.id("Manuscript");
        assert!(mounted.shows_text("Pinned snapshot"));
        mounted.replace_text("Manuscript", "Keep pending writing.");
        mounted.activate("Workspace");
        mounted.activate("Configure preview");
        hang_slip(&mut mounted);
        let expanded = preview_bounds(&mounted);
        assert!(expanded.height() > 320., "{scale}%: {expanded:?}");
        for width in [900, 1280] {
            mounted
                .harness_mut()
                .process_window_event(WindowEvent::Resize((width, 720).into()));
            mounted.settle();
            for name in ["Return to writing", "Done with preview inputs"] {
                let control = mounted.widget(name);
                let bounds = control
                    .ctx()
                    .window_transform()
                    .transform_rect_bbox(control.ctx().border_box());
                assert!(
                    bounds.x0 >= 0. && bounds.x1 <= f64::from(width) && bounds.y1 <= 720.,
                    "{scale}% {width}px {name}: {bounds:?}"
                );
            }
        }
        assert!(
            mounted
                .harness()
                .get_widget_with_id(field)
                .ctx()
                .is_stashed()
        );
        assert!(!mounted.shows_text("Pinned snapshot"));
        mounted
            .state_mut()
            .writer
            .as_mut()
            .unwrap()
            .trial
            .settings
            .variant = "formal".into();
        mounted.activate("Return to writing");
        assert_eq!(mounted.id("Manuscript"), field);
        assert!(
            !mounted
                .harness()
                .get_widget_with_id(field)
                .ctx()
                .is_stashed()
        );
        assert!(mounted.shows_text("Pinned snapshot"));
        let writer = mounted.state().writer.as_ref().unwrap();
        assert_eq!(writer.trial.settings.variant, "formal");
        assert_eq!(writer.session.model().draft(), "Keep pending writing.");
        assert!(!writer.trial.visible);
        assert!(!writer.trial.settings.open);
        mounted.activate("Workspace");
        mounted.activate("Configure preview");
        hang_slip(&mut mounted);
        mounted.activate("Return to writing");
        assert_eq!(mounted.id("Manuscript"), field);
        let writer = mounted.state().writer.as_ref().unwrap();
        assert!(!writer.trial.visible);
        assert!(!writer.trial.settings.open);
        assert_eq!(writer.trial.settings.variant, "formal");
        assert_eq!(writer.session.model().draft(), "Keep pending writing.");
    }
}

#[test]
fn current_run_stays_under_configuration_and_focus_retains_the_collapsed_reference() {
    let prose = "A long running conversation remains inspectable. ".repeat(80);
    let source = format!(":: start default\n> @ffee6p8\n  {prose}\n-> END\n");
    let directory = support::project(&source).unwrap();
    let mut writer = support::open(&directory).unwrap();
    writer.publish_reference().unwrap();
    writer.reading_context.pinned.as_mut().unwrap().collapsed = true;
    writer.change(|model| model.start_preview());
    let mut mounted = mount(App::with_writer(writer), page);
    let manuscript = mounted.id("Manuscript");
    let reference = mounted.id("Unpin reference");
    mounted.activate("Workspace");
    mounted.activate("Configure preview");
    hang_slip(&mut mounted);
    // The inputs open on a slip over the preview; the current run stays mounted beneath it.
    assert!(mounted.bounds("Continue preview").height() > 0.);
    assert!(mounted.bounds(field("Preview wording")).height() > 0.);
    assert!(
        mounted
            .harness()
            .get_widget_with_id(manuscript)
            .ctx()
            .is_stashed()
    );
    assert!(
        mounted
            .harness()
            .get_widget_with_id(reference)
            .ctx()
            .is_stashed()
    );
    mounted.type_text("Preview wording", "formal");
    mounted.state_mut().writer.as_mut().unwrap().toggle_focus();
    mounted.settle();
    assert!(
        !mounted
            .harness()
            .get_widget_with_id(manuscript)
            .ctx()
            .is_stashed()
    );
    assert!(
        !mounted
            .harness()
            .get_widget_with_id(reference)
            .ctx()
            .is_stashed()
    );
    assert!(
        mounted
            .state()
            .writer
            .as_ref()
            .unwrap()
            .reading_context
            .pinned
            .as_ref()
            .unwrap()
            .collapsed
    );
    mounted.state_mut().writer.as_mut().unwrap().toggle_focus();
    mounted.settle();
    assert!(
        mounted
            .harness()
            .get_widget_with_id(reference)
            .ctx()
            .is_stashed()
    );
    mounted.activate("Return to writing");
    assert_eq!(mounted.id("Manuscript"), manuscript);
    let writer = mounted.state().writer.as_ref().unwrap();
    assert_eq!(writer.trial.settings.variant, "formal");
    assert_eq!(writer.session.model().preview_page().unwrap().text, prose);
}

fn named_bounds(mounted: &mut ViewHarness<App, impl Logic<App>>, name: &str) -> Rect {
    let widget = mounted.widget(name);
    widget
        .ctx()
        .window_transform()
        .transform_rect_bbox(widget.ctx().border_box())
}

#[test]
fn preview_is_a_sheet_with_the_run_s_actions_in_its_head_and_speakers_in_the_margin() {
    let source = ":: start default\n> speaker=mara @ffee6p8\n  Hello there.\n> speaker=mara @rthh7ab\n  Still here.\n-> END\n";
    let directory = support::project(source).unwrap();
    let mut writer = support::open(&directory).unwrap();
    writer.change(|model| model.start_preview());
    writer.trial.visible = true;
    let mut mounted = mount(App::with_writer(writer), page);
    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((1280, 720).into()));
    mounted.settle();
    let pane = preview_bounds(&mounted);
    let paper = labelled_bounds(&mounted, "Transcript");
    // The paper rests on the desk, narrower than the pane.
    assert!(paper.width() + 16. <= pane.width(), "{paper:?} in {pane:?}");
    // Continue and the close icon sit in the head, above the transcript, the close at its right.
    let next = named_bounds(&mut mounted, "Continue preview");
    let close = named_bounds(&mut mounted, "Return to writing");
    assert!(
        next.y1 <= paper.y0 && close.y1 <= paper.y0,
        "{next:?} {close:?} {paper:?}"
    );
    assert!(close.x0 > next.x1, "{close:?} after {next:?}");
    assert!(mounted.shows_text("MARA"));
    mounted.activate("Continue preview");
    // The shown line joins the transcript with its speaker; the next line names its own.
    assert!(mounted.shows_text("Hello there."));
    assert!(mounted.shows_text("Still here."));
    assert!(mounted.shows_text("MARA"));
}

#[test]
fn a_slip_over_the_head_carries_its_start_action_and_keeps_its_inputs_open() {
    // The host measures the head and the room under it; these are the minimum window at 100%,
    // where one value fits under the head, and 1200×800 at 200%, where it does not.
    for (scale, (head, height), over_head) in [(100, (243, 650), false), (200, (275, 530), true)] {
        let directory = support::project(recite_writer_model::FIXTURE).unwrap();
        let mut writer = support::open(&directory).unwrap();
        let mut config = writer.config.clone();
        config.writer.presentation = config
            .writer
            .presentation
            .with_value(WriterPresentationField::UiScale, scale)
            .unwrap();
        writer.configure(config.clone());
        let mut app = App::with_writer(writer);
        app.preferences.config = config;
        let mut mounted = mount(app, page);
        mounted
            .harness_mut()
            .process_window_event(WindowEvent::Resize((1280, 720).into()));
        mounted.settle();
        mounted.activate("Workspace");
        mounted.activate("Configure preview");
        mounted
            .state_mut()
            .writer
            .as_mut()
            .unwrap()
            .trial
            .settings
            .anchor = Some(recite_writer_app::trial::InputsAnchor {
            x: Some(0),
            head,
            height,
        });
        mounted.settle();
        let start = mounted.find_in("Configure preview", "Start preview");
        assert_eq!(start.is_some(), over_head, "{scale}%");
        if !over_head {
            continue;
        }
        mounted.activate_in("Configure preview", "Start preview");
        let writer = mounted.state().writer.as_ref().unwrap();
        assert!(
            writer.trial.busy() || writer.session.model().preview_page().is_some(),
            "the slip's action starts the run"
        );
        // Preparation runs on a worker, so the run may already have started: the inputs stay
        // open while it prepares and close when it starts.
        assert_eq!(
            writer.trial.settings.open,
            writer.trial.busy(),
            "the inputs stay open until the run starts"
        );
    }
}

#[test]
fn a_speaker_named_reply_leaves_the_reply_tier_s_label_alone() {
    let directory = tempfile::tempdir().unwrap();
    for (file, contents) in [
        (
            "recite.project.toml",
            "format_version = 1\n[project]\ncontent_set = \"test\"\nversion = \"1\"\nschema = \"schema.json\"\n",
        ),
        (
            "schema.json",
            r#"{"schema_version":1,"speakers":{"Reply":{"display_name":"Harbourmaster"}}}"#,
        ),
        (
            "scene.recite",
            ":: start default\n> speaker=Reply @ffee6p8\n  Hello there.\n? @bqyvpqq\n  Hello yourself.\n  -> END\n",
        ),
    ] {
        std::fs::write(directory.path().join(file), contents).unwrap();
    }
    let mut writer = support::open(&directory).unwrap();
    writer.change(|model| model.start_preview());
    writer.trial.visible = true;
    if writer.preview_choices() == 0 {
        writer.session.advance_preview(None).unwrap();
    }
    assert_eq!(writer.preview_choices(), 1);
    writer.choose_preview(0);
    let mut mounted = mount(App::with_writer(writer), page);
    mounted.settle();
    assert!(mounted.shows_text("Hello yourself."));
    assert!(mounted.shows_text("HARBOURMASTER"));
    assert!(mounted.shows_text("REPLY"));
}
