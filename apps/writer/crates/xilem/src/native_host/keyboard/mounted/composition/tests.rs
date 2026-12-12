//! A real host preedit lifetime guards the actual writing-view navigation callback.
use super::*;
use crate::native_host::keyboard::manuscript as native_fields;
use crate::{
    app::{App, tests::gallery_page},
    attention::EditingTarget,
    tests::support::{self, mounted::mount_with, writer::start_workers},
};
use std::fmt::Write as _;
use xilem::masonry::{
    accesskit::Role,
    core::{Ime as RootIme, TextEvent},
    testing::TestHarnessParams,
    widgets::TextArea,
};
use xilem::testing::{Query, ViewHarness};

#[test]
fn query_preedit_does_not_guard_manuscript_and_rejected_termination_releases_an_old_lease() {
    use crate::attention::PassageField;
    for ending in [
        Ime::Commit("é".into()),
        Ime::Preedit(String::new(), None),
        Ime::Disabled,
    ] {
        let (mut root, _signals) = mounted();
        let writer = Writer::from_session(Session::examples().unwrap(), None);
        let target = EditingTarget::capture(&writer).unwrap();
        let script = root.get_widget_with_tag(SCRIPT).unwrap().id();
        root.edit_widget(script, |mut widget| {
            widget.insert_prop(PassageField(Some(target.clone())));
        });
        let (mut initial, _) = context();
        initial.editing = Some(target);
        let attention = initial.attention.clone();
        let tag = root.get_widget_with_tag(TAG).unwrap().id();
        root.edit_widget(tag, |mut widget| {
            widget.insert_prop(KeyboardContext(Some(Arc::new(initial))));
        });
        root.focus_on(Some(field(&root, QUERY)));
        let mut keyboard = Keyboard::default();
        keyboard.event(&mut root, &WindowEvent::Ime(Ime::Preedit("é".into(), None)));
        assert!(
            !attention.is_composing(),
            "query composition has its own native lifetime"
        );
        root.focus_on(Some(field(&root, SCRIPT)));
        keyboard.event(&mut root, &WindowEvent::Ime(Ime::Preedit("é".into(), None)));
        assert!(attention.is_composing());
        let (mut refused, _) = context();
        refused.attention = attention.clone();
        root.edit_widget(tag, |mut widget| {
            widget.insert_prop(KeyboardContext(Some(Arc::new(refused))));
        });
        keyboard.event(&mut root, &WindowEvent::Ime(ending));
        assert!(
            !attention.is_composing(),
            "termination releases even when text delivery is refused"
        );
    }
}
fn open_writer(app: &App) -> &Writer {
    app.writer.as_ref().expect("an open Writer")
}

#[test]
fn preedit_survives_the_real_next_button_and_commit_reaches_the_same_native_field() {
    let source = ":: start default\n".to_owned()
        + &(1..=40).fold(String::new(), |mut out, n| {
            let _ = write!(out, "> @line_{n}\n  Line {n}.\n");
            out
        })
        + "-> END\n";
    let directory = support::project(&source).unwrap();
    let writer = support::open(&directory).unwrap();
    let original = writer.session.model().document().source_snapshot();
    let target = EditingTarget::capture(&writer).unwrap();
    let mut mounted = mount_with(
        App::with_writer(writer),
        gallery_page,
        TestHarnessParams::DEFAULT.with_size((900, 500)),
    );
    start_workers(&mut mounted, open_writer);
    let next = mounted.get(Query::new().name("Next beat entries").role(Role::Button));
    let field = native_fields::find(mounted.harness().root_widget().as_dyn(), &target).unwrap();
    let focus = mounted.harness_mut().make_dyn_tag_for_widget(field);
    mounted.harness_mut().focus_on(focus);
    mounted
        .harness_mut()
        .process_text_event(TextEvent::WindowFocusChange(true));
    let mut keyboard = Keyboard::default();
    let mut ime = |mounted: &mut ViewHarness<App, _>, window: Ime, root: RootIme| {
        keyboard.event(
            mounted.harness_mut().render_root(),
            &WindowEvent::Ime(window),
        );
        mounted
            .harness_mut()
            .process_text_event(TextEvent::Ime(root));
        mounted.settle();
    };
    ime(
        &mut mounted,
        Ime::Preedit("é".into(), None),
        RootIme::Preedit("é".into(), None),
    );
    assert!(open_writer(mounted.state()).attention.is_composing());
    mounted.harness_mut().accessibility_click_on(next);
    mounted.settle();
    let state = open_writer(mounted.state());
    assert_eq!(state.reading.window.start(), 0);
    assert!(!state.navigation.busy());
    assert!(state.status.contains("composition"));
    assert!(Arc::ptr_eq(
        &original,
        &state.session.model().document().source_snapshot()
    ));
    assert_eq!(
        native_fields::find(mounted.harness().root_widget().as_dyn(), &target),
        Some(field)
    );
    ime(
        &mut mounted,
        Ime::Commit("é".into()),
        RootIme::Commit("é".into()),
    );
    assert!(!open_writer(mounted.state()).attention.is_composing());
    let text = mounted
        .harness()
        .get_widget_with_id(field)
        .downcast::<TextArea<true>>()
        .unwrap()
        .text()
        .to_string();
    assert!(text.contains('é'));
    assert_eq!(open_writer(mounted.state()).session.model().draft(), text);
}
