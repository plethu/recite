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
    views::{CrossAxisAlignment, FlexSpacer, flex_col, flex_row},
};

pub(super) fn report(
    flow: &Conversion,
    review: &Review,
    scale: f32,
    width: f64,
) -> impl WidgetView<App> + use<> {
    let readiness = review.readiness();
    let repair = readiness == Some(Readiness::NeedsRepair);
    let repair_saved = repair && matches!(flow.step, Step::Complete { .. });
    let summary = match (review.outcome, readiness) {
        (_, Some(Readiness::NeedsRepair)) => text(MsgId::WriterImportNeedsRepair),
        (Outcome::Exact, Some(Readiness::Playable)) => text(MsgId::WriterImportPlayable),
        (Outcome::Partial, Some(Readiness::Playable)) => text(MsgId::WriterImportPlayablePartial),
        (Outcome::Exact, _) => "No conversion losses found".to_owned(),
        (Outcome::Partial, _) => "Conversion needs attention".to_owned(),
        (Outcome::Invalid, _) => "Conversion could not continue".to_owned(),
    };
    let show_repair_help = repair_saved || (repair && review.findings.is_empty());
    let count = review.findings.len();
    let selected = review.findings.get(flow.finding_index);
    let position = format!("Finding {} of {count}", flow.finding_index + 1);
    // Orca announces the live region's name. A second simultaneous announcement
    // for the selected finding can interrupt the outcome.
    let announcement = match selected {
        Some(finding) if count > 1 => {
            format!(
                "{summary}. {position}. {}. {}",
                finding.location, finding.message
            )
        }
        _ => summary.clone(),
    };
    flex_col((
        status(
            announcement,
            flex_col((
                (!repair_saved).then(|| print::section_heading(scale, summary)),
                show_repair_help
                    .then(|| paragraph(scale, text(MsgId::WriterImportRepairHelp), width)),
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
        selected.map(|finding| {
            named(
                "Conversion findings",
                flex_col((
                    flex_row((
                        print::meta(scale, position),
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
                    named(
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
