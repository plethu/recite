use super::*;
use crate::app::keyboard::{DefaultFocus, FallbackFocus, ModalSurface, ReturnFocus};
use xilem::masonry::core::CollectionWidget;

/// Focus never falls out of the window: when the focused control goes away, as Continue after a
/// preview step or the line under a view switch, its marked successor takes focus, and without
/// one the marked fallback, such as the chosen view segment.
#[test]
fn focus_that_loses_its_control_moves_to_the_marked_successor_before_the_fallback() {
    let (mut root, _signals) = mounted();
    let mut keyboard = Keyboard::default();
    let card = root.get_widget_with_tag(MAP).unwrap().id();
    let result = root.get_widget_with_tag(RESULT).unwrap().id();
    root.edit_widget(result, |mut widget| widget.insert_prop(ReturnFocus(true)));
    keyboard.synchronize(&mut root);
    assert!(root.focused_widget().is_some(), "the window holds focus");
    root.focus_on(Some(card));
    // The card's place now holds the chosen segment; the card itself is gone.
    let segment = NewWidget::new(Button::with_text("Map")).with_props(FallbackFocus(true));
    let segment_id = segment.id();
    let place = root.get_subwindow_root(0).children()[0].children()[0].children()[1].id();
    root.edit_widget(place, |mut widget| {
        SizedBox::set_child(&mut widget.downcast::<SizedBox>(), segment);
    });
    assert_eq!(root.focused_widget(), None, "the card took focus with it");
    keyboard.synchronize(&mut root);
    assert_eq!(root.focused_widget(), Some(result), "the successor first");
    // The successor goes too: the fallback takes focus.
    let body = root.get_subwindow_root(0).children()[0].id();
    root.edit_widget(body, |mut widget| {
        Flex::remove(&mut widget.downcast::<Flex>(), 2);
    });
    assert_eq!(root.focused_widget(), None);
    keyboard.synchronize(&mut root);
    assert_eq!(root.focused_widget(), Some(segment_id));
}

/// A switched workspace mounts its manuscript only once its layout has reported its width, so
/// the pass that sees focus go may find nothing to take it; a later pass gives it on.
#[test]
fn focus_lost_while_nothing_can_take_it_goes_to_what_mounts_next() {
    let (mut root, _signals) = mounted();
    let mut keyboard = Keyboard::default();
    let card = root.get_widget_with_tag(MAP).unwrap().id();
    keyboard.synchronize(&mut root);
    root.focus_on(Some(card));
    keyboard.synchronize(&mut root);
    let place = root.get_subwindow_root(0).children()[0].children()[0].children()[1].id();
    root.edit_widget(place, |mut widget| {
        SizedBox::set_child(
            &mut widget.downcast::<SizedBox>(),
            NewWidget::new(Label::new("Measuring")),
        );
    });
    assert_eq!(root.focused_widget(), None, "the card took focus with it");
    keyboard.synchronize(&mut root);
    // The workspace mounts its controls in a later pass.
    let segment = NewWidget::new(Button::with_text("Map")).with_props(FallbackFocus(true));
    let segment_id = segment.id();
    root.edit_widget(place, |mut widget| {
        SizedBox::set_child(&mut widget.downcast::<SizedBox>(), segment);
    });
    keyboard.synchronize(&mut root);
    assert_eq!(root.focused_widget(), Some(segment_id));
}

#[test]
fn a_control_that_becomes_unavailable_inside_a_modal_surface_gives_focus_to_its_successor() {
    const START: WidgetTag<Button> = WidgetTag::named("slip-start");
    let (mut root, _signals) = mounted();
    let mut keyboard = Keyboard::default();
    let card = root.get_widget_with_tag(MAP).unwrap().id();
    // The card's box stands in for the Configure preview slip, the card for its Start, and a
    // second marked button for Cancel preparation; the active result outside stays marked too.
    let mut pending = vec![root.get_subwindow_root(0)];
    let mut surface = None;
    while let Some(widget) = pending.pop() {
        if widget.downcast::<SizedBox>().is_some()
            && widget.children().iter().any(|child| child.id() == card)
        {
            surface = Some(widget.id());
        }
        pending.extend(widget.children());
    }
    let surface = surface.unwrap();
    root.edit_widget(surface, |mut widget| {
        widget.insert_prop(ModalSurface(true));
        SizedBox::set_child(
            &mut widget.downcast::<SizedBox>(),
            NewWidget::new(
                Flex::row()
                    .with_fixed(
                        NewWidget::new(Button::with_text("Start preview"))
                            .with_tag(START)
                            .with_props(ReturnFocus(true)),
                    )
                    .with_fixed(
                        NewWidget::new(Button::with_text("Cancel preparation"))
                            .with_props(ReturnFocus(true)),
                    )
                    // The slip's first field, which focus enters on.
                    .with_fixed(
                        NewWidget::new(Button::with_text("Use source language only"))
                            .with_props(DefaultFocus(true)),
                    ),
            ),
        );
    });
    let result = root.get_widget_with_tag(RESULT).unwrap().id();
    root.edit_widget(result, |mut widget| widget.insert_prop(ReturnFocus(true)));
    let start = root.get_widget_with_tag(START).unwrap().id();
    let cancel = root.get_widget(surface).unwrap().children()[0].children()[1].id();
    let (mut configuring, _) = context();
    configuring.modal = Some(Modal::PreviewInputs);
    input::scope(&mut root, configuring);
    keyboard.synchronize(&mut root);
    root.focus_on(Some(start));
    keyboard.synchronize(&mut root);
    assert_eq!(root.focused_widget(), Some(start));
    // Pressing Start makes it unavailable while the preview prepares, which drops its focus.
    root.edit_widget(start, |mut widget| widget.ctx.set_disabled(true));
    root.redraw();
    keyboard.synchronize(&mut root);
    assert_eq!(
        root.focused_widget(),
        Some(cancel),
        "focus stays in the slip"
    );
    // A control without the mark, such as a paging button at its last page, gives focus to the
    // surface's default instead, never to an action that would restart the run.
    let field = root.get_widget(surface).unwrap().children()[0].children()[2].id();
    root.edit_widget(cancel, |mut widget| widget.insert_prop(ReturnFocus(false)));
    root.edit_widget(start, |mut widget| widget.ctx.set_disabled(false));
    root.focus_on(Some(cancel));
    keyboard.synchronize(&mut root);
    root.edit_widget(cancel, |mut widget| widget.ctx.set_disabled(true));
    root.redraw();
    keyboard.synchronize(&mut root);
    assert_eq!(
        root.focused_widget(),
        Some(field),
        "unmarked controls fall back to the default"
    );
}

/// The line being written that recovery gave focus to keeps it, as a line the writer focused
/// does: a marked successor mounting later, such as a returning action, does not take it.
#[test]
fn a_recovered_line_keeps_focus_when_a_marked_successor_mounts() {
    use crate::attention::{EditingTarget, PassageField};
    let (mut root, _signals) = mounted();
    let writer = Writer::from_session(Session::examples().unwrap(), None);
    let target = EditingTarget::capture(&writer).unwrap();
    let script = root.get_widget_with_tag(SCRIPT).unwrap().id();
    root.edit_widget(script, |mut widget| {
        widget.insert_prop(PassageField(Some(target.clone())));
    });
    let (mut context, _) = context();
    context.editing = Some(target);
    input::scope(&mut root, context);
    let mut keyboard = Keyboard::default();
    let card = root.get_widget_with_tag(MAP).unwrap().id();
    keyboard.synchronize(&mut root);
    root.focus_on(Some(card));
    keyboard.synchronize(&mut root);
    let place = root.get_subwindow_root(0).children()[0].children()[0].children()[1].id();
    root.edit_widget(place, |mut widget| {
        SizedBox::set_child(
            &mut widget.downcast::<SizedBox>(),
            NewWidget::new(Label::new("Gone")),
        );
    });
    keyboard.synchronize(&mut root);
    let line = field(&root, SCRIPT);
    assert_eq!(
        root.focused_widget(),
        Some(line),
        "recovery reaches the line"
    );
    let result = root.get_widget_with_tag(RESULT).unwrap().id();
    root.edit_widget(result, |mut widget| widget.insert_prop(ReturnFocus(true)));
    keyboard.synchronize(&mut root);
    assert_eq!(root.focused_widget(), Some(line), "the line keeps focus");
}
