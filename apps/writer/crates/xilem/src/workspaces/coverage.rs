//! Frontend views over `recite_writer_app::workspaces::coverage`.
use super::*;
use crate::WriterLayout;
use crate::attention::{Pane, PaneEntry, Region};
use crate::presentation::banner::banner;
use crate::presentation::group::named;
use crate::presentation::row::{listed, row};
use crate::presentation::segments::{segment, segments_along};
use crate::presentation::sheet_text::one_line;
use crate::presentation::tokens::size;
use crate::presentation::{Type, control_inset, paragraph, print, space};
use recite_compiler::authoring::CoverageKind;
use recite_writer_app::workspaces::coverage::{Outcome, gap_context, gap_words, run_note};
use recite_writer_model::FixtureCoverage;
use xilem::{
    WidgetView,
    core::one_of::Either,
    masonry::{kurbo::Axis, layout::AsUnit, properties::Dimensions},
    style::Style,
    view::{CrossAxisAlignment, FlexExt, flex_col, flex_row, virtual_scroll},
};

pub(super) fn panel(writer: &Writer) -> impl WidgetView<Writer> + use<> {
    let width = writer.page_width().min(800. * f64::from(writer.ui_scale()));
    flex_col((
        crate::view::tool_head(
            writer,
            "Coverage",
            (print::primary_action(
                writer.ui_scale(),
                "Run fixtures",
                &writer.palette,
                blocked(writer),
                |writer: &mut Writer| writer.run_coverage(None),
            ),),
        )
        .prop(PaneEntry(true)),
        scenes(writer),
        stale(writer, width),
        outcome(writer, width),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
    .prop(Region(Some(Pane::Coverage)))
    .width(writer.page_width().px())
}

fn blocked(writer: &Writer) -> bool {
    writer.phase() != Phase::Writing || writer.navigation.busy() || writer.work.busy()
}

/// The scene the fixtures start from; one scene is not a choice.
fn scenes(writer: &Writer) -> Option<impl WidgetView<Writer> + use<>> {
    let panel = &writer.workspaces.coverage;
    (panel.scenes.len() > 1).then(|| {
        let scale = writer.ui_scale();
        let disabled = blocked(writer);
        let choices = panel
            .scenes
            .iter()
            .map(|scene| {
                let id = scene.id.clone();
                segment(
                    scale,
                    &writer.palette,
                    scene.id.clone(),
                    panel.scene.as_ref() == Some(&scene.id),
                    disabled,
                    move |writer: &mut Writer| writer.run_coverage(Some(id.clone())),
                )
            })
            .collect::<Vec<_>>();
        flex_row((
            print::meta(scale, "Start from").color(writer.palette.muted),
            named(
                "Start scene",
                segments_along(
                    &writer.palette,
                    if choices.len() > 4 {
                        Axis::Vertical
                    } else {
                        Axis::Horizontal
                    },
                    choices,
                ),
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(space::SIBLINGS.px())
    })
}

/// The list describes the script as it was when the fixtures last ran.
fn stale(writer: &Writer, width: f64) -> Option<impl WidgetView<Writer> + use<>> {
    writer.coverage_is_stale().then(|| {
        let scale = writer.ui_scale();
        banner(
            &writer.palette,
            (scale, "Out of date"),
            (
                Type::Control.label(scale, "The script has changed since these fixtures ran."),
                flex_row(()),
            ),
            false,
            width,
        )
    })
}

fn outcome(writer: &Writer, width: f64) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let words = match &writer.workspaces.coverage.outcome {
        Some(Outcome::Ran(coverage)) => return Either::A(report(writer, coverage, width)),
        None => "Running the project's fixtures…".to_owned(),
        Some(Outcome::NoScenes) => {
            "This project has no scenes to start from. Add a [[scenes]] entry with an id, an \
             asset path and a start block to recite.project.toml, then run again."
                .to_owned()
        }
        Some(Outcome::NoFixtures) => {
            "No fixtures to run. List them under [discovery] in recite.project.toml, such as \
             fixtures = [\"fixtures/**/*.toml\"], then run again."
                .to_owned()
        }
        Some(Outcome::Failed(message)) => message.clone(),
    };
    Either::B(paragraph(scale, words, width))
}

fn report(
    writer: &Writer,
    coverage: &FixtureCoverage,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let report = &coverage.report;
    let fixtures = &report.identity().fixtures;
    let notes = report
        .runs()
        .zip(fixtures)
        .filter_map(|((outcome, _), fixture)| run_note(&fixture.path, outcome))
        .chain(
            coverage
                .unreadable
                .iter()
                .map(|(fixture, error)| format!("{} could not be read: {error}", fixture.key)),
        )
        .map(|note| paragraph(scale, note, width))
        .collect::<Vec<_>>();
    let gaps = coverage.gaps.len();
    flex_col((
        print::meta(scale, summary(coverage)).color(writer.palette.muted),
        notes,
        if gaps == 0 {
            Either::A(paragraph(
                scale,
                "The fixtures reach every beat, line, reply and branch from this scene.",
                width,
            ))
        } else {
            Either::B(gap_list(writer, gaps, width))
        },
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

/// "3 fixtures · 12 of 15 lines · 4 of 6 replies chosen · 2 of 3 branches", leaving out kinds the
/// scene does not have.
fn summary(coverage: &FixtureCoverage) -> String {
    let fixtures = coverage.report.identity().fixtures.len();
    let mut parts = vec![format!(
        "{fixtures} {}",
        if fixtures == 1 { "fixture" } else { "fixtures" }
    )];
    for (kind, noun) in [
        (CoverageKind::Block, "beats entered"),
        (CoverageKind::Line, "lines said"),
        (CoverageKind::Choice, "replies chosen"),
        (CoverageKind::Arm, "branches taken"),
    ] {
        let counts = coverage.counts(kind);
        if counts.total > 0 {
            parts.push(format!("{} of {} {noun}", counts.visited, counts.total));
        }
    }
    parts.join(" · ")
}

fn gap_list(writer: &Writer, count: usize, width: f64) -> impl WidgetView<Writer> + use<> {
    let scale = f64::from(writer.ui_scale());
    // Only the rows in view are mounted; the list keeps the sheet's height below the summary.
    let fitting = ((writer.viewport.height / scale - size::MASTER_CHROME) / size::ROW)
        .floor()
        .max(size::PICKER_ROWS as f64) as usize;
    let lines = count.min(fitting) as f64 * size::ROW * scale;
    flex_col((
        print::section_heading(writer.ui_scale(), format!("{count} not reached")),
        virtual_scroll(count, move |writer: &mut Writer, position| {
            gap_row(writer, position, width)
        })
        // Each row is a Tab stop; the list itself is not.
        .accessible_label("Not reached")
        .focusable(false)
        .dims((width.px(), lines.px())),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

/// A gap as one row: what it is from the row's start, and what no fixture did with it set against
/// its end. Pressing it opens the line in the script.
fn gap_row(writer: &Writer, position: usize, width: f64) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let Some(gap) = writer.workspaces.coverage.gaps().get(position) else {
        return Either::B(flex_col(()));
    };
    let (words, context) = (gap_words(gap), gap_context(gap));
    let line = width - 2. * control_inset(scale);
    let height = f64::from(Type::Control.metrics().1 * scale);
    let caption = format!("{words} · {context}");
    Either::A(listed(
        false,
        row(
            false,
            flex_row((
                one_line(words, Type::Control, scale, writer.palette.ink).flex(1.),
                one_line(context, Type::Meta, scale, writer.palette.muted),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(space::TEXT.px())
            .dims(
                Dimensions::AUTO
                    .with_width(line.px())
                    .with_height(height.px()),
            ),
            move |writer: &mut Writer| writer.open_coverage_item(position),
        )
        .accessible_label(caption),
    ))
}
