//! Reading a fixture's choices and checking them against the dialogue.

use std::collections::BTreeSet;

use recite_compiler::authoring::{
    AuthoringKernel, AuthoringRequest, CancellationToken, FixtureSource, SavedDocument,
    SnapshotGeneration,
};
use recite_core::project::{ProjectManifest, ProjectScene};
use recite_core::{Diagnostic, DiagnosticArgumentValue, DocumentKey};

const HARBOUR: &str = "\
:: harbour default speaker=mate
> @ask
  Where to?
  ? @mill
    The mill.
    -> mill
:if late(tide)
  -> docks.recite::docks

:: mill
? @back
  Back again.
  -> harbour
";

const DOCKS: &str = "\
:: docks speaker=mate
> @asleep
  Everyone's asleep.
? @wake
  Wake them.
  -> END

:: cellar speaker=mate
> @dark
  It's dark.
  ? @light
    Light a match.
    -> END
";

const MANIFEST: &str = "\
[[scenes]]
id = \"arrival\"
asset = \"build/harbour.recitec\"
block = \"harbour\"
participants = [\"mate\"]

[[scenes]]
id = \"below\"
asset = \"build/harbour.recitec\"
block = \"cellar\"
participants = [\"mate\"]
";

fn kernel(documents: &[(&str, &str)]) -> AuthoringKernel {
    let mut kernel = AuthoringKernel::new();
    let saved = documents.iter().map(|(key, text)| {
        SavedDocument::new(DocumentKey::new(*key).expect("key"), (*text).to_owned())
    });
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            saved,
            [],
        ))
        .expect("dialogue");
    kernel
}

fn harbour() -> AuthoringKernel {
    kernel(&[("docks.recite", DOCKS), ("harbour.recite", HARBOUR)])
}

fn scenes() -> Vec<ProjectScene> {
    ProjectManifest::load_str("recite.project.toml", MANIFEST)
        .manifest
        .expect("manifest")
        .scenes
}

fn check(kernel: &AuthoringKernel, fixture: &str) -> Vec<Diagnostic> {
    let fixture = FixtureSource::read(fixture);
    let scenes = scenes();
    kernel
        .snapshot()
        .query(&CancellationToken::new())
        .fixture_checker()
        .map(|mut checker| checker.check("tests/a.toml", &fixture, &scenes))
        .unwrap_or_default()
}

fn found(diagnostics: &[Diagnostic]) -> Vec<(&str, u32, u32, Option<u32>)> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code.as_str(),
                diagnostic.span.start.line(),
                diagnostic.span.start.column(),
                diagnostic.span.end.map(|end| end.column()),
            )
        })
        .collect()
}

#[test]
fn an_unknown_choice_is_reported_where_it_is_written() {
    let diagnostics = check(
        &harbour(),
        "[dialogue]\nscene = \"arrival\"\nchoices = [\n  \"mill\",\n  'bac',\n  \"ask\",\n]\n",
    );
    assert_eq!(
        found(&diagnostics),
        [
            ("RECITE_PROJECT009", 5, 4, Some(6)),
            ("RECITE_PROJECT009", 6, 4, Some(6)),
        ]
    );
    let suggested = diagnostics[0]
        .help_presentation
        .as_ref()
        .expect("a close choice ID");
    assert_eq!(
        suggested.id().as_str(),
        "diagnostic-project-009-help-suggestion"
    );
    assert!(
        diagnostics[1].help_presentation.is_none(),
        "`ask` is a line, and no choice is close"
    );
}

#[test]
fn a_choice_its_scene_never_reaches_is_reported() {
    let reached = "choices = [\"mill\", \"back\", \"wake\"]\n";
    let arrival = format!("[dialogue]\nscene = \"arrival\"\n{reached}");
    assert_eq!(check(&harbour(), &arrival), []);

    let below = check(
        &harbour(),
        "[dialogue]\nscene = \"below\"\nchoices = [\"light\", \"wake\"]\n",
    );
    assert_eq!(found(&below), [("RECITE_PROJECT010", 3, 22, Some(25))]);
    assert_eq!(below[0].related_presentations[0].span.file, "docks.recite");

    let unnamed = check(&harbour(), "[dialogue]\nchoices = [\"light\", \"wake\"]\n");
    assert_eq!(unnamed, [], "either scene could be meant");
}

#[test]
fn choices_keyed_by_prompt_are_checked_too() {
    let diagnostics = check(
        &harbour(),
        "[choices]\nharbour = [\"mill\", 2]\nmill = \"bakk\"\n",
    );
    assert_eq!(found(&diagnostics), [("RECITE_PROJECT009", 3, 9, Some(12))]);
}

#[test]
fn nothing_is_reported_while_dialogue_does_not_parse() {
    let broken = kernel(&[
        ("docks.recite", DOCKS),
        (
            "harbour.recite",
            ":: harbour\n? requires=(late( @mill\n  Go.\n",
        ),
    ]);
    assert_eq!(check(&broken, "[dialogue]\nchoices = [\"mill\"]\n"), []);
}

#[test]
fn an_unfinished_string_still_reads() {
    for typed in [
        "choices = [\"mi",
        "choices = [\"mi\"",
        "choices = [\"back\", \"mi",
    ] {
        let fixture = FixtureSource::read(format!("[dialogue]\nscene = \"arrival\"\n{typed}\n"));
        let last = fixture.choices().last().expect(typed);
        assert_eq!(last.id, "mi", "{typed}");
        let start = u32::try_from(typed.rfind("mi").expect("typed")).expect("column") + 1;
        assert_eq!(
            (last.range.start().line(), last.range.start().column()),
            (3, start),
            "{typed}"
        );
        assert_eq!(last.range.end().column(), start + 2, "{typed}");
    }
}

#[test]
fn a_rename_changes_only_the_choice() {
    let fixture = FixtureSource::read(
        "# mill is the long way round\n[dialogue]\nscene = \"mill\"\nchoices = [\"mill\", 'back', \"mill\"]\n",
    );
    assert_eq!(
        fixture.renamed("mill", "river_mill").as_deref(),
        Some(
            "# mill is the long way round\n[dialogue]\nscene = \"mill\"\nchoices = [\"river_mill\", 'back', \"river_mill\"]\n"
        )
    );
    assert_eq!(fixture.renamed("ask", "asked"), None);
}

#[test]
fn a_choice_is_shown_with_the_line_it_answers() {
    let kernel = harbour();
    let control = CancellationToken::new();
    let query = kernel.snapshot().query(&control);
    let named = query.choices_named(&BTreeSet::from(["back", "mill", "wake"]));
    let shown = named
        .values()
        .map(|choice| {
            (
                choice.id.as_str(),
                choice.text.as_str(),
                choice.line.as_deref(),
                choice.block.as_str(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        shown,
        [
            ("back", "Back again.", None, "mill"),
            ("mill", "The mill.", Some("Where to?"), "harbour"),
            ("wake", "Wake them.", Some("Everyone's asleep."), "docks"),
        ]
    );
    let ids = |start| {
        query
            .choices_from(start)
            .into_iter()
            .map(|choice| choice.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(Some("harbour")), ["wake", "mill", "back"]);
    assert_eq!(ids(Some("cellar")), ["light"]);
    assert_eq!(ids(None), ["wake", "light", "mill", "back"]);
}

#[test]
fn a_scene_the_project_does_not_declare_is_reported() {
    let diagnostics = check(
        &harbour(),
        "[dialogue]\nscene = \"arrivl\"\nchoices = [\"light\"]\n",
    );
    assert_eq!(
        found(&diagnostics),
        [("RECITE_PROJECT012", 2, 10, Some(15))]
    );
    let help = diagnostics[0]
        .help_presentation
        .as_ref()
        .expect("a close scene ID");
    assert_eq!(help.id().as_str(), "diagnostic-project-012-help-suggestion");

    let broken = kernel(&[("harbour.recite", ":: harbour\n? requires=(late( @mill\n")]);
    let diagnostics = check(&broken, "[dialogue]\nscene = \"cellar\"\n");
    assert_eq!(found(&diagnostics), []);
}

#[test]
fn a_scene_or_choice_that_only_looks_right_says_which_character_differs() {
    // Each has the Cyrillic `а` or `і` in place of the Latin one.
    let diagnostics = check(
        &harbour(),
        "[dialogue]\nscene = \"\u{430}rrival\"\nchoices = [\"m\u{456}ll\"]\n",
    );
    let helps = diagnostics
        .iter()
        .map(|diagnostic| {
            let help = diagnostic.help_presentation.as_ref().expect("help");
            (
                diagnostic.code.as_str(),
                help.id().as_str(),
                help.arguments().get("suggestion").cloned(),
            )
        })
        .collect::<Vec<_>>();
    let lookalike = "diagnostic-lookalike-character-help-suggestion";
    let suggestion = |name: &str| Some(DiagnosticArgumentValue::String(name.to_owned()));
    assert_eq!(
        helps,
        [
            ("RECITE_PROJECT012", lookalike, suggestion("arrival")),
            ("RECITE_PROJECT009", lookalike, suggestion("mill")),
        ]
    );
}
