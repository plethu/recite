use super::*;
use crate::presentation::Theme;
use crate::tests::support::mounted::mount_with;
use std::sync::Arc;
use xilem::masonry::testing::TestHarnessParams;
use xilem::{
    ViewCtx,
    core::View as _,
    masonry::{core::Widget, testing::TestHarness},
};

fn capture_action<W: Widget>(harness: &mut TestHarness<W>, prefix: &str) {
    let mut pending = vec![harness.root_widget().as_dyn()];
    let target = loop {
        let widget = pending.pop().unwrap();
        if support::native_label(harness, widget.id()).as_deref() == Some("Regenerate schema") {
            break widget.id();
        }
        pending.extend(widget.children());
    };
    let target = harness.make_dyn_tag_for_widget(target);
    harness.scroll_into_view(target);
    harness
        .render()
        .save(format!("{prefix}-producer-200-ready-action.png"))
        .unwrap();
}

#[test]
fn producer_command_and_busy_states_render_at_personal_scales() {
    for scale in [100, 200] {
        for busy in [false, true] {
            let (_directory, mut writer, _jobs) = fixture();
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(recite_config::WriterPresentationField::UiScale, scale)
                .unwrap();
            writer.show_declaration_producer();
            if busy {
                writer.regenerate_schema();
            }
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| crate::view::writer(writer),
                TestHarnessParams::DEFAULT.with_size((1280, 800)),
            );
            let harness = mounted.harness_mut();
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_GENERATION") {
                harness
                    .render()
                    .save(format!(
                        "{prefix}-producer-{scale}-{}.png",
                        if busy { "busy" } else { "ready" }
                    ))
                    .unwrap();
                if scale == 200 && !busy {
                    capture_action(harness, &prefix);
                }
            }
        }
    }
}
