use super::*;
use crate::app::keyboard::ModalSurface;
use xilem::winit::{
    dpi::PhysicalPosition,
    event::{DeviceId, MouseButton},
};

const SLIP: WidgetTag<SizedBox> = WidgetTag::named("outside-slip");

fn press(keyboard: &mut Keyboard, root: &mut RenderRoot, at: (f64, f64)) -> (bool, bool) {
    let device_id = DeviceId::dummy();
    keyboard.event(
        root,
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(at.0, at.1),
        },
    );
    let mut button = |state| {
        keyboard.event(
            root,
            &WindowEvent::MouseInput {
                device_id,
                state,
                button: MouseButton::Left,
            },
        )
    };
    (
        button(ElementState::Pressed),
        button(ElementState::Released),
    )
}

#[test]
fn a_press_outside_the_preview_inputs_slip_puts_it_away_and_goes_no_further() {
    let (mut root, _signals) = mounted();
    let slip = NewWidget::new(
        SizedBox::new(NewWidget::new(Label::new("Configure preview")))
            .width(200.px())
            .height(100.px()),
    )
    .with_tag(SLIP)
    .with_props(ModalSurface(true));
    let body = NewWidget::new(
        Flex::column()
            .with_fixed(NewWidget::new(SizedBox::empty().height(100.px())))
            .with_fixed(slip),
    );
    let root_id = root.get_layer_root(0).id();
    root.edit_widget(root_id, |mut widget| {
        Passthrough::set_child(&mut widget.downcast(), body)
    });
    root.redraw();
    let slip = root.get_widget_with_tag(SLIP).unwrap();
    let centre = slip
        .ctx()
        .window_transform()
        .transform_rect_bbox(slip.ctx().border_box())
        .center();
    let mut keyboard = Keyboard::default();

    let (mut context, messages) = context();
    context.modal = Some(Modal::PreviewInputs);
    input::scope(&mut root, context);
    assert_eq!(
        press(&mut keyboard, &mut root, (centre.x, centre.y)),
        (false, false),
        "a press on the slip reaches it"
    );
    assert!(messages.try_recv().is_err());
    assert_eq!(
        press(&mut keyboard, &mut root, (600., 400.)),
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

    // Other modal surfaces keep their own policy.
    let (mut context, messages) = super::context();
    context.modal = Some(Modal::Settings);
    input::scope(&mut root, context);
    assert_eq!(
        press(&mut keyboard, &mut root, (600., 400.)),
        (false, false)
    );
    assert!(messages.try_recv().is_err());
}
