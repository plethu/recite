use super::*;
use crate::tests::support::mounted::mount_with;
use recite_writer_model::EffectIndex;
use xilem::masonry::accesskit;
use xilem::masonry::{
    core::WidgetId,
    properties::AccessibleLabel,
    testing::{TestHarness, TestHarnessParams},
    widgets::{Passthrough, TextInput},
};

fn input(harness: &TestHarness<Passthrough>, owner: &str) -> Option<WidgetId> {
    let mut pending = vec![harness.root_widget().as_dyn()];
    while let Some(widget) = pending.pop() {
        if let Some(input) = widget.downcast::<TextInput>()
            && input
                .get_prop::<AccessibleLabel>()
                .label
                .as_deref()
                .is_some_and(|label| label.starts_with(owner))
        {
            return Some(input.area_pod().id());
        }
        pending.extend(widget.children());
    }
    None
}

#[test]
fn rule_fields_and_expanded_actions_render_at_personal_scales() {
    for scale in [100, 200] {
        for stage in ["controls", "condition-actions", "effect-actions", "invalid"] {
            let fixture = fixture().unwrap();
            let mut writer = fixture.writer;
            let mut config = writer.config.clone();
            config.writer.presentation = config
                .writer
                .presentation
                .with_value(recite_config::WriterPresentationField::UiScale, scale)
                .unwrap();
            writer.configure(config);
            let target = first_argument(&writer).unwrap();
            match stage {
                "condition-actions" => {
                    writer.rules.as_mut().unwrap().controls.expanded = Some(target.call)
                }
                "effect-actions" => {
                    writer.rules.as_mut().unwrap().controls.expanded =
                        Some(CallTarget::Effect(EffectIndex::new(0)))
                }
                "invalid" => writer.edit_rule_argument(target, "-".into()),
                _ => {}
            }
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| crate::view::writer(writer),
                TestHarnessParams::DEFAULT.with_size((1280, 1000)),
            );
            let harness = mounted.harness_mut();
            let tree = harness.access_tree();
            let mut pending = vec![tree.state().root()];
            let mut fields = 0;
            while let Some(node) = pending.pop() {
                fields += usize::from(node.role() == accesskit::Role::MultilineTextInput);
                pending.extend(node.children());
            }
            assert!(fields > 0 && fields <= 8);
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_RULES") {
                harness
                    .render()
                    .save(format!("{prefix}-{stage}-{scale}.png"))
                    .unwrap();
                let owner = if stage == "effect-actions" {
                    "play_sfx"
                } else {
                    "standing"
                };
                let target = harness.make_dyn_tag_for_widget(input(harness, owner).unwrap());
                harness.scroll_into_view(target);
                harness
                    .render()
                    .save(format!("{prefix}-{stage}-scrolled-{scale}.png"))
                    .unwrap();
            }
        }
    }
}
