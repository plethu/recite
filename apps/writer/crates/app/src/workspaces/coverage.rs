//! The coverage sheet: what the project's fixtures reach from one scene, at one revision.
use super::*;
use recite_compiler::authoring::{
    CoverageKind, CoverageState, CoverageUnit, RunFailure, RunOutcome,
};
use recite_writer_model::{DocumentVersion, FixtureCoverage, Gap, Inside};
use recite_writer_session::location::{Location, Screen as LinkedScreen};

/// A manifest scene: where a coverage run starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub id: String,
    /// What the picker calls it: the manifest's title, or the id.
    pub name: String,
    pub block: String,
}

pub enum Outcome {
    Ran(Box<FixtureCoverage>),
    /// The manifest declares no scene to start from.
    NoScenes,
    /// `[discovery].fixtures` selects no fixtures.
    NoFixtures,
    /// The project file could not be read.
    Unreadable(String),
    Failed(String),
}

#[derive(Default)]
pub struct Panel {
    pub scenes: Vec<Scene>,
    /// The scene the last run started from, and the next run's default.
    pub scene: Option<String>,
    pub outcome: Option<Outcome>,
    /// The gap last opened from this run, held so a return lands on it.
    pub opened: Option<usize>,
    /// A run asked for while another was pending, with its scene; it starts once that one lands.
    queued: Option<Option<String>>,
}

impl Panel {
    pub fn report(&self) -> Option<&FixtureCoverage> {
        match &self.outcome {
            Some(Outcome::Ran(coverage)) => Some(coverage),
            _ => None,
        }
    }

    /// Takes a run's results. The gap last opened keeps its mark when the run still lists it, so
    /// returning to the sheet, which runs the fixtures again, lands where the writer left.
    pub(super) fn accept(&mut self, scenes: Vec<Scene>, scene: Option<String>, outcome: Outcome) {
        let opened = self
            .opened
            .and_then(|index| self.gaps().get(index))
            .map(|gap| gap.item.unit.clone())
            .filter(|_| self.scene == scene);
        self.scenes = scenes;
        self.scene = scene;
        self.outcome = Some(outcome);
        self.opened =
            opened.and_then(|unit| self.gaps().iter().position(|gap| gap.item.unit == unit));
    }

    /// Items no fixture visited, in source order: the list the sheet shows.
    pub fn gaps(&self) -> &[Gap] {
        self.report().map_or(&[], |coverage| &coverage.gaps)
    }

    /// What the last run found, in a sentence for the status line.
    pub(super) fn result(&self) -> String {
        match &self.outcome {
            Some(Outcome::Ran(coverage)) if coverage.gaps.is_empty() => {
                "Fixtures ran: everything reached.".into()
            }
            Some(Outcome::Ran(coverage)) => {
                format!("Fixtures ran: {}.", gaps_heading(&coverage.gaps))
            }
            Some(Outcome::NoScenes) => "No scenes to start from.".into(),
            Some(Outcome::NoFixtures) => "No fixtures to run.".into(),
            Some(Outcome::Unreadable(message) | Outcome::Failed(message)) => message.clone(),
            None => "Ready".into(),
        }
    }

    /// Nothing can run until the project file changes, so opening it is the next step.
    pub fn needs_project_file(&self) -> bool {
        matches!(
            self.outcome,
            Some(Outcome::NoScenes | Outcome::NoFixtures | Outcome::Unreadable(_))
        )
    }

    /// The results describe an earlier revision than the one being written.
    pub fn stale(&self, current: DocumentVersion) -> bool {
        self.report()
            .is_some_and(|coverage| coverage.revision != current)
    }
}

impl Writer {
    /// Runs the project's fixtures again from `scene`, or from the scene last used. A request
    /// made while a run is pending waits for it, so the sheet's controls stay usable meanwhile.
    pub fn run_coverage(&mut self, scene: Option<String>) {
        if self.coverage_pending() {
            self.workspaces.coverage.queued = Some(scene);
            return;
        }
        if let Some(scene) = scene {
            self.workspaces.coverage.scene = Some(scene);
        }
        self.navigate(crate::navigation::Target::ProjectWorkspace(Open::Coverage));
    }

    /// A coverage run is on its way to the sheet.
    fn coverage_pending(&self) -> bool {
        matches!(
            self.navigation.pending_target(),
            Some(crate::navigation::Target::ProjectWorkspace(Open::Coverage))
        )
    }

    pub(crate) fn run_queued_coverage(&mut self) {
        if let Some(scene) = self.workspaces.coverage.queued.take() {
            self.run_coverage(scene);
        }
    }

    /// The sheet cannot start a run: another action holds the editor.
    pub fn coverage_blocked(&self) -> bool {
        self.phase != Phase::Writing
            || self.work.busy()
            || (self.navigation.busy() && !self.coverage_pending())
    }

    /// Opens the project file in the external editor, where `[discovery]` selects fixtures.
    pub fn open_coverage_manifest(&mut self) {
        self.open_coverage_file(recite_config::PROJECT_MANIFEST_FILE);
    }

    /// Opens a fixture, named by its project-relative key, in the external editor.
    pub fn open_coverage_fixture(&mut self, key: &str) {
        self.open_coverage_file(key);
    }

    fn open_coverage_file(&mut self, relative: &str) {
        if self.external.busy() || self.project_action_blocked() {
            return;
        }
        let Some(project) = self.session.project() else {
            return;
        };
        let path = project.root().join(relative);
        let request =
            crate::external_editor::Request::coverage_file(project, path, self.editor.clone());
        self.launch_editor(std::sync::Arc::new(request));
    }

    pub fn coverage_is_stale(&self) -> bool {
        self.workspaces
            .coverage
            .stale(self.session.model().document().revision())
    }

    /// Opens the beat, line or reply a coverage item names in the script.
    pub fn open_coverage_item(&mut self, index: usize) {
        let Some(item) = self
            .workspaces
            .coverage
            .gaps()
            .get(index)
            .map(|gap| gap.item.clone())
        else {
            return;
        };
        let passage = match &item.unit {
            CoverageUnit::Line(id) => Some(id.as_str().to_owned()),
            CoverageUnit::Choice(id) => Some(id.as_str().to_owned()),
            CoverageUnit::Block(_) | CoverageUnit::Arm(_) => None,
        };
        let document = self.session.model().document();
        // A stale list can name a line since deleted or renamed; say so rather than misdirect.
        if let Some(id) = &passage
            && document.key().to_string() == item.location.file
            && document.find_passage(id).ok().flatten().is_none()
        {
            self.status =
                "That line is no longer in the script. Run fixtures to update the list.".into();
            return;
        }
        self.workspaces.coverage.opened = Some(index);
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

/// What a gap is: the line or reply itself, the beat's id, or the branch.
pub fn gap_words(gap: &Gap) -> String {
    match (&gap.item.unit, &gap.text) {
        (CoverageUnit::Line(_) | CoverageUnit::Choice(_), Some(text)) => text.clone(),
        (CoverageUnit::Block(id), _) => id.as_str().to_owned(),
        (CoverageUnit::Arm(key), _) => {
            let arm = key.as_str().rsplit_once('#').map_or("", |(_, arm)| arm);
            let arm = if arm == "_" { "otherwise" } else { arm };
            format!("{arm} branch at line {}", gap.item.location.start.line())
        }
        (unit, None) => unit.key().to_owned(),
    }
}

/// Where a gap is and what no fixture did with it: "station_history · never said".
pub fn gap_context(gap: &Gap) -> String {
    let missed = match (&gap.item.unit, gap.item.state) {
        (CoverageUnit::Block(_), _) => return beat_context(gap.inside),
        (CoverageUnit::Choice(_), CoverageState::OfferedOnly) => "offered, never chosen",
        (CoverageUnit::Choice(_), _) => "never offered",
        (CoverageUnit::Line(_), _) => "never said",
        (CoverageUnit::Arm(_), _) => "never taken",
    };
    format!("{} · {missed}", gap.item.block)
}

/// "Beat never entered · 2 lines and 3 replies inside": what the beat's one row stands for.
fn beat_context(inside: Inside) -> String {
    let parts = [
        (inside.lines, "line", "lines"),
        (inside.replies, "reply", "replies"),
        (inside.branches, "branch", "branches"),
    ]
    .into_iter()
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
    .collect::<Vec<_>>();
    match parts.as_slice() {
        [] => "Beat never entered".to_owned(),
        _ => format!("Beat never entered · {} inside", listed(&parts)),
    }
}

/// The list's heading, naming each kind it holds: "5 beats and 3 replies not reached".
pub fn gaps_heading(gaps: &[Gap]) -> String {
    let count = |kind: CoverageKind| {
        gaps.iter()
            .filter(|gap| gap.item.unit.kind() == kind)
            .count()
    };
    let parts = [
        (CoverageKind::Block, "beat", "beats"),
        (CoverageKind::Line, "line", "lines"),
        (CoverageKind::Choice, "reply", "replies"),
        (CoverageKind::Arm, "branch", "branches"),
    ]
    .into_iter()
    .map(|(kind, one, many)| (count(kind), one, many))
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, many)| format!("{count} {}", if count == 1 { one } else { many }))
    .collect::<Vec<_>>();
    format!("{} not reached", listed(&parts))
}

/// "a", "a and b", "a, b and c".
fn listed(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "3 fixtures · 12 of 15 lines · 4 of 6 replies chosen · 2 of 3 branches", leaving out kinds the
/// scene does not have.
pub fn summary(coverage: &FixtureCoverage) -> String {
    let fixtures = coverage.report.identity().fixtures.len();
    let mut parts = vec![format!(
        "{fixtures} {}",
        if fixtures == 1 { "fixture" } else { "fixtures" }
    )];
    for (kind, one, many) in [
        (CoverageKind::Block, "beat entered", "beats entered"),
        (CoverageKind::Line, "line said", "lines said"),
        (CoverageKind::Choice, "reply chosen", "replies chosen"),
        (CoverageKind::Arm, "branch taken", "branches taken"),
    ] {
        let counts = coverage.counts(kind);
        if counts.total > 0 {
            let noun = if counts.total == 1 { one } else { many };
            parts.push(format!("{} of {} {noun}", counts.visited, counts.total));
        }
    }
    parts.join(" · ")
}

/// Why a fixture could not run, as a sentence.
pub fn not_run_note(fixture: &str, problem: impl std::fmt::Display) -> String {
    format!("{fixture} did not run: {problem}.")
}

/// What was wrong with a fixture's run, as a label and a sentence; nothing when it ran through.
pub fn run_note(fixture: &str, outcome: &RunOutcome) -> Option<(&'static str, String)> {
    let why = match outcome {
        RunOutcome::Completed => return None,
        RunOutcome::StoppedAtLimit { limit } => format!(
            "stopped after {} steps without reaching the end; check whether its choices lead \
             round a loop",
            grouped(*limit)
        ),
        RunOutcome::Failed(RunFailure::MissingCondition { query }) => {
            format!("stopped: it has no [conditions] value for {query}")
        }
        RunOutcome::Failed(RunFailure::ConditionValuesUsedUp { query, listed }) => format!(
            "stopped: condition {query} was checked again, but the fixture's [conditions] lists only \
             {} for it; add a value for each check",
            counted(*listed, "value")
        ),
        RunOutcome::Failed(RunFailure::Reply(failure)) if outcome.reached_end() => {
            return Some(("Replies left over", format!("{fixture}: {failure}.")));
        }
        RunOutcome::Failed(RunFailure::Reply(failure)) => format!("stopped: {failure}"),
        RunOutcome::Failed(RunFailure::ChoicesUsedUp { key, listed }) => format!(
            "stopped: prompt {key} was reached again, but the fixture's [choices] lists only {} for \
             it; add a choice for each visit",
            counted(*listed, "choice")
        ),
        RunOutcome::Failed(RunFailure::MissingChoice { prompt_keys }) => format!(
            "stopped: it has no [choices] entry for {}",
            prompt_keys.join(", ")
        ),
        RunOutcome::Failed(RunFailure::UnacknowledgedEffect { effect }) => format!(
            "stopped at the blocking effect {effect}; set [effects] auto_ack_blocking to go on"
        ),
        RunOutcome::Failed(RunFailure::Error { message }) => format!("failed: {message}"),
    };
    Some((
        "Stopped early",
        format!("{fixture} {why}. Items it would have reached may be listed as not reached."),
    ))
}

#[cfg(test)]
mod tests;

/// A count with its thousands grouped, as 10,000.
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `count` of `noun`, as "1 value" or "2 values".
fn counted(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        count => format!("{} {noun}s", grouped(count)),
    }
}
