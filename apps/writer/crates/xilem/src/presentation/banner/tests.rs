#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pixel probes sit at positions inside the rendered image"
)]
use super::*;
use crate::presentation::label;
use crate::tests::support::mounted::{Drive, Logic, Themed, ViewHarness, mount};
use recite_config::WriterConfig;
use xilem::core::one_of::Either;
use xilem::masonry::{core::WidgetId, kurbo::Rect, properties::LineBreaking, widgets::Passthrough};
use xilem::view::{Label, flex_col, text_button};

const WIDTH: f64 = 600.;

fn view(_: &mut ()) -> impl WidgetView<(), Widget = Passthrough> + use<> {
    let palette = crate::presentation::palette(&WriterConfig::default());
    crate::keyed::keyed(
        (),
        flex_col((banner(
            &palette,
            (1., "Changed on disk"),
            (label(1., "1 file"), label(1., "Compare")),
            false,
            WIDTH,
        ),)),
    )
}

/// The window rectangle of `id`'s border box.
fn bounds<S: Themed + 'static>(mounted: &ViewHarness<S, impl Logic<S>>, id: WidgetId) -> Rect {
    let widget = mounted.harness().get_widget_with_id(id);
    widget
        .ctx()
        .window_transform()
        .transform_rect_bbox(widget.ctx().border_box())
}

#[test]
fn a_banner_is_an_errata_slip_as_tall_as_its_words_and_padding() {
    let mut mounted = mount((), view);
    let palette = crate::presentation::palette(&WriterConfig::default());
    // The lead-in names the notice in caps; the message follows it.
    assert!(mounted.shows_text("CHANGED ON DISK"));
    let root = mounted.root_widget();
    let slip = bounds(&mounted, root.children()[0].children()[0].id());
    let mut pending = vec![root];
    let mut message = None;
    while let Some(widget) = pending.pop() {
        if widget.inner().get_debug_text().as_deref() == Some("1 file") {
            message = Some(widget.id());
        }
        pending.extend(widget.children());
    }
    let words = bounds(&mounted, message.expect("the message"));
    // The edge and the stock come out of the padding: no taller than the words and the old
    // padding above and below them.
    assert_eq!(slip.width(), WIDTH);
    assert!(slip.height() <= words.height() + 2. * space::SIBLINGS + 1.);
    let image = mounted.harness_mut().render();
    let rgba = |color: Color| color.to_rgba8().to_u8_array();
    let at = |x: f64, y: f64| image.get_pixel(x as u32, y as u32).0;
    // A closed boundary edge, floating paper inside it, and the hard stock at the slip's foot
    // and trailing side, with no bar down its leading side.
    assert_eq!(at(slip.x0, slip.y0 + 10.), rgba(palette.boundary));
    assert_eq!(at(slip.x0 + 4., slip.y0 + 10.), rgba(palette.floating));
    assert_eq!(at(slip.x1 - 1., slip.y0 + 10.), rgba(palette.stock));
    assert_eq!(at(slip.x0 + 20., slip.y1 - 1.), rgba(palette.stock));
}

/// A narrowing window stacks the banner under a focused action, which keeps focus rather than
/// being rebuilt away from it.
#[test]
fn a_focused_action_keeps_focus_as_the_banner_stacks() {
    fn stacking(stacked: &mut bool) -> impl WidgetView<bool, Widget = Passthrough> + use<> {
        let palette = crate::presentation::palette(&WriterConfig::default());
        crate::keyed::keyed(
            (),
            flex_col((banner(
                &palette,
                (1., "Source needs repair"),
                (
                    label(1., "The accepted source has syntax problems"),
                    text_button("Reload", |_: &mut bool| {}),
                ),
                *stacked,
                WIDTH,
            ),)),
        )
    }
    let mut mounted = mount(false, stacking);
    let reload = mounted.id("Reload");
    mounted.harness_mut().render_root().focus_on(Some(reload));
    *mounted.state_mut() = true;
    mounted.settle();
    assert_eq!(mounted.harness().focused_widget_id(), Some(reload));
}

/// At 200% the banner stacks, and its caps lead-in sits on the message's first baseline, the
/// message being one of the views a banner chooses between, as the repair banner's is.
#[test]
fn a_stacked_lead_in_shares_the_message_s_baseline() {
    fn stacked(_: &mut ()) -> impl WidgetView<(), Widget = Passthrough> + use<> {
        let palette = crate::presentation::palette(&WriterConfig::default());
        let message: Either<Label, Label> =
            Either::B(print::caption(2., "Accepted source · Saved"));
        crate::keyed::keyed(
            (),
            flex_col((banner(
                &palette,
                (2., "Source needs repair"),
                (message, text_button("Reload", |_: &mut ()| {})),
                true,
                2. * WIDTH,
            ),)),
        )
    }
    let mut mounted = mount((), stacked);
    mounted.settle();
    let baseline = |words: &str| {
        let root = mounted.root_widget();
        let mut pending = vec![root];
        while let Some(widget) = pending.pop() {
            if widget.inner().get_debug_text().as_deref() == Some(words) {
                let ctx = widget.ctx();
                return ctx.window_transform().translation().y + ctx.first_baseline();
            }
            pending.extend(widget.children());
        }
        panic!("no {words:?}");
    };
    assert_eq!(
        baseline("SOURCE NEEDS REPAIR"),
        baseline("Accepted source · Saved")
    );
}

/// A wrapping message takes the height it is drawn at, at every width, so its action never
/// overlaps it.
#[test]
fn a_stacked_action_stays_inside_the_slip_at_every_width() {
    fn stacked(width: &mut i32) -> impl WidgetView<i32, Widget = Passthrough> + use<> {
        let palette = crate::presentation::palette(&WriterConfig::default());
        crate::keyed::keyed(
            (),
            flex_col((banner(
                &palette,
                (1., "Replies left over"),
                (
                    label(1., "over.toml reached the end without using ask_station")
                        .prop(LineBreaking::WordWrap),
                    flex_row((text_button("Open", |_: &mut i32| {}),)),
                ),
                true,
                f64::from(*width),
            ),)),
        )
    }
    let mut mounted = mount(300, stacked);
    let action = mounted.id("Open");
    for width in 300..700 {
        *mounted.state_mut() = width;
        mounted.settle();
        let slip = {
            let root = mounted.root_widget();
            bounds(&mounted, root.children()[0].children()[0].id())
        };
        let action = bounds(&mounted, action);
        assert!(
            action.y1 + STOCK <= slip.y1,
            "at {width}px the action ends at {} in a slip ending at {}",
            action.y1,
            slip.y1
        );
    }
}
