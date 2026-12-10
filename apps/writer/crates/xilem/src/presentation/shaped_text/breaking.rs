//! Where shaped text wraps, and aligning its lines once they are broken.
use super::*;

/// Aligns `layout`, broken at `max_advance`, within `width`.
///
/// Parley takes the alignment width from line breaking, so the lines are broken again with the
/// same constraint and each given `width`, as Masonry's `Label` does.
pub(super) fn align_within(
    layout: &mut Layout<BrushIndex>,
    max_advance: Option<f32>,
    width: f32,
    align: TextAlign,
) {
    let max_advance = max_advance.unwrap_or(f32::MAX);
    let mut breaker = layout.break_lines();
    breaker.state_mut().set_layout_max_advance(max_advance);
    breaker.state_mut().set_line_max_advance(max_advance);
    while breaker.break_next().is_some() {
        breaker.set_prior_line_width(width);
    }
    breaker.finish();
    layout.align(align, TextAlignOptions::default());
}

/// The inline extent to wrap at for a measurement, or `None` when unbounded.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Parley lays text out in f32, which holds any widget's length"
)]
pub(super) fn max_advance(
    breaking: LineBreaking,
    inline_axis: bool,
    request: LenReq,
    cross: Option<Length>,
) -> Option<f32> {
    if breaking != LineBreaking::WordWrap {
        return None;
    }
    let length = match (inline_axis, request) {
        (true, LenReq::MinContent) => Some(Length::ZERO),
        (true, LenReq::MaxContent) => None,
        (true, LenReq::FitContent(space)) => Some(space),
        // Block extent follows the inline extent; without one, use the inline default.
        (false, LenReq::MinContent) => cross.or(Some(Length::ZERO)),
        (false, LenReq::MaxContent | LenReq::FitContent(_)) => cross,
    };
    length.map(|length| length.get() as f32)
}
