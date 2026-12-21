//! Frontend views over `recite_writer_app::workspaces::coverage`.
use super::*;
use crate::WriterLayout;
use crate::attention::{Pane, PaneEntry, Region};
use crate::presentation::banner::banner;
use crate::presentation::group::named;
use crate::presentation::marks::underscored;
use crate::presentation::row::{listed, row};
use crate::presentation::segments::{segment, segments_along};
use crate::presentation::sheet_text::one_line;
use crate::presentation::tokens::size;
use crate::presentation::{Type, control_inset, paragraph, print, space, text_button};
use recite_compiler::authoring::CoverageUnit;
use recite_writer_app::workspaces::coverage::{
    Outcome, gap_context, gap_words, gaps_heading, not_run_note, run_note, summary,
};
use recite_writer_model::FixtureCoverage;
use xilem::accessibility::Accessibility;
use xilem::{
    WidgetView,
    core::one_of::Either,
    masonry::{
        kurbo::Axis,
        layout::AsUnit,
        properties::{Dimensions, LineBreaking},
    },
    style::Style,
    view::{CrossAxisAlignment, flex_col, flex_row, virtual_scroll},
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
        .prop(PaneEntry(
            writer.workspaces.coverage.opened.is_none()
                && !writer.workspaces.coverage.needs_project_file(),
        )),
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
    writer.coverage_blocked()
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
                    scene.name.clone(),
                    panel.scene.as_ref() == Some(&scene.id),
                    disabled,
                    move |writer: &mut Writer| writer.run_coverage(Some(id.clone())),
                )
            })
            .collect::<Vec<_>>();
        flex_row((
            print::meta(scale, "Start from").color(writer.palette.muted),
            named(
                "Start from",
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
                Type::Control
                    .label(scale, "The script has changed since these fixtures ran.")
                    .prop(LineBreaking::WordWrap),
                text_button(scale, "Run fixtures", |writer: &mut Writer| {
                    writer.run_coverage(None)
                })
                .disabled(blocked(writer)),
            ),
            width < 560. * f64::from(scale),
            width,
        )
    })
}

fn outcome(writer: &Writer, width: f64) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let panel = &writer.workspaces.coverage;
    let (words, snippet) = match &panel.outcome {
        Some(Outcome::Ran(coverage)) => return Either::A(report(writer, coverage, width)),
        None => (String::new(), None),
        Some(Outcome::NoScenes) => (
            "This project has no scenes to start from. Add a [[scenes]] entry with an id, an \
             asset path and a start block to recite.project.toml, then run fixtures."
                .to_owned(),
            None,
        ),
        Some(Outcome::NoFixtures) => (
            "No fixtures to run. Select them under [discovery] in recite.project.toml, then run \
             fixtures:"
                .to_owned(),
            Some("fixtures = [\"fixtures/**/*.toml\"]"),
        ),
        Some(Outcome::Unreadable(message) | Outcome::Failed(message)) => (message.clone(), None),
    };
    Either::B(
        flex_col((
            paragraph(scale, words, width.min(measure(scale))),
            snippet.map(|snippet| print::id(scale, snippet).color(writer.palette.ink)),
            // Until the project file changes nothing can run, so its action takes the sheet's
            // focus ahead of Run fixtures.
            panel.needs_project_file().then(|| {
                flex_col((
                    text_button(scale, "Open project file", Writer::open_coverage_manifest)
                        .disabled(writer.project_action_blocked() || writer.external.busy()),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .prop(PaneEntry(true))
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(space::TEXT.px()),
    )
}

/// The reading measure for guidance on a tool sheet.
fn measure(scale: f32) -> f64 {
    560. * f64::from(scale)
}

/// An errata slip with no action: something the writer should know before trusting the list.
fn slip(
    writer: &Writer,
    lead: &'static str,
    note: String,
    fixture: String,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    banner(
        &writer.palette,
        (scale, lead),
        (
            Type::Control
                .label(scale, note)
                .prop(LineBreaking::WordWrap),
            flex_row((
                text_button(scale, "Open fixture", move |writer: &mut Writer| {
                    writer.open_coverage_fixture(&fixture);
                })
                .disabled(writer.project_action_blocked() || writer.external.busy()),
            )),
        ),
        true,
        width,
    )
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
        .filter_map(|((outcome, _), fixture)| {
            run_note(&fixture.path, outcome)
                .map(|(label, note)| (label, note, fixture.path.clone()))
        })
        .map(|(label, note, fixture)| slip(writer, label, note, fixture, width))
        .chain(coverage.not_run.iter().map(|(fixture, problem)| {
            slip(
                writer,
                "Did not run",
                not_run_note(&fixture.key, problem),
                fixture.key.clone(),
                width,
            )
        }))
        .collect::<Vec<_>>();
    let gaps = coverage.gaps.len();
    let slips = notes.len() + usize::from(writer.coverage_is_stale());
    flex_col((
        print::section_heading(
            scale,
            if gaps == 0 {
                "Everything reached".to_owned()
            } else {
                gaps_heading(&coverage.gaps)
            },
        ),
        print::meta(scale, summary(coverage)).color(writer.palette.muted),
        notes,
        if gaps == 0 {
            Either::A(paragraph(
                scale,
                "The fixtures reach every beat, line, reply and branch this scene leads to.",
                width.min(measure(scale)),
            ))
        } else {
            Either::B(gap_list(writer, gaps, slips, width))
        },
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(space::TEXT.px())
}

/// A gap row holds its words over its context, two lines and the underscore's room tall.
const PITCH: f64 = size::ROW + 18.;

/// What one slip or banner above the list takes from its height, with the gap after it. The
/// master chrome already leaves room for the first.
const SLIP: f64 = 64.;

fn gap_list(
    writer: &Writer,
    count: usize,
    slips: usize,
    width: f64,
) -> impl WidgetView<Writer> + use<> {
    let scale = f64::from(writer.ui_scale());
    // Only the rows in view are mounted; the list keeps the sheet's height below the summary and
    // any slips, so the sheet itself does not scroll as well.
    let chrome = size::MASTER_CHROME + SLIP * size::count(slips.saturating_sub(1)) + 8.;
    let fitting = size::fitting(writer.viewport.height / scale - chrome, PITCH).max(4);
    let lines = size::count(count.min(fitting)) * PITCH * scale;
    virtual_scroll(count, move |writer: &mut Writer, position| {
        gap_row(writer, position, width)
    })
    // Each row is a Tab stop; the list itself is not.
    .focusable(false)
    .jump_to(writer.workspaces.coverage.opened)
    .dims((width.px(), lines.px()))
    .accessible_label("Not reached")
}

/// A gap as one row: what it is, and under it where it is and what no fixture did with it. The
/// words keep one line, cut with an ellipsis, and the row's name carries them whole. Pressing it
/// opens the line in the script; the row last opened stays marked until the next run.
fn gap_row(writer: &Writer, position: usize, width: f64) -> impl WidgetView<Writer> + use<> {
    let scale = writer.ui_scale();
    let panel = &writer.workspaces.coverage;
    let Some(gap) = panel.gaps().get(position) else {
        return Either::B(flex_col(()));
    };
    let selected = panel.opened == Some(position);
    let (words, context) = (gap_words(gap), gap_context(gap));
    // The script's own words are quoted in its face; beats and branches are named by the sheet.
    let role = match gap.item.unit {
        CoverageUnit::Line(_) | CoverageUnit::Choice(_) if gap.text.is_some() => Type::Quote,
        _ => Type::Control,
    };
    let line = width - 2. * control_inset(scale);
    let height = f64::from((Type::Control.metrics().1 + Type::Meta.metrics().1 + 2.) * scale);
    let caption = format!("{words} · {context}");
    Either::A(
        flex_col((listed(
            selected,
            row(
                selected,
                flex_col((
                    underscored(
                        &writer.palette,
                        selected,
                        f64::from(scale),
                        one_line(words, role, scale, writer.palette.ink),
                    ),
                    one_line(context, Type::Meta, scale, writer.palette.muted),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                // Room for the selected row's underscore above the context.
                .gap((2. * f64::from(scale)).px())
                .dims(
                    Dimensions::AUTO
                        .with_width(line.px())
                        .with_height(height.px()),
                ),
                move |writer: &mut Writer| writer.open_coverage_item(position),
            )
            .accessible_label(caption),
        ),))
        .prop(PaneEntry(selected)),
    )
}
