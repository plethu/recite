use super::*;
use crate::presentation::Theme;
use crate::tests::support::mounted::mount_with;
use std::sync::Arc;
use xilem::{
    ViewCtx,
    core::View as _,
    masonry::{
        core::Widget,
        testing::{TestHarness, TestHarnessParams},
    },
};

#[derive(Clone, Copy)]
enum Stage {
    Unbound,
    Saved,
    Recovered,
    OutputChanged,
}
impl Stage {
    fn name(self) -> &'static str {
        match self {
            Self::Unbound => "unbound",
            Self::Saved => "saved",
            Self::Recovered => "recovered",
            Self::OutputChanged => "output-changed",
        }
    }
}
fn reveal<W: Widget>(harness: &mut TestHarness<W>, label: &str) {
    let mut pending = vec![harness.root_widget().as_dyn()];
    let target = loop {
        let widget = pending.pop().unwrap();
        if support::native_label(harness, widget.id()).as_deref() == Some(label) {
            break widget.id();
        }
        pending.extend(widget.children());
    };
    let target = harness.make_dyn_tag_for_widget(target);
    harness.scroll_into_view(target);
}

#[test]
fn declaration_source_binding_recovery_and_preview_render_at_personal_scales() {
    for scale in [100, 200] {
        for stage in [
            Stage::Unbound,
            Stage::Saved,
            Stage::Recovered,
            Stage::OutputChanged,
        ] {
            let (directory, mut writer, mut jobs) = fixture();
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(recite_config::WriterPresentationField::UiScale, scale)
                .unwrap();
            if !matches!(stage, Stage::Unbound) {
                let path = directory.path().join("schema.toml");
                let source = fs::read_to_string(&path).unwrap();
                fs::write(
                    &path,
                    format!("{source}\n# {}\n", "author notes 演劇 ".repeat(2000)),
                )
                .unwrap();
                writer.declaration_action(DeclarationAction::Bind(path));
                finish(&mut writer, &mut jobs);
            }
            if matches!(stage, Stage::Recovered) {
                writer
                    .declaration_session_mut()
                    .unwrap()
                    .source
                    .as_mut()
                    .unwrap()
                    .set_draft("# Recovered draft\nunfinished TOML [".into())
                    .unwrap();
                writer.declaration_action(DeclarationAction::ExportDraft);
                finish(&mut writer, &mut jobs);
            }
            writer.show_declaration_source();
            if matches!(stage, Stage::OutputChanged) {
                writer.declaration_action(DeclarationAction::ReloadGenerated);
                finish(&mut writer, &mut jobs);
            }
            writer.workspaces.declarations.source.toggle_preview();
            let background = writer.palette.canvas;
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| crate::view::writer(writer),
                TestHarnessParams::default()
                    .with_size((1280, 800))
                    .with_background(background),
            );
            let harness = mounted.harness_mut();
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_DECLARATION_SOURCE") {
                let stem = format!("{prefix}-source-{scale}-{}", stage.name());
                harness.render().save(format!("{stem}.png")).unwrap();
                if !matches!(stage, Stage::Unbound) {
                    if matches!(stage, Stage::Recovered) {
                        reveal(harness, "Import repaired declaration draft");
                        harness.render().save(format!("{stem}-import.png")).unwrap();
                    }
                    reveal(harness, "More source preview");
                    harness
                        .render()
                        .save(format!("{stem}-preview.png"))
                        .unwrap();
                }
            }
        }
    }
}
