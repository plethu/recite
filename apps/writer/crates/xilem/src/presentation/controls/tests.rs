use super::{super::Type, super::Typeset, prose};
use recite_writer_session::typography::{BUNDLED_FONTS, FONT_UI};
use std::sync::Arc;
use xilem::masonry::{accesskit::Role, peniko::Blob, testing::TestHarnessParams};
use xilem::testing::ViewHarness;
use xilem::{WidgetView, views};

/// The families of every text run the view `content` builds sets, mounted with the toolkit's
/// default properties rather than Writer's theme, the bundled fonts and no system fonts.
fn families<V: WidgetView<()>>(mut content: impl FnMut() -> V) -> Vec<String> {
    let mut mounted = ViewHarness::with_params(
        (),
        move |_: &mut ()| views::flex_col((content(),)),
        TestHarnessParams::DEFAULT.with_size((400, 200)),
    );
    for (_, bytes) in BUNDLED_FONTS {
        mounted
            .harness_mut()
            .render_root()
            .register_fonts(Blob::new(Arc::new(bytes.to_vec())));
    }
    mounted.settle();
    let tree = mounted.harness().access_tree();
    let mut pending = vec![tree.state().root()];
    let mut runs = Vec::new();
    while let Some(node) = pending.pop() {
        if node.role() == Role::TextRun {
            runs.push(node.data().font_family().unwrap_or_default().to_owned());
        }
        pending.extend(node.children());
    }
    assert!(!runs.is_empty(), "the view sets text");
    runs
}

/// Wrapped paragraphs, checkbox labels and field placeholders all set Plex Sans, never the
/// toolkit's default family.
#[test]
fn every_interface_text_path_sets_the_interface_family() {
    let ui = FONT_UI[0];
    for (path, runs) in [
        (
            "prose",
            families(|| prose::<(), ()>(1., "Enter words to search.")),
        ),
        (
            "checkbox",
            families(|| {
                views::checkbox("Reduced motion", false, |_: &mut (), _| {}).typeset(Type::Body, 1.)
            }),
        ),
        (
            "placeholder",
            families(|| {
                views::text_input(String::new(), |_: &mut (), _| {})
                    .typeset(Type::Body, 1.)
                    .placeholder("Search translations")
            }),
        ),
    ] {
        assert!(
            runs.iter().all(|family| family.contains(ui)),
            "{path} sets {runs:?}, not {ui}"
        );
    }
}
