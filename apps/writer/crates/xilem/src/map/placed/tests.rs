use super::*;
use std::{cell::Cell, rc::Rc};
use xilem::masonry::accesskit;
use xilem::masonry::kurbo::{Point, Vec2};
use xilem::masonry::testing::TestHarnessParams;
use xilem::testing::ViewHarness;
use xilem::views::{button, label};
type State = (bool, Cell<usize>);

fn control(affine: Affine) -> impl WidgetView<State, Widget = Passthrough> {
    crate::keyed::keyed(
        (),
        placed(
            affine,
            button(label("Select beat"), |value: &mut State| value.0 = true),
        ),
    )
}
#[test]
fn placement_preserves_focus_and_child_identity_with_matching_pointer_and_accessibility_bounds() {
    let affine = Rc::new(Cell::new(Affine::translate((60., 30.))));
    let mut mounted = ViewHarness::with_params(
        (false, Cell::new(0)),
        {
            let affine = affine.clone();
            move |_: &mut State| control(affine.get())
        },
        TestHarnessParams::DEFAULT.with_size((400, 200)),
    );
    let child = mounted.root_widget().children()[0].children()[0].id();
    let target = mounted.harness_mut().make_dyn_tag_for_widget(child);
    mounted.harness_mut().focus_on(target);
    affine.set(Affine::translate((100., 50.)));
    mounted.settle();
    assert_eq!(
        mounted.root_widget().children()[0].children()[0].id(),
        child
    );
    let harness = mounted.harness();
    assert_eq!(harness.focused_widget_id(), Some(child));
    let button = harness.get_widget_with_id(child);
    let bounds = button
        .ctx()
        .window_transform()
        .transform_rect_bbox(button.ctx().border_box());
    assert!(bounds.x0 >= 100.);
    let tree = harness.access_tree();
    let mut pending = vec![tree.state().root()];
    let mut found = false;
    while let Some(node) = pending.pop() {
        if node.role() == accesskit::Role::Button {
            assert!(
                node.bounding_box().unwrap().x0 >= 100.,
                "{:?}",
                node.bounding_box()
            );
            found = true;
        }
        pending.extend(node.children());
    }
    assert!(found);
    let target = mounted.harness_mut().make_dyn_tag_for_widget(child);
    mounted.harness_mut().mouse_click_on(target, None);
    mounted.settle();
    assert!(
        mounted.state().0,
        "a click where the button is placed presses it"
    );
}

fn nested(outer: Affine, inner: Affine) -> impl WidgetView<State, Widget = Passthrough> {
    crate::keyed::keyed(
        (),
        placed(
            outer,
            placed(
                inner,
                button(label("Nested card"), |value: &mut State| value.0 = true),
            ),
        ),
    )
}
#[test]
fn parent_placement_preserves_an_independent_child_transform() {
    let affines = Rc::new(Cell::new((
        Affine::translate((60., 30.)),
        Affine::scale(0.5),
    )));
    let mut mounted = ViewHarness::with_params(
        (false, Cell::new(0)),
        {
            let affines = affines.clone();
            move |_: &mut State| {
                let (outer, inner) = affines.get();
                nested(outer, inner)
            }
        },
        TestHarnessParams::DEFAULT.with_size((400, 200)),
    );
    let child = mounted.root_widget().children()[0].children()[0].children()[0].id();
    let transform = |mounted: &ViewHarness<State, _>| {
        mounted
            .harness()
            .get_widget_with_id(child)
            .ctx()
            .window_transform()
    };
    let before = transform(&mounted);
    affines.set((Affine::translate((100., 50.)), Affine::scale(0.5)));
    mounted.settle();
    let actual = transform(&mounted);
    assert_eq!(
        (actual * Point::ORIGIN) - (before * Point::ORIGIN),
        Vec2::new(40., 20.)
    );
    assert_eq!(
        (actual * Point::new(20., 10.)) - (actual * Point::ORIGIN),
        Vec2::new(10., 5.)
    );
    affines.set((Affine::translate((100., 50.)), Affine::scale(0.75)));
    mounted.settle();
    let actual = transform(&mounted);
    assert_eq!(
        (actual * Point::new(20., 10.)) - (actual * Point::ORIGIN),
        Vec2::new(15., 7.5)
    );
}
