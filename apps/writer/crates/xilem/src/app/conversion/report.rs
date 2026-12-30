use super::{App, Conversion, Outcome, Step, WidgetView};
use crate::presentation::{
    group::{named, status},
    paragraph, print, space,
};
use recite_writer_app::conversion::{Readiness, Review};
use recite_writer_session::messages::{MsgId, text};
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
    let repair = review.readiness() == Some(Readiness::NeedsRepair);
    let repair_saved = repair && matches!(flow.step, Step::Complete { .. });
    let summary = if repair {
        text(MsgId::WriterImportNeedsRepair)
    } else {
        match review.outcome {
            Outcome::Exact => "No conversion losses found",
            Outcome::Partial => "Conversion needs attention",
            Outcome::Invalid => "Conversion could not continue",
        }
        .to_owned()
    };
    let note = if repair_saved || (repair && review.findings.is_empty()) {
        Some(MsgId::WriterImportRepairHelp)
    } else {
        (review.readiness() == Some(Readiness::Playable)).then_some(MsgId::WriterImportPlayable)
    };
    let count = review.findings.len();
    flex_col((
        status(
            "Preview result",
            flex_col((
                (!repair_saved).then(|| print::section_heading(scale, summary)),
                note.map(|id| paragraph(scale, text(id), width)),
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
