use super::*;
use crate::app::keyboard::{ModalSurface, SlipHead};
use xilem::winit::{
    dpi::PhysicalPosition,
    event::{DeviceId, MouseButton},
};

const SLIP: WidgetTag<SizedBox> = WidgetTag::named("outside-slip");
const HEAD: WidgetTag<SizedBox> = WidgetTag::named("outside-head");

/// Press and release `button` at `at`, returning whether the host took each event.
fn press(
    keyboard: &mut Keyboard,
    root: &mut RenderRoot,
    at: (f64, f64),
    button: MouseButton,
) -> (bool, bool) {
    let device_id = DeviceId::dummy();
    keyboard.event(
        root,
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(at.0, at.1),
        },
    );
    let mut input = |state| {
        keyboard.event(
            root,
            &WindowEvent::MouseInput {
                device_id,
                state,
                button,
            },
        )
    };
    (input(ElementState::Pressed), input(ElementState::Released))
}

/// A head with a slip below it in the mounted layer, and the centres of the slip and the head.
fn slip_under_a_head(root: &mut RenderRoot) -> ((f64, f64), (f64, f64)) {
    let head = NewWidget::new(SizedBox::empty().width(300.px()).height(100.px()))
        .with_tag(HEAD)
        .with_props(SlipHead(true));
    let slip = NewWidget::new(
        SizedBox::new(NewWidget::new(Label::new("Configure preview")))
            .width(200.px())
            .height(100.px()),
    )
    .with_tag(SLIP)
    .with_props(ModalSurface(true));
    let body = NewWidget::new(Flex::column().with_fixed(head).with_fixed(slip));
    let root_id = root.get_subwindow_root(0).id();
    root.edit_widget(root_id, |mut widget| {
        Passthrough::set_child(&mut widget.downcast(), body)
    });
    root.redraw();
    let centre = |tag: WidgetTag<SizedBox>| {
        let widget = root.get_widget_with_tag(tag).unwrap();
        let centre = widget
            .ctx()
            .window_transform()
            .transform_rect_bbox(widget.ctx().border_box())
            .center();
        (centre.x, centre.y)
    };
    (centre(SLIP), centre(HEAD))
}

#[test]
fn a_press_outside_the_preview_inputs_slip_puts_it_away_and_goes_no_further() {
    let (mut root, _signals) = mounted();
    let (slip, head) = slip_under_a_head(&mut root);
    let beside = (850., 450.);
    let mut keyboard = Keyboard::default();

    let (mut context, messages) = context();
    context.modal = Some(Modal::PreviewInputs);
    input::scope(&mut root, context);
    for (at, name) in [(slip, "the slip"), (head, "the head it hangs under")] {
        assert_eq!(
            press(&mut keyboard, &mut root, at, MouseButton::Left),
            (false, false),
            "a press on {name} reaches it"
        );
    }
    assert_eq!(
        press(&mut keyboard, &mut root, beside, MouseButton::Right),
        (false, false),
        "only the primary button puts the slip away"
    );
    assert!(messages.try_recv().is_err());
    assert_eq!(
        press(&mut keyboard, &mut root, beside, MouseButton::Left),
        (true, true),
        "a press beside the slip, and its release, go no further"
    );
    let invocation = messages
        .try_recv()
        .unwrap()
        .downcast::<Invocation>()
        .unwrap();
    assert_eq!(
        invocation.action,
        Action::DismissModal(Modal::PreviewInputs)
    );

    // Text being composed in a value keeps the slip open until it is committed, and the press
    // still goes no further.
    keyboard.event(&mut root, &WindowEvent::Ime(Ime::Preedit("é".into(), None)));
    assert_eq!(
        press(&mut keyboard, &mut root, beside, MouseButton::Left),
        (true, true)
    );
    assert!(messages.try_recv().is_err());
    keyboard.event(&mut root, &WindowEvent::Ime(Ime::Commit("é".into())));

    // Surfaces that close only by their own controls keep the press for what lies beneath.
    let (mut context, messages) = super::context();
    context.modal = Some(Modal::Settings);
    input::scope(&mut root, context);
    assert_eq!(
        press(&mut keyboard, &mut root, beside, MouseButton::Left),
        (false, false)
    );
    assert!(messages.try_recv().is_err());
}
