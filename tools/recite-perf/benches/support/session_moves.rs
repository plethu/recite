//! Moving waiting sessions onto a rebuilt project, one passage of which was edited.
use std::fmt::Write as _;

use recite_adapter::{LoadedDialogue, ReloadOutcome, ReloadRequest, SessionDriver, StartRequest};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SchemaFingerprint, SourceMapId};
use recite_core::{ChoiceId, LineId};
use recite_runtime::{DialogueEvent, EmptyDialogueContext, LocaleResolution, resume::ResumeLevel};

const SESSIONS: usize = 64;
const VISITS: usize = 32;

pub(super) struct Input {
    sessions: Vec<SessionDriver>,
    rebuilt: LoadedDialogue,
}

pub(super) type Moved = (
    Vec<SessionDriver>,
    LoadedDialogue,
    Vec<ReloadOutcome<Vec<DialogueEvent>>>,
);

/// A bark every session waits in, among `files` other files.
pub(super) fn prepare(files: usize) -> Input {
    let current = project(files, "Mind the step.");
    let again = ChoiceId::new("again").unwrap_or_else(|error| panic!("choice: {error}"));
    let sessions = (0..SESSIONS)
        .map(|_| {
            let mut driver = SessionDriver::new();
            must(driver.start(
                StartRequest::new(&current),
                &EmptyDialogueContext,
                LocaleResolution::new(),
            ));
            for _ in 0..VISITS {
                must(driver.select_choice(
                    again.clone(),
                    &EmptyDialogueContext,
                    LocaleResolution::new(),
                ));
            }
            driver
        })
        .collect();
    Input {
        sessions,
        rebuilt: project(files, "Watch your head."),
    }
}

fn project(files: usize, hail: &str) -> LoadedDialogue {
    let bark = format!(
        ":: bark default\n> @hail\n  {hail}\n? @again\n  Sorry?\n  -> bark\n? @bye\n  Bye.\n  -> END\n"
    );
    let mut inputs = vec![CompileInput::new("bark.recite", bark)];
    for file in 0..files {
        let mut source = String::new();
        for block in 0..4 {
            let _ = write!(
                source,
                ":: f{file}_b{block}\n> @f{file}_b{block}_line\n  Something else entirely.\n-> END\n"
            );
        }
        inputs.push(CompileInput::new(format!("other_{file}.recite"), source));
    }
    let report = must(compile_inputs(
        inputs,
        CompileOptions::new(
            must(CompilerVersion::new("benchmarks")),
            must(CompiledAssetId::new("barks.recitec")),
            must(SourceMapId::new("barks.recitec.map")),
            SchemaFingerprint::NoSchema,
        ),
    ));
    let asset = report
        .asset
        .unwrap_or_else(|| panic!("barks: {:?}", report.diagnostics));
    must(LoadedDialogue::from_bytes(&asset.messagepack))
}

pub(super) fn run(input: Input) -> Moved {
    let Input {
        mut sessions,
        rebuilt,
    } = input;
    let shown = [must(LineId::new("hail"))];
    let outcomes = sessions
        .iter_mut()
        .map(|session| {
            let mut request = ReloadRequest::new(&rebuilt);
            request.shown_lines = &shown;
            must(session.reload(request, &EmptyDialogueContext, LocaleResolution::new()))
        })
        .collect();
    (sessions, rebuilt, outcomes)
}

pub(super) fn validate((sessions, rebuilt, outcomes): Moved) {
    assert_eq!((sessions.len(), outcomes.len()), (SESSIONS, SESSIONS));
    for (session, outcome) in sessions.iter().zip(&outcomes) {
        let ReloadOutcome::Reloaded { report, output } = outcome else {
            panic!("expected a move, got {outcome:?}");
        };
        assert_eq!(report.level, ResumeLevel::TextEdited);
        assert!(matches!(
            &output[..],
            [DialogueEvent::Line(line), DialogueEvent::Prompt { choices, .. }]
                if line.text == "Watch your head." && choices.len() == 2
        ));
        assert_eq!(
            session
                .active_asset()
                .map(|asset| must(asset.content_identity())),
            Some(must(rebuilt.content_identity()))
        );
    }
}

fn must<T, E: std::fmt::Display>(value: Result<T, E>) -> T {
    value.unwrap_or_else(|error| panic!("session reload workload: {error}"))
}
