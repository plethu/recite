use super::*;
use crate::tests::support::{self, mounted::mount_with};
use xilem::masonry::testing::TestHarnessParams;
use xilem::views::label;

#[test]
fn a_long_name_above_its_line_wraps_within_the_measure() {
    let directory = support::project(":: start default\n-> END\n").unwrap();
    let writer = support::open(&directory).unwrap();
    let measure = 160.;
    let grid = Grid {
        sheet: false,
        width: measure,
        pad: 0.,
        margin: 0.,
        measure,
        destination: 0.,
    };
    let mounted = mount_with(
        writer,
        move |state: &mut Writer| {
            line(
                state,
                &grid,
                Some("Harbourmaster Ilse Marrow of the Lower Quay"),
                label("Words."),
            )
        },
        TestHarnessParams::DEFAULT.with_size((400, 400)),
    );
    let name = "HARBOURMASTER ILSE MARROW OF THE LOWER QUAY";
    let mut pending = vec![mounted.root_widget()];
    let shown = std::iter::from_fn(|| {
        let widget = pending.pop()?;
        pending.extend(widget.children());
        Some(widget)
    })
    .find(|widget| {
        support::access_node(mounted.harness(), widget.id())
            .and_then(|node| node.value())
            .as_deref()
            == Some(name)
    })
    .expect("the speaker's name above the line")
    .ctx()
    .border_box();
    let size = f64::from(Sheet::Label.size(Page::of(mounted.state())));
    assert!(shown.width() <= measure, "{shown:?}");
    assert!(shown.height() > 2. * size, "the name wraps: {shown:?}");
}
