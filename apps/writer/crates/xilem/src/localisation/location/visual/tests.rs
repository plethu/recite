use super::*;
use crate::tests::support::mounted::mount_with;
use recite_config::WriterPresentationField;
use xilem::masonry::testing::TestHarnessParams;
use xilem::views::sized_box;

#[test]
fn source_passage_mounts_one_complete_text_page_at_personal_scales() {
    for (scale, width) in [(100, 1280), (200, 1280), (200, 760)] {
        let mut measurements = Vec::new();
        for length in [2_000, 20_000] {
            let (_directory, mut writer, _driver) = fixture();
            let text = "À la gare, le dernier tram attend. ".repeat(length / 33);
            writer
                .session
                .edit(|model| {
                    model.set_draft(text.clone());
                    model.apply()
                })
                .unwrap();
            writer
                .follow_location(&Location {
                    screen: LinkedScreen::Localise,
                    catalogue: Some("fr.po".into()),
                    passage: Some("ffee6p8".into()),
                    ..Location::default()
                })
                .unwrap();
            let passage = writer.localisation.passage.as_ref().unwrap().rows[0]
                .passage()
                .unwrap();
            assert_eq!(passage.pages.concat(), text);
            assert!(
                passage
                    .pages
                    .iter()
                    .all(|page| page.chars().count() <= 1_000)
            );
            writer.config.writer.presentation = writer
                .config
                .writer
                .presentation
                .with_value(WriterPresentationField::UiScale, scale)
                .unwrap();
            let background = writer.palette.canvas;
            let mut mounted = mount_with(
                writer,
                |writer: &mut Writer| sized_box(crate::localisation::panel(writer)),
                TestHarnessParams::default()
                    .with_size((width, 800))
                    .with_background(background),
            );
            let tree = mounted.harness().access_tree();
            let mut pending = vec![tree.state().root()];
            let (mut nodes, mut next) = (0, 0);
            while let Some(node) = pending.pop() {
                nodes += 1;
                next += usize::from(
                    node.label()
                        .is_some_and(|name| name.starts_with("More source passage · ")),
                );
                pending.extend(node.children());
            }
            assert_eq!(next, 1);
            measurements.push(nodes);
            println!("{length} source characters at {scale}%/{width}px: {nodes} nodes");
            if length == 2_000
                && let Ok(prefix) = std::env::var("RECITE_CAPTURE_LINKED_PASSAGE")
            {
                mounted
                    .harness_mut()
                    .render()
                    .save(format!("{prefix}-{scale}-{width}.png"))
                    .unwrap();
            }
        }
        assert_eq!(measurements[0], measurements[1]);
    }
}
