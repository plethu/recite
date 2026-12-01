//! The coverage sheet: what the project's fixtures reach from one scene, at one revision.
use super::*;
use recite_compiler::authoring::{CoverageState, CoverageUnit, RunFailure, RunOutcome};
use recite_writer_model::{DocumentVersion, FixtureCoverage, Gap};
use recite_writer_session::choices::display_name;
use recite_writer_session::location::{Location, Screen as LinkedScreen};

/// A manifest scene: where a coverage run starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub id: String,
    pub block: String,
}

pub enum Outcome {
    Ran(Box<FixtureCoverage>),
    /// The manifest declares no scene to start from.
    NoScenes,
    /// `[discovery].fixtures` selects no fixtures.
    NoFixtures,
    Failed(String),
}

#[derive(Default)]
pub struct Panel {
    pub scenes: Vec<Scene>,
    /// The scene the last run started from, and the next run's default.
    pub scene: Option<String>,
    pub outcome: Option<Outcome>,
}

impl Panel {
    pub fn report(&self) -> Option<&FixtureCoverage> {
        match &self.outcome {
            Some(Outcome::Ran(coverage)) => Some(coverage),
            _ => None,
        }
    }

    /// Items no fixture visited, in source order: the list the sheet shows.
    pub fn gaps(&self) -> &[Gap] {
        self.report().map_or(&[], |coverage| &coverage.gaps)
    }

    /// The results describe an earlier revision than the one being written.
    pub fn stale(&self, current: DocumentVersion) -> bool {
        self.report()
            .is_some_and(|coverage| coverage.revision != current)
    }
}

impl Writer {
    /// Runs the project's fixtures again from `scene`, or from the scene last used.
    pub fn run_coverage(&mut self, scene: Option<String>) {
        if let Some(scene) = scene {
            self.workspaces.coverage.scene = Some(scene);
        }
        self.navigate(crate::navigation::Target::ProjectWorkspace(Open::Coverage));
    }

    pub fn coverage_is_stale(&self) -> bool {
        self.workspaces
            .coverage
            .stale(self.session.model().document().revision())
    }

    /// Opens the beat, line or reply a coverage item names in the script.
    pub fn open_coverage_item(&mut self, index: usize) {
        let Some(Gap { item, .. }) = self.workspaces.coverage.gaps().get(index) else {
            return;
        };
        let passage = match &item.unit {
            CoverageUnit::Line(id) => Some(id.as_str().to_owned()),
            CoverageUnit::Choice(id) => Some(id.as_str().to_owned()),
            CoverageUnit::Block(_) | CoverageUnit::Arm(_) => None,
        };
        let location = Location {
            screen: LinkedScreen::Write,
            document: item.location.file.clone(),
            beat: Some(item.block.as_str().to_owned()),
            passage,
            source: false,
            view: Some(recite_config::WriterView::Script),
            page: 0,
            ..self.current_location()
        };
        self.navigate(crate::navigation::Target::Selection(location));
    }
}

/// What a gap is, in a writer's words: the line or reply itself, the beat, or the branch.
pub fn gap_words(gap: &Gap) -> String {
    match (&gap.item.unit, &gap.text) {
        (CoverageUnit::Line(_) | CoverageUnit::Choice(_), Some(text)) => text.clone(),
        (CoverageUnit::Block(id), _) => display_name(id.as_str()),
        (CoverageUnit::Arm(key), _) => {
            let arm = key.as_str().rsplit_once('#').map_or("", |(_, arm)| arm);
            let arm = if arm == "_" { "otherwise" } else { arm };
            format!("{arm} branch at line {}", gap.item.location.start.line())
        }
        (unit, None) => unit.key().to_owned(),
    }
}

/// Where a gap is and what no fixture did with it: "Station History · never said".
pub fn gap_context(gap: &Gap) -> String {
    let missed = match (&gap.item.unit, gap.item.state) {
        (CoverageUnit::Block(_), _) => return "Beat never entered".to_owned(),
        (CoverageUnit::Choice(_), CoverageState::OfferedOnly) => "offered, never chosen",
        (CoverageUnit::Choice(_), _) => "never offered",
        (CoverageUnit::Line(_), _) => "never said",
        (CoverageUnit::Arm(_), _) => "never taken",
    };
    format!("{} · {missed}", display_name(gap.item.block.as_str()))
}

/// Why a fixture stopped before the end, as a sentence, or nothing when it ran through.
pub fn run_note(fixture: &str, outcome: &RunOutcome) -> Option<String> {
    let why = match outcome {
        RunOutcome::Completed => return None,
        RunOutcome::StoppedAtLimit { limit } => {
            format!(
                "stopped after {} steps without reaching the end",
                grouped(*limit)
            )
        }
        RunOutcome::Failed(RunFailure::MissingCondition { query }) => {
            format!("stopped: it has no [conditions] answer for {query}")
        }
        RunOutcome::Failed(RunFailure::MissingChoice { prompt_keys }) => format!(
            "stopped: it has no [choices] entry for {}",
            prompt_keys.join(", ")
        ),
        RunOutcome::Failed(RunFailure::UnacknowledgedEffect { effect }) => format!(
            "stopped at the blocking effect {effect}; set [effects] auto_ack_blocking to go on"
        ),
        RunOutcome::Failed(RunFailure::Error { message }) => format!("failed: {message}"),
    };
    Some(format!("{fixture} {why}."))
}

#[cfg(test)]
mod tests;

/// A count with its thousands grouped, as 10,000.
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
