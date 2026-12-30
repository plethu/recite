use super::{App, Conversion, Outcome, WidgetView};
use crate::presentation::{
    group::{named, status},
    paragraph, print, space,
};
use recite_writer_app::conversion::Review;
use xilem::{
    masonry::layout::AsUnit,
    style::Style,
    view::{CrossAxisAlignment, FlexSpacer, flex_col, flex_row},
};

pub(super) fn report(
    flow: &Conversion,
    review: &Review,
    scale: f32,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let summary = match review.outcome {
        Outcome::Exact => "No conversion losses found",
        Outcome::Partial => "Conversion needs attention",
        Outcome::Invalid => "Conversion could not continue",
    };
    let count = review.findings.len();
    flex_col((
        status(
            "Preview result",
            flex_col((
                print::section_heading(scale, summary),
                paragraph(
                    scale,
                    if review.outcome == Outcome::Invalid {
                        review.format.label().to_owned()
                    } else {
                        let count = review.files.len();
                        format!(
                            "{} · {count} {}",
                            review.format.label(),
                            if count == 1 {
                                "output file"
                            } else {
                                "output files"
                            }
                        )
                    },
                    width,
                ),
                (!review.languages.is_empty()).then(|| {
                    paragraph(
                        scale,
                        format!("Translations · {}", review.languages.join(", ")),
                        width,
                    )
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(space::UNIT.px()),
        ),
        review.findings.get(flow.finding_index).map(|finding| {
            named(
                "Conversion findings",
                flex_col((
                    flex_row((
                        print::meta(
                            scale,
                            format!("Finding {} of {count}", flow.finding_index + 1),
                        ),
                        FlexSpacer::Flex(1.),
                        print::action(
                            scale,
                            "Previous finding",
                            flow.finding_index == 0,
                            |app: &mut App| app.step_conversion_finding(false),
                        ),
                        print::action(
                            scale,
                            "Next finding",
                            flow.finding_index + 1 == count,
                            |app: &mut App| app.step_conversion_finding(true),
                        ),
                    ))
                    .gap(space::UNIT.px())
                    .width(width.px()),
                    status(
                        "Selected finding",
                        flex_col((
                            print::section_heading(scale, finding.title),
                            paragraph(scale, finding.location.clone(), width),
                            paragraph(scale, finding.message.clone(), width),
                            paragraph(scale, finding.next.clone(), width),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(space::UNIT.px()),
                    ),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(space::SIBLINGS.px()),
            )
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}
