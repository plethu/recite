use super::*;
use crate::{
    keyed::keyed,
    presentation::slip::OFFSET,
    tests::support::mounted::{Drive, Logic, Query, ViewHarness, mount},
};
use recite_config::WriterPresentationField;
use xilem::{
    WidgetView,
    masonry::{accesskit::Role, core::WindowEvent, widgets::Passthrough},
};

fn surface(writer: &mut Writer) -> impl WidgetView<Writer, Widget = Passthrough> + use<> {
    keyed((), crate::view::writer(writer))
}

#[test]
fn preview_submission_retains_identity_through_preparation_cancellation_and_restart() {
    let directory = project(SOURCE).unwrap();
    for scale in [100, 200] {
        let mut writer = open(&directory).unwrap();
        let mut config = writer.config.clone();
        config.writer.presentation = config
            .writer
            .presentation
            .with_value(WriterPresentationField::UiScale, scale)
            .unwrap();
        writer.configure(config);
        writer.configure_trial();
        // Room under the head for the slip to hang, so the head's own action is the one followed.
        writer.trial.settings.anchor = Some(recite_writer_app::trial::InputsAnchor {
            x: Some(0),
            head: 100,
            height: 1000,
        });
        let (sender, mut requests) = async_mpsc::unbounded_channel();
        let mut mounted = mount(writer, surface);
        mounted.state_mut().trial.sender = Some(sender);
        let submit = mounted.id("Start preview");
        assert!(mounted.shows_text("Preview wording"));
        mounted.activate("Start preview");
        let request = requests.try_recv().unwrap();
        assert_eq!(mounted.id("Preparing preview…"), submit);
        assert!(
            mounted
                .harness()
                .get_widget_with_id(submit)
                .ctx()
                .is_disabled()
        );
        mounted.activate("Cancel preparation");
        assert_eq!(mounted.id("Cancelling preparation…"), submit);
        assert!(mounted.widget("Cancel preparation").ctx().is_disabled());
        assert!(matches!(
            finish(mounted.state_mut(), request).unwrap(),
            Some(Retired::Prepared(_))
        ));
        mounted.settle();
        assert_eq!(mounted.id("Start preview"), submit);
        mounted.activate("Start preview");
        assert!(
            finish(mounted.state_mut(), requests.try_recv().unwrap())
                .unwrap()
                .is_none()
        );
        mounted.settle();
        assert_eq!(mounted.id("Restart preview"), submit);
        assert!(mounted.shows_text("Hello."));
        for width in [1280, 900] {
            mounted.state_mut().viewport.width = f64::from(width);
            mounted
                .harness_mut()
                .process_window_event(WindowEvent::Resize((width, 650).into()));
            for configuring in [true, false] {
                mounted.state_mut().trial.settings.open = configuring;
                mounted.settle();
                let widget = mounted.harness().get_widget_with_id(submit);
                let bounds = widget
                    .ctx()
                    .window_transform()
                    .transform_rect_bbox(widget.ctx().border_box());
                assert!(
                    bounds.x0 >= 0.
                        && bounds.x1 <= f64::from(width)
                        && bounds.y0 >= 0.
                        && bounds.y1 <= 650.,
                    "{scale}% {width} configuring={configuring}: {bounds:?}"
                );
            }
        }
        mounted.activate("Restart preview");
        assert!(matches!(
            finish(mounted.state_mut(), requests.try_recv().unwrap()).unwrap(),
            Some(Retired::Preview(_))
        ));
        mounted.settle();
        assert_eq!(mounted.id("Restart preview"), submit);
    }
}

#[test]
fn diagnostics_use_natural_height_inside_the_existing_scrolling_body() {
    for scale in [100, 200] {
        for long in [false, true] {
            let directory = project(SOURCE).unwrap();
            let mut writer = open(&directory).unwrap();
            let mut config = writer.config.clone();
            config.writer.presentation = config
                .writer
                .presentation
                .with_value(WriterPresentationField::UiScale, scale)
                .unwrap();
            writer.configure(config);
            writer.trial.preparation = Preparation::Idle(Outcome::Failed(if long {
                "A diagnostic line.\n".repeat(100) + "End of full diagnostic."
            } else {
                "A short diagnostic.".into()
            }));
            writer.review_trial_inputs();
            let mut mounted = mount(writer, surface);
            let tree = mounted.harness().access_tree();
            let mut pending = vec![tree.state().root()];
            let diagnostic = loop {
                let node = pending.pop().expect("diagnostic group");
                if node.label().as_deref() == Some("Preview preparation diagnostic") {
                    break node;
                }
                pending.extend(node.children());
            };
            let height = diagnostic.bounding_box().unwrap().height();
            let mut ancestor = diagnostic;
            let viewport = loop {
                ancestor = ancestor.parent().expect("outer preview viewport");
                if ancestor.data().role() == Role::ScrollView {
                    break ancestor.bounding_box().unwrap().height();
                }
            };
            let factor = f64::from(scale) / 100.;
            assert!(viewport > 0. && viewport <= 900.);
            if long {
                assert!(height > viewport, "long reports use the outer scroll area");
                assert!(mounted.shows_text("End of full diagnostic."));
            } else {
                assert!(
                    height < 120. * factor,
                    "short reports must not reserve an empty panel: {height}"
                );
            }
        }
    }
}

#[test]
fn a_slip_over_the_head_carries_preparation_and_its_cancel() {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(WriterPresentationField::UiScale, 200)
        .unwrap();
    writer.configure(config);
    writer.configure_trial();
    let (sender, mut requests) = async_mpsc::unbounded_channel();
    let mut mounted = mount(writer, surface);
    mounted.state_mut().trial.sender = Some(sender);
    // Unmeasured, the slip lies over the head and carries its action.
    let slip = "Configure preview";
    let submit = mounted.find_in(slip, "Start preview").unwrap();
    assert!(mounted.find_in(slip, "Cancel preparation").is_none());
    mounted.activate_in(slip, "Start preview");
    let request = requests.try_recv().unwrap();
    assert_eq!(mounted.find_in(slip, "Preparing preview…"), Some(submit));
    // The head under the slip is out of reach, so its own copy is not offered twice.
    assert!(mounted.shows_text("Preparing preview… You can keep editing."));
    assert!(
        mounted
            .harness()
            .get_widget_with_id(submit)
            .ctx()
            .is_disabled()
    );
    assert!(
        mounted.shows_text("Preparing preview…"),
        "the slip carries the head's status while it covers it"
    );
    assert!(mounted.state().trial.settings.open, "the inputs stay open");
    // At 200% in the minimum window, the action keeps the heading row and Cancel preparation sits
    // on the status line under it, inside the window, so a second press cannot cancel.
    mounted.state_mut().viewport.width = 900.;
    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((900, 650).into()));
    mounted.settle();
    let cancel = mounted.find_in(slip, "Cancel preparation").unwrap();
    let close = mounted.find_in(slip, "Done with preview inputs").unwrap();
    let bounds = |id| {
        let widget = mounted.harness().get_widget_with_id(id);
        widget
            .ctx()
            .window_transform()
            .transform_rect_bbox(widget.ctx().border_box())
    };
    let preparing = bounds(submit);
    let cancel = bounds(cancel);
    assert!(
        cancel.y0 >= preparing.y1 && cancel.x1 <= 900. && cancel.y1 <= 650.,
        "{preparing:?} {cancel:?}"
    );
    // The heading row keeps the action's full face beside the close icon, inside the window.
    let close = bounds(close);
    assert!(
        preparing.x1 <= close.x0 && close.x1 <= 900.,
        "{preparing:?} {close:?}"
    );
    assert!(
        approx::abs_diff_eq!(preparing.center().y, close.center().y, epsilon = 1.),
        "one heading row: {preparing:?} {close:?}"
    );
    mounted.activate_in(slip, "Cancel preparation");
    assert_eq!(
        mounted.find_in(slip, "Cancelling preparation…"),
        Some(submit)
    );
    assert!(matches!(
        finish(mounted.state_mut(), request).unwrap(),
        Some(Retired::Prepared(_))
    ));
    mounted.settle();
    assert_eq!(mounted.find_in(slip, "Start preview"), Some(submit));
    assert!(mounted.find_in(slip, "Cancel preparation").is_none());
}

/// A run preparing its restart, the head's widest state, at `width` × `height` and `scale`%.
fn preparing(width: u32, height: u32, scale: u16) -> ViewHarness<Writer, impl Logic<Writer>> {
    let directory = project(SOURCE).unwrap();
    let mut writer = open(&directory).unwrap();
    let mut config = writer.config.clone();
    config.writer.presentation = config
        .writer
        .presentation
        .with_value(WriterPresentationField::UiScale, scale)
        .unwrap();
    writer.configure(config);
    let (sender, mut requests) = async_mpsc::unbounded_channel();
    let mut mounted = mount(writer, surface);
    mounted.state_mut().trial.sender = Some(sender);
    mounted.state_mut().viewport.width = f64::from(width);
    mounted
        .harness_mut()
        .process_window_event(WindowEvent::Resize((width, height).into()));
    mounted.settle();
    // A finished run gives the head its Context toggle; its restart then holds in preparation.
    mounted.state_mut().start_trial();
    finish(mounted.state_mut(), requests.try_recv().unwrap()).unwrap();
    mounted.settle();
    mounted.state_mut().start_trial();
    mounted.settle();
    mounted
}

const HEAD_ACTIONS: [&str; 6] = [
    "Continue preview",
    "Preparing preview…",
    "Cancel preparation",
    "Configure preview",
    "Preview context",
    "Preview trace",
];

#[test]
fn a_preparing_run_keeps_the_head_s_actions_in_the_window() {
    for (width, height, scale) in [
        (1200, 800, 100),
        (1200, 800, 200),
        (900, 650, 100),
        (900, 650, 200),
    ] {
        let mut mounted = preparing(width, height, scale);
        let actions: Vec<_> = HEAD_ACTIONS
            .into_iter()
            .map(|name| (name, mounted.bounds(name)))
            .collect();
        let size = format!("{width}×{height} at {scale}%");
        for (name, bounds) in &actions {
            assert!(
                bounds.x0 >= 0. && bounds.x1 <= f64::from(width),
                "{size}: {name} leaves the window: {bounds:?}"
            );
        }
        for (index, (name, bounds)) in actions.iter().enumerate() {
            for (other, other_bounds) in &actions[index + 1..] {
                assert!(
                    bounds.intersect(*other_bounds).area() < 1.,
                    "{size}: {name} overlaps {other}: {bounds:?} {other_bounds:?}"
                );
            }
        }
    }
}

#[test]
fn the_head_s_actions_share_one_row_under_the_title_where_it_fits() {
    let tops = |width, height| {
        let mut mounted = preparing(width, height, 100);
        let title = mounted.bounds("Return to writing");
        let tops: Vec<_> = HEAD_ACTIONS
            .into_iter()
            .map(|name| mounted.bounds(name).y0)
            .collect();
        assert!(
            tops.iter().all(|top| *top >= title.y1),
            "{width}×{height}: an action sits beside the title: {tops:?}"
        );
        tops
    };
    let one_row = |tops: &[f64]| tops.iter().all(|top| (top - tops[0]).abs() < 1.);
    assert!(
        one_row(&tops(1200, 800)),
        "the default window gives the views of the run a second row"
    );
    assert!(
        !one_row(&tops(900, 650)),
        "the minimum window keeps a preparing run's actions in one row"
    );
}

#[test]
fn configure_preview_s_slip_keeps_its_width_where_the_paper_s_edge_stops_it() {
    let mut mounted = preparing(1200, 800, 100);
    let slip = || Query::new().name("Configure preview").role(Role::Dialog);
    let hung_at = |mounted: &mut ViewHarness<Writer, _>, x| {
        // Room under the head for the slip to hang from Configure… at `x`.
        mounted.state_mut().trial.settings.anchor = Some(recite_writer_app::trial::InputsAnchor {
            x,
            head: 100,
            height: 1000,
        });
        mounted.state_mut().trial.settings.open = true;
        mounted.settle();
        mounted.bounds(slip())
    };
    let free = hung_at(&mut mounted, Some(0));
    let stopped = hung_at(&mut mounted, Some(10_000));
    let paper = mounted.bounds(Query::new().name("Transcript").role(Role::ScrollView));
    assert!(
        approx::abs_diff_eq!(stopped.width(), free.width(), epsilon = 0.5),
        "free {free:?}, stopped {stopped:?}"
    );
    assert!(
        stopped.x1 <= paper.x1 && paper.x1 - stopped.x1 < 2. * OFFSET,
        "stopped {stopped:?}, paper {paper:?}"
    );
}
