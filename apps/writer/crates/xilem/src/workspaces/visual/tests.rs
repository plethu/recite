use super::*;
use crate::presentation;
use crate::tests::support::mounted::mount_with;
use std::sync::Arc;
use xilem::masonry::testing::TestHarnessParams;
use xilem::masonry::{accesskit::Role, core::Widget};
use xilem::{ViewCtx, core::View as _, masonry::testing::TestHarness};

fn capture_detail<W: Widget>(
    harness: &mut TestHarness<W>,
    prefix: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pending = vec![harness.root_widget().as_dyn()];
    let target = loop {
        let widget = pending.pop().ok_or("declaration detail")?;
        if support::native_label(harness, widget.id()).as_deref() == Some("Declaration detail") {
            break widget.id();
        }
        pending.extend(widget.children());
    };
    let target = harness.make_dyn_tag_for_widget(target);
    harness.scroll_into_view(target);
    harness
        .render()
        .save(format!("{prefix}-declarations-detail-200.png"))?;
    Ok(())
}

#[test]
fn thousand_declarations_mount_only_the_rows_in_view_and_project_screens_render_at_personal_scales()
-> Result<(), Box<dyn std::error::Error>> {
    for scale in [100, 200] {
        for action in [Open::Declarations, Open::Build] {
            let directory = fixture()?;
            let speakers = (0..1_026)
                .map(|index| {
                    format!(
                        "\"speaker_{index:04}\":{{\"display_name\":\"Station announcer {index}\"}}"
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            fs::write(
                directory.path().join("schema.json"),
                format!("{{\"schema_version\":1,\"speakers\":{{{speakers}}}}}"),
            )?;
            let manifest = directory.path().join("recite.project.toml");
            fs::write(
                &manifest,
                fs::read_to_string(&manifest)?.replace("mara", "speaker_0000"),
            )?;
            let mut writer = support::open(&directory)?;
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(recite_config::WriterPresentationField::UiScale, scale)?;
            let runtime = Arc::new(tokio::runtime::Runtime::new()?);
            let (sender, mut jobs) = mpsc::unbounded_channel();
            writer.navigation.sender = Some(sender);
            writer.navigation.runtime = Some(runtime.handle().clone());
            writer.open_project_workspace(action);
            support::finish_navigation(&mut writer, &mut jobs)?;
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| crate::view::writer(writer),
                TestHarnessParams::DEFAULT.with_size((1280, 800)),
            );
            let harness = mounted.harness_mut();
            let tree = harness.access_tree();
            let mut pending = vec![tree.state().root()];
            let mut rows = 0;
            let mut nodes = 0;
            let mut list = None;
            while let Some(node) = pending.pop() {
                nodes += 1;
                // The list's rows are bounded by its own view, below; the page around it apart.
                if node.role() == Role::ScrollView
                    && node.label().as_deref() == Some("Declarations")
                {
                    list = node.bounding_box();
                    let mut items = node.children().collect::<Vec<_>>();
                    while let Some(item) = items.pop() {
                        rows += usize::from(speaker_row(&item));
                        items.extend(item.children());
                    }
                    continue;
                }
                // The retained scene rail is composed beside the tool, with its own bounded page.
                if node.label().as_deref() == Some("Scene navigation") {
                    let mut rail = node.children().collect::<Vec<_>>();
                    let mut navigation_nodes = 0;
                    while let Some(child) = rail.pop() {
                        navigation_nodes += 1;
                        rail.extend(child.children());
                    }
                    assert!(
                        navigation_nodes <= 64,
                        "Scene navigation must remain bounded."
                    );
                    continue;
                }
                rows += usize::from(speaker_row(&node));
                pending.extend(node.children());
            }
            // One scrolling list mounts the rows in view and its virtual scroll's overscan, a
            // view's worth before them and two after, however many declarations there are.
            if matches!(action, Open::Declarations) {
                let height = list.expect("the declarations list").height();
                let row = presentation::tokens::size::ROW * f64::from(scale) / 100.;
                let in_view = height / row;
                let mounted = f64::from(u16::try_from(rows).unwrap());
                assert!(
                    rows >= 1 && mounted <= 4. * in_view.round(),
                    "{rows} rows mounted for {in_view} in view"
                );
            }
            assert!(
                nodes <= 128,
                "Project tool pages must keep bounded native controls: {nodes}"
            );
            println!(
                "{} /{scale}%: {nodes} native nodes",
                if matches!(action, Open::Declarations) {
                    "declarations"
                } else {
                    "build"
                }
            );
            if let Ok(prefix) = std::env::var("RECITE_CAPTURE_WORKSPACES") {
                harness.render().save(format!(
                    "{prefix}-{}-{scale}.png",
                    if matches!(action, Open::Declarations) {
                        "declarations"
                    } else {
                        "build"
                    }
                ))?;
                if scale == 200 && matches!(action, Open::Declarations) {
                    capture_detail(harness, &prefix)?;
                }
            }
        }
    }
    Ok(())
}

/// A declaration's row in the speakers list.
fn speaker_row(node: &accesskit_consumer::NodeRef<'_>) -> bool {
    node.role() == Role::Button
        && node
            .label()
            .is_some_and(|label| label.starts_with("speaker_") && label.ends_with(" · Speaker"))
}
