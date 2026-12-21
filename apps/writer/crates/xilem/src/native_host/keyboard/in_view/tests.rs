use super::*;
use crate::app::{App, tests::gallery_page};
use crate::tests::support::mounted::{ViewHarness, mount};
use xilem::masonry::core::WindowEvent as MasonryEvent;

#[test]
fn only_a_viewport_that_shrank_past_the_line_reveals_it() {
    let viewport = Rect::new(0., 100., 800., 400.);
    let inside = Rect::new(40., 300., 700., 330.);
    let below = Rect::new(40., 390., 700., 420.);
    assert!(shrank_away(Some(500.), viewport, below));
    assert!(!shrank_away(Some(500.), viewport, inside));
    // Growing, holding or first seeing the viewport moves nothing.
    assert!(!shrank_away(Some(300.), viewport, below));
    assert!(!shrank_away(Some(200.), viewport, below));
    assert!(!shrank_away(None, viewport, below));
}

#[test]
fn a_viewport_that_regains_its_height_returns_unless_the_writer_scrolled() {
    let mut writer =
        crate::Writer::from_session(crate::session::Session::examples().unwrap(), None);
    writer.edit_beat(0);
    let mut mounted = mount(App::with_writer(writer), gallery_page);
    let mut keyboard = Keyboard::default();
    let mut resize = |mounted: &mut ViewHarness<App, _>, height: u32| {
        mounted
            .harness_mut()
            .process_window_event(MasonryEvent::Resize((1200, height).into()));
        mounted.settle_with(|root| keyboard.synchronize(root));
        let root = mounted.harness_mut().render_root();
        let portal = super::super::reading::manuscript(root, None).unwrap().id();
        (portal, viewport_pos(root, portal).unwrap().y)
    };
    assert_eq!(resize(&mut mounted, 800).1, 0.);
    let (portal, nudged) = resize(&mut mounted, 330);
    assert!(nudged > 0., "the line stays in view: {nudged}");
    assert_eq!(resize(&mut mounted, 800).1, 0.);

    resize(&mut mounted, 330);
    let scrolled = nudged + 10.;
    mounted
        .harness_mut()
        .render_root()
        .edit_widget(portal, |mut widget| {
            Portal::set_viewport_pos(
                &mut widget.downcast::<Portal<Flex>>(),
                Point::new(0., scrolled),
            );
        });
    assert_eq!(resize(&mut mounted, 800).1, scrolled);
}
