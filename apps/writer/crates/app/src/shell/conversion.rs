//! The conversion sheet retains its report until the author leaves it.
use super::*;
use crate::conversion::{Direction, Finished, Format, Operation, Outcome, Review, Source};
use std::path::{Path, PathBuf};
use tokio::sync::oneshot;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    File,
    Folder,
}

pub enum Step {
    Choose,
    Confirm(Format),
    Review(Box<Review>),
    Complete { path: PathBuf, review: Box<Review> },
}

#[derive(Clone, Copy)]
enum Activity {
    Browse,
    Detect,
    Preview,
    Write,
}

pub struct Conversion {
    cli: crate::conversion::Cli,
    pub direction: Direction,
    pub source: Option<PathBuf>,
    pub step: Step,
    pub source_text: String,
    pub mapping: String,
    pub destination: String,
    pub notice: Option<String>,
    pub finding_index: usize,
    pending: Option<(Activity, Option<oneshot::Sender<()>>)>,
}
impl Conversion {
    fn new(direction: Direction, source: Option<PathBuf>) -> Self {
        Self {
            cli: Default::default(),
            direction,
            source,
            step: Step::Choose,
            source_text: String::new(),
            mapping: String::new(),
            destination: String::new(),
            notice: None,
            finding_index: 0,
            pending: None,
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn status(&self) -> Option<&str> {
        self.pending
            .as_ref()
            .map(|(activity, cancel)| match (activity, cancel) {
                (Activity::Browse, _) => "Choosing a source…",
                (_, None) => "Cancelling conversion…",
                (Activity::Detect, _) => "Detecting source format…",
                (Activity::Preview, _) => "Preparing conversion preview…",
                (Activity::Write, _) => "Checking the report and preparing the new folder…",
            })
            .or(self.notice.as_deref())
    }

    pub fn can_write(&self) -> bool {
        !self.busy()
            && !self.destination.trim().is_empty()
            && matches!(&self.step, Step::Review(review) if review.outcome != Outcome::Invalid)
    }

    pub fn review(&self) -> Option<&Review> {
        match &self.step {
            Step::Review(review) | Step::Complete { review, .. } => Some(review),
            Step::Choose | Step::Confirm(_) => None,
        }
    }

    pub fn can_cancel(&self) -> bool {
        !matches!(self.pending, Some((_, None)))
    }
}

impl Shell {
    pub fn import_project(&mut self) {
        if self.show_welcome
            && self.conversion.is_none()
            && self.opening.is_none()
            && !self.auxiliary
        {
            self.conversion = Some(Conversion::new(Direction::Import, None));
        }
    }

    pub(crate) fn export_project(&mut self) {
        let Some(writer) = self.writer.as_ref() else {
            return;
        };
        if self.conversion.is_none()
            && !writer.project_action_blocked()
            && let Some(project) = writer.session.project()
        {
            self.conversion = Some(Conversion::new(
                Direction::Export,
                Some(project.root().to_owned()),
            ));
        }
    }

    pub fn choose_conversion_input(&mut self, choice: Choice) {
        if !self
            .conversion
            .as_ref()
            .is_some_and(|flow| flow.direction == Direction::Import && !flow.busy())
        {
            return;
        }
        let result = self.send(Job::ChooseConversionInput(choice));
        if let Some(flow) = &mut self.conversion {
            match result {
                Ok(()) => flow.pending = Some((Activity::Browse, None)),
                Err(error) => flow.notice = Some(error),
            }
        }
    }

    pub(super) fn conversion_input(&mut self, path: Option<PathBuf>) {
        let Some(flow) = &mut self.conversion else {
            return;
        };
        if !matches!(flow.pending, Some((Activity::Browse, _))) {
            return;
        }
        flow.pending = None;
        if let Some(path) = path {
            flow.source_text = path.display().to_string();
            flow.source = Some(path);
            flow.step = Step::Choose;
            flow.destination.clear();
            flow.mapping.clear();
            self.start_conversion(Activity::Detect, Operation::Preview(None));
        }
    }

    pub fn edit_conversion_source(&mut self, text: String) {
        if let Some(flow) = &mut self.conversion
            && flow.direction == Direction::Import
            && !flow.busy()
            && matches!(flow.step, Step::Choose)
        {
            flow.source = (!text.trim().is_empty()).then(|| PathBuf::from(text.trim()));
            flow.mapping.clear();
            flow.destination.clear();
            flow.source_text = text;
            flow.notice = None;
        }
    }

    pub fn detect_conversion_format(&mut self) {
        if let Some(flow) = &mut self.conversion
            && flow.direction == Direction::Import
            && !flow.busy()
            && !flow.source_text.trim().is_empty()
        {
            flow.source = Some(PathBuf::from(flow.source_text.trim()));
            self.start_conversion(Activity::Detect, Operation::Preview(None));
        }
    }

    pub fn select_import_format(&mut self, format: Format) {
        if let Some(flow) = &mut self.conversion
            && flow.direction == Direction::Import
            && !flow.busy()
            && flow.source.is_some()
        {
            flow.step = Step::Confirm(format);
            flow.notice = None;
        }
    }

    pub fn edit_conversion_mapping(&mut self, text: String) {
        if let Some(flow) = &mut self.conversion
            && matches!(flow.step, Step::Confirm(format) if format.accepts_mapping())
            && !flow.busy()
        {
            flow.mapping = text;
        }
    }

    pub fn preview_conversion(&mut self, format: Format) {
        let Some(flow) = &self.conversion else { return };
        if (flow.direction == Direction::Export && !Format::PROJECT.contains(&format))
            || matches!(flow.step, Step::Complete { .. })
        {
            return;
        }
        self.start_conversion(Activity::Preview, Operation::Preview(Some(format)));
    }

    pub fn change_conversion_format(&mut self) {
        if let Some(flow) = &mut self.conversion
            && !flow.busy()
            && !matches!(flow.step, Step::Complete { .. })
        {
            flow.step = Step::Choose;
            flow.notice = None;
        }
    }

    pub fn edit_conversion_destination(&mut self, path: String) {
        if let Some(flow) = &mut self.conversion
            && !flow.busy()
        {
            flow.destination = path;
        }
    }

    pub fn step_conversion_finding(&mut self, forward: bool) {
        if let Some(flow) = &mut self.conversion
            && let Some(review) = flow.review()
        {
            flow.finding_index = if forward {
                (flow.finding_index + 1).min(review.findings.len().saturating_sub(1))
            } else {
                flow.finding_index.saturating_sub(1)
            };
        }
    }

    pub fn confirm_conversion(&mut self) {
        let Some(flow) = self.conversion.as_ref().filter(|flow| flow.can_write()) else {
            return;
        };
        let Step::Review(review) = &flow.step else {
            return;
        };
        if flow.direction == Direction::Import && !self.can_replace() {
            if let Some(flow) = &mut self.conversion {
                flow.notice = Some(
                    "Return to Writer and save your changes before importing another project."
                        .into(),
                );
            }
            return;
        }
        if let Some(approval) = review.approval() {
            let output = Path::new(flow.destination.trim()).to_owned();
            self.start_conversion(Activity::Write, Operation::Write { output, approval });
        }
    }

    pub fn cancel_conversion(&mut self) {
        let Some(flow) = &mut self.conversion else {
            return;
        };
        match &mut flow.pending {
            None => self.conversion = None,
            Some((_, cancel)) => {
                if let Some(cancel) = cancel.take() {
                    let _ = cancel.send(());
                }
            }
        }
    }

    pub fn open_imported_project(&mut self) {
        let Some(flow) = &self.conversion else { return };
        let Step::Complete { path, .. } = &flow.step else {
            return;
        };
        if flow.direction != Direction::Import {
            return;
        }
        let path = path.clone();
        let options = LaunchOptions {
            intent: Startup::Writer {
                project: Some(path.clone()),
                route: None,
            },
            document: None,
            editor: None,
        };
        let sheet = self.conversion.take();
        if let Err(error) = self.start_open(options, None, None) {
            self.conversion = sheet;
            if let Some(flow) = &mut self.conversion {
                flow.notice = Some(error);
            }
        } else {
            self.creating = false;
            self.path = path.display().to_string();
            self.native_path = Some(path);
        }
    }

    fn start_conversion(&mut self, activity: Activity, operation: Operation) {
        let Some(flow) = self.conversion.as_ref().filter(|flow| !flow.busy()) else {
            return;
        };
        let Some(path) = flow.source.clone() else {
            return;
        };
        let format = match &operation {
            Operation::Preview(format) => *format,
            Operation::Write { approval, .. } => Some(approval.format()),
        };
        let mapping = (flow.direction == Direction::Import
            && format.is_some_and(Format::accepts_mapping)
            && !flow.mapping.trim().is_empty())
        .then(|| PathBuf::from(flow.mapping.trim()));
        let (cancel, receiver) = oneshot::channel();
        let result = self.send(Job::Convert(crate::conversion::Job {
            source: Source {
                cli: flow.cli.clone(),
                direction: flow.direction,
                path,
                mapping,
            },
            operation,
            cancel: receiver,
        }));
        if let Some(flow) = &mut self.conversion {
            match result {
                Ok(()) => {
                    flow.notice = None;
                    flow.pending = Some((activity, Some(cancel)));
                }
                Err(error) => flow.notice = Some(error),
            }
        }
    }

    pub(super) fn accept_conversion(&mut self, result: Result<Finished, String>) {
        let Some(flow) = &mut self.conversion else {
            return;
        };
        let Some((activity, _)) = flow.pending.take() else {
            return;
        };
        match result {
            Ok(Finished::Review(review)) if matches!(activity, Activity::Detect) => {
                flow.step = Step::Confirm(review.format);
            }
            Ok(Finished::Review(review)) => {
                flow.step = Step::Review(Box::new(review));
                flow.finding_index = 0;
            }
            Ok(Finished::Changed(review)) => {
                flow.step = Step::Review(Box::new(review));
                flow.finding_index = 0;
                flow.notice = Some("The report changed. Review it again before confirming.".into());
            }
            Ok(Finished::Written(path)) => {
                if let Step::Review(review) = std::mem::replace(&mut flow.step, Step::Choose) {
                    flow.step = Step::Complete { path, review };
                }
            }
            Ok(Finished::Cancelled) => flow.notice = Some("Conversion cancelled.".into()),
            Err(error) => flow.notice = Some(error),
        }
    }
}
