use super::*;
use crate::presentation::control_style::ControlStyle;
use crate::presentation::search::LEAD;
use recite_writer_session::palette::{INK_HOVER, TONAL, TONAL_DISABLED, TONAL_HOVER};
use xilem::masonry::{
    accesskit::{Action, ActionRequest, TreeId},
    core::PointerButton,
    core::{NewWidget, WidgetId},
    kurbo::Point,
    testing::TestHarness,
    widgets::{ButtonPress, CheckboxToggled, Flex, RadioButtonSelected, RadioGroup},
};

#[test]
fn live_indicator_scale_reflows_mounted_controls_and_preserves_focus_and_actions() {
    let checkbox = NewWidget::new(Checkbox::new(false, "Reviewed"));
    let checkbox_id = checkbox.id();
    let radio = NewWidget::new(RadioButton::new(false, "Script"));
    let radio_id = radio.id();
    let root = NewWidget::new(
        Flex::column()
            .with_fixed(checkbox)
            .with_fixed(NewWidget::new(RadioGroup::new(radio))),
    );
    let palette = palette(&WriterConfig::default());
    let mut harness = TestHarness::create_with_size(properties(&palette, 1.), root, (800, 500));
    let target = harness.make_dyn_tag_for_widget(radio_id);
    harness.focus_on(target);
    for (scale, side, gap) in [(1., 18., 4.), (2., 36., 8.), (1., 18., 4.)] {
        harness.set_default_properties(Arc::new(properties(&palette, scale)));
        harness.redraw();
        assert_eq!(harness.focused_widget_id(), Some(radio_id));
        for id in [checkbox_id, radio_id] {
            let control = harness.get_widget_with_id(id);
            let metrics = control.get_prop::<CheckmarkSize>();
            assert_eq!((metrics.side.get(), metrics.gap.get()), (side, gap));
            assert!(control.ctx().content_box().height() >= side);
            let label = control.children()[0];
            let label_origin = control
                .ctx()
                .to_local(label.ctx().window_transform() * Point::ORIGIN);
            assert_eq!(label_origin.x, side + gap);
            assert_eq!(
                control.get_prop::<CheckmarkStrokeWidth>().width,
                f64::from(scale)
            );
        }
        if scale == 2. {
            for id in [checkbox_id, radio_id] {
                click(&mut harness, id);
            }
            assert_eq!(
                harness.pop_action::<CheckboxToggled>(),
                Some((CheckboxToggled(true), checkbox_id))
            );
            assert_eq!(
                harness.pop_action::<RadioButtonSelected>(),
                Some((RadioButtonSelected, radio_id))
            );
            let target = harness.make_dyn_tag_for_widget(radio_id);
            harness.focus_on(target);
        }
    }
}

fn click(harness: &mut TestHarness<Flex>, id: WidgetId) {
    harness.process_access_event(ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: id.to_raw().into(),
        data: None,
    });
}

#[test]
fn quiet_controls_keep_native_geometry_focus_and_actions_in_every_state() {
    let palette = palette(&WriterConfig::default());
    let button = NewWidget::new(Button::new(NewWidget::new(Label::new("Apply draft"))))
        .with_class(ControlStyle::Action.class());
    let id = button.id();
    let mut harness = TestHarness::create_with_size(
        properties(&palette, 1.),
        NewWidget::new(Flex::column().with_fixed(button)),
        (500, 200),
    );
    let size = harness.get_widget_with_id(id).ctx().border_box().size();
    assert_eq!(
        harness
            .get_widget_with_id(id)
            .get_prop::<BorderColor>()
            .color,
        Color::TRANSPARENT
    );
    let target = harness.make_dyn_tag_for_widget(id);
    harness.mouse_move_to(target);
    assert_eq!(
        harness
            .get_widget_with_id(id)
            .get_prop::<BorderColor>()
            .color,
        Color::TRANSPARENT
    );
    let target = harness.make_dyn_tag_for_widget(id);
    harness.focus_on(target);
    assert_eq!(
        harness
            .get_widget_with_id(id)
            .get_prop::<BorderColor>()
            .color,
        palette.accent
    );
    assert_eq!(
        harness.get_widget_with_id(id).ctx().border_box().size(),
        size
    );
    click(&mut harness, id);
    assert!(harness.pop_action::<ButtonPress>().is_some());
    harness.edit_widget_with_id(id, |mut widget| widget.ctx.set_disabled(true));
    harness.redraw();
    assert_eq!(
        harness
            .get_widget_with_id(id)
            .get_prop::<BorderColor>()
            .color,
        Color::TRANSPARENT
    );
    assert_eq!(
        harness.get_widget_with_id(id).ctx().border_box().size(),
        size
    );
    click(&mut harness, id);
    assert!(harness.pop_action::<ButtonPress>().is_none());
}

#[test]
fn primary_controls_keep_their_target_and_show_distinct_focus_and_disabled_states() {
    for dark in [false, true] {
        let config = WriterConfig {
            theme: if dark {
                WriterTheme::Dark
            } else {
                WriterTheme::Light
            },
            ..Default::default()
        };
        let palette = palette(&config);
        let button = NewWidget::new(Button::new(NewWidget::new(Label::new("Create project"))))
            .with_class(ControlStyle::Primary.class());
        let id = button.id();
        let mut harness = TestHarness::create_with_size(
            properties(&palette, 1.),
            NewWidget::new(Flex::column().with_fixed(button)),
            (500, 200),
        );
        let size = harness.get_widget_with_id(id).ctx().border_box().size();
        assert_eq!(
            *harness.get_widget_with_id(id).get_prop::<Background>(),
            Background::Color(palette.accent)
        );
        let target = harness.make_dyn_tag_for_widget(id);
        harness.mouse_move_to(target);
        let target = harness.make_dyn_tag_for_widget(id);
        harness.focus_on(target);
        // The fill's own border never carries focus: plum on ink is 1.73:1. The focus ring does.
        assert_eq!(
            harness
                .get_widget_with_id(id)
                .get_prop::<BorderColor>()
                .color,
            palette.accent
        );
        assert_eq!(
            harness.get_widget_with_id(id).ctx().border_box().size(),
            size
        );
        click(&mut harness, id);
        assert!(harness.pop_action::<ButtonPress>().is_some());
        harness.edit_widget_with_id(id, |mut widget| widget.ctx.set_disabled(true));
        harness.redraw();
        assert_eq!(
            *harness.get_widget_with_id(id).get_prop::<Background>(),
            Background::Color(palette.ink.with_alpha(TONAL_DISABLED))
        );
        assert_eq!(
            harness.get_widget_with_id(id).ctx().border_box().size(),
            size
        );
        click(&mut harness, id);
        assert!(harness.pop_action::<ButtonPress>().is_none());
    }
}

#[test]
fn a_primary_action_and_a_tonal_one_share_one_box() {
    let palette = palette(&WriterConfig::default());
    for scale in [1., 2.] {
        let boxes = [ControlStyle::Primary, ControlStyle::Tonal].map(|style| {
            let button = NewWidget::new(Button::new(NewWidget::new(Label::new("Save"))))
                .with_class(style.class());
            let id = button.id();
            let mut harness = TestHarness::create_with_size(
                properties(&palette, scale),
                NewWidget::new(Flex::column().with_fixed(button)),
                (500, 200),
            );
            let rest = harness.get_widget_with_id(id).ctx().border_box();
            let origin = content_origin(&harness, id);
            let target = harness.make_dyn_tag_for_widget(id);
            harness.focus_on(target);
            assert_eq!(harness.get_widget_with_id(id).ctx().border_box(), rest);
            (rest, origin)
        });
        assert_eq!(
            boxes[0], boxes[1],
            "Save keeps its box and its words' place at {scale}"
        );
    }
}

#[test]
fn prose_and_shaped_text_take_the_palette_ink_rather_than_the_toolkit_default() {
    use xilem::masonry::{properties::ContentColor, widgets::Prose};
    for dark in [false, true] {
        let config = WriterConfig {
            theme: if dark {
                recite_config::WriterTheme::Dark
            } else {
                recite_config::WriterTheme::Light
            },
            ..WriterConfig::default()
        };
        let palette = palette(&config);
        let prose = NewWidget::new(Prose::new("Guidance for the writer."));
        let id = prose.id();
        let mut harness =
            TestHarness::create_with_size(properties(&palette, 1.), prose, (400, 100));
        harness.redraw();
        let area = harness.get_widget_with_id(id).children()[0].id();
        assert_eq!(
            harness
                .get_widget_with_id(area)
                .get_prop::<ContentColor>()
                .color,
            palette.ink,
            "dark={dark}"
        );
        let shaped = NewWidget::new(ShapedText::new("The lower gate is stuck open."));
        let id = shaped.id();
        let harness = TestHarness::create_with_size(properties(&palette, 1.), shaped, (400, 100));
        assert_eq!(
            harness
                .get_widget_with_id(id)
                .get_prop::<ContentColor>()
                .color,
            palette.ink,
            "shaped text, dark={dark}"
        );
    }
}

fn content_origin(harness: &TestHarness<Flex>, id: WidgetId) -> Point {
    let label = harness.get_widget_with_id(id).children()[0];
    label.ctx().window_transform() * Point::ORIGIN
}

#[test]
fn every_class_takes_ink_on_hover_two_pixel_focus_and_a_sunk_press_inside_one_box() {
    for dark in [false, true] {
        let config = WriterConfig {
            theme: if dark {
                WriterTheme::Dark
            } else {
                WriterTheme::Light
            },
            ..Default::default()
        };
        let palette = palette(&config);
        // No control is outlined: tonal actions are a tint, quiet ones nothing until hovered.
        for (class, rest_fill, hover_fill) in [
            (
                None,
                palette.ink.with_alpha(TONAL),
                palette.ink.with_alpha(TONAL_HOVER),
            ),
            (
                Some(ControlStyle::Tonal),
                palette.ink.with_alpha(TONAL),
                palette.ink.with_alpha(TONAL_HOVER),
            ),
            (
                Some(ControlStyle::Action),
                Color::TRANSPARENT,
                palette.ink.with_alpha(INK_HOVER),
            ),
            (
                Some(ControlStyle::Navigation),
                Color::TRANSPARENT,
                palette.ink.with_alpha(INK_HOVER),
            ),
            (
                Some(ControlStyle::Icon),
                Color::TRANSPARENT,
                palette.ink.with_alpha(INK_HOVER),
            ),
        ] {
            let mut button = NewWidget::new(Button::new(NewWidget::new(Label::new("Save"))));
            if let Some(class) = class {
                button = button.with_class(class.class());
            }
            let id = button.id();
            let mut harness = TestHarness::create_with_size(
                properties(&palette, 1.),
                NewWidget::new(Flex::column().with_fixed(button)),
                (500, 200),
            );
            let control = |harness: &TestHarness<Flex>| {
                let widget = harness.get_widget_with_id(id);
                (
                    widget.ctx().border_box().size(),
                    widget.get_prop::<Background>().clone(),
                    widget.get_prop::<BorderColor>().color,
                    widget.get_prop::<BorderWidth>().width.get(),
                    widget.get_prop::<CornerRadius>().radius.get(),
                )
            };
            let (size, fill, border, width, radius) = control(&harness);
            assert_eq!((border, width, radius), (Color::TRANSPARENT, 1., 2.));
            assert_eq!(fill, Background::Color(rest_fill));
            let origin = content_origin(&harness, id);
            let target = harness.make_dyn_tag_for_widget(id);
            harness.mouse_move_to(target);
            let hovered = control(&harness);
            assert_eq!(hovered.1, Background::Color(hover_fill));
            assert_eq!((hovered.0, hovered.2), (size, Color::TRANSPARENT));
            harness.mouse_button_press(Some(PointerButton::Primary));
            let pressed = control(&harness);
            assert_eq!(pressed.1, Background::Color(palette.pressed));
            assert_eq!((pressed.0, pressed.2, pressed.3), (size, palette.ink, 2.));
            let sunk = content_origin(&harness, id);
            assert_eq!((sunk.x - origin.x, sunk.y - origin.y), (1., 1.));
            harness.mouse_button_release(Some(PointerButton::Primary));
            assert!(harness.pop_action::<ButtonPress>().is_some());
            // Focus is a 2px accent border; hover does not take it away.
            let target = harness.make_dyn_tag_for_widget(id);
            harness.focus_on(target);
            let focused = control(&harness);
            assert_eq!(
                (focused.0, focused.2, focused.3),
                (size, palette.accent, 2.)
            );
            assert_eq!(content_origin(&harness, id), origin);
            harness.edit_widget_with_id(id, |mut widget| widget.ctx.set_disabled(true));
            harness.redraw();
            let disabled = control(&harness);
            assert_eq!(disabled.0, size);
            if class.is_none_or(|class| class == ControlStyle::Tonal) {
                assert_eq!(
                    (disabled.1, disabled.2),
                    (
                        Background::Color(palette.ink.with_alpha(TONAL_DISABLED)),
                        Color::TRANSPARENT
                    )
                );
            }
        }
    }
}

#[test]
fn a_chosen_segment_is_floating_paper_with_an_accent_focus_ring_in_one_box() {
    for dark in [false, true] {
        let config = WriterConfig {
            theme: if dark {
                WriterTheme::Dark
            } else {
                WriterTheme::Light
            },
            ..Default::default()
        };
        let palette = palette(&config);
        let radio = NewWidget::new(RadioButton::new(true, "Script"))
            .with_class(ControlStyle::Chosen.class());
        let id = radio.id();
        let mut harness = TestHarness::create_with_size(
            properties(&palette, 1.),
            NewWidget::new(Flex::column().with_fixed(NewWidget::new(RadioGroup::new(radio)))),
            (500, 200),
        );
        let state = |harness: &TestHarness<Flex>| {
            let widget = harness.get_widget_with_id(id);
            (
                widget.ctx().border_box().size(),
                widget.get_prop::<Background>().clone(),
                widget.get_prop::<BorderColor>().color,
                widget.get_prop::<BorderWidth>().width.get(),
            )
        };
        let (size, fill, border, _) = state(&harness);
        // No stamp: the chosen chip is paper on the tonal track; its ink bar is painted above.
        assert_eq!(
            (fill, border),
            (Background::Color(palette.floating), Color::TRANSPARENT)
        );
        let target = harness.make_dyn_tag_for_widget(id);
        harness.mouse_move_to(target);
        let target = harness.make_dyn_tag_for_widget(id);
        harness.focus_on(target);
        // Masonry strokes a radio's 2px focus ring outside it in the border colour; the border
        // itself stays zero wide, so the hidden indicator draws nothing.
        let (focused, _, border, width) = state(&harness);
        assert_eq!((focused, border, width), (size, palette.accent, 0.));
    }
}

#[test]
fn fields_are_tonal_wells_whose_bottom_rule_follows_the_host_and_whose_focus_rings_the_well() {
    use recite_writer_session::palette::WELL;
    for dark in [false, true] {
        let config = WriterConfig {
            theme: if dark {
                WriterTheme::Dark
            } else {
                WriterTheme::Light
            },
            ..Default::default()
        };
        let palette = palette(&config);
        let paper = NewWidget::new(TextInput::new("Relay Desk"));
        let desk = NewWidget::new(TextInput::new("Find a beat"))
            .with_class(ControlStyle::DeskField.class())
            .with_class(ControlStyle::SearchField.class());
        let (paper_id, desk_id) = (paper.id(), desk.id());
        let mut harness = TestHarness::create_with_size(
            properties(&palette, 1.),
            NewWidget::new(Flex::column().with_fixed(paper).with_fixed(desk)),
            (500, 200),
        );
        let field = |harness: &TestHarness<Flex>, id| {
            let widget = harness.get_widget_with_id(id);
            (
                widget.ctx().border_box().size(),
                widget.get_prop::<Background>().clone(),
                widget.get_prop::<BorderColor>().color,
                widget.get_prop::<BorderWidth>().width.get(),
                *widget.get_prop::<BoxShadow>(),
                widget.get_prop::<Padding>().left.get(),
            )
        };
        let (size, fill, border, _, rule, left) = field(&harness, paper_id);
        assert_eq!(fill, Background::Color(palette.ink.with_alpha(WELL)));
        assert_eq!(border, Color::TRANSPARENT, "no outline at rest");
        assert_eq!(
            (rule.color, rule.offset),
            (palette.well_rule, (0., 1.).into())
        );
        let (_, _, _, _, desk_rule, desk_left) = field(&harness, desk_id);
        assert_eq!(desk_rule.color, palette.desk_well_rule);
        assert_eq!(desk_left - left, LEAD);
        let target = harness.make_dyn_tag_for_widget(paper_id);
        harness.focus_on(target);
        let focused = field(&harness, paper_id);
        assert_eq!(
            (focused.0, focused.2, focused.3),
            (size, palette.accent, 2.)
        );
    }
}
