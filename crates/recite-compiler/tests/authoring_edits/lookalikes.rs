//! Names that look like a known one: the help says what differs, and the fix replaces the name.

use recite_core::schema::{ProjectSchema, load_schema_source_str};

use super::*;

const SCHEMA: &str = r#"
schema_version = 1
[producer]
id = "tests"
[inputs]
name = { type = "string" }
coins = { type = "int" }
[speakers.anna]
[types.tone]
kind = "enum"
values = ["calm", "wary"]
[metadata.tone]
targets = ["line"]
type = "enum:tone"
[conditions.mood]
returns = "enum:tone"
[conditions.open]
params = [{ name = "tone", type = "enum:tone" }]
[markup.slow]
requires_closing = true
translatable = true
[effects.play]
modes = ["immediate"]
params = [{ name = "tone", type = "enum:tone" }]
"#;

fn schema() -> ProjectSchema {
    let report = load_schema_source_str("schema.toml", SCHEMA);
    assert_eq!(report.diagnostics, []);
    report.source.expect("loads").schema().clone()
}

/// The help of the first problem in `source`, and the source once its fix is applied.
fn help(schema: ProjectSchema, source: &str) -> (String, String, String) {
    let mut kernel = AuthoringKernel::with_schema(schema).expect("schema accepted");
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key("main.recite"), source)],
            [],
        ))
        .expect("source accepted");
    let snapshot = kernel.snapshot();
    let diagnostic = snapshot.diagnostics().iter().next().expect("a diagnostic");
    let help = diagnostic.help_presentation.as_ref().expect("help");
    let characters =
        ["character", "expected"]
            .iter()
            .filter_map(|name| match help.arguments().get(*name)? {
                recite_core::DiagnosticArgumentValue::String(text) => Some(text.as_str()),
                _ => None,
            });
    let characters = characters.collect::<Vec<_>>().join(" / ");
    let plan = snapshot
        .plan_apply_suggestion_in_range(
            &key("main.recite"),
            SourceRange::point(diagnostic.span.start),
        )
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    let fixed = apply_plan(&plan, &saved_sources(&[("main.recite", source)]))
        .remove(&key("main.recite"))
        .expect("the file changes");
    (help.id().as_str().to_owned(), characters, fixed)
}

fn scene(before: &str, header: &str, text: &str, target: &str) -> String {
    format!(
        ":: start default\n{before}\n> {header}@greeting\n  {text}\n-> {target}\n:: gate\n-> END\n"
    )
}

#[test]
fn every_kind_of_name_says_which_character_differs() {
    let match_tone = |variant: &str| {
        format!(":match mood()\n  :case {variant}\n    -> END\n  :case _\n    -> END\n")
    };
    // Each has the Cyrillic `а` or `о` in place of the Latin one.
    for (source, wrong, right) in [
        (scene("", "", "Hi.", "g\u{430}te"), "g\u{430}te", "gate"),
        (
            scene("", "speaker=\u{430}nna ", "Hi.", "END"),
            "\u{430}nna",
            "anna",
        ),
        (
            scene("", "t\u{43e}ne=calm ", "Hi.", "END"),
            "t\u{43e}ne",
            "tone",
        ),
        (
            scene("", "tone=c\u{430}lm ", "Hi.", "END"),
            "c\u{430}lm",
            "calm",
        ),
        (
            scene("", "", "Oh, \u{430}! {n\u{430}me}.", "END"),
            "n\u{430}me",
            "name",
        ),
        (
            scene("! immediate pl\u{430}y(calm)", "", "Hi.", "END"),
            "pl\u{430}y",
            "play",
        ),
        (
            scene("! immediate play(c\u{430}lm)", "", "Hi.", "END"),
            "c\u{430}lm",
            "calm",
        ),
        (
            scene("! immediate play(t\u{43e}ne=calm)", "", "Hi.", "END"),
            "t\u{43e}ne",
            "tone",
        ),
        (
            scene(&match_tone("c\u{430}lm"), "", "Hi.", "END"),
            "c\u{430}lm",
            "calm",
        ),
        (
            scene(":if \u{43e}pen(calm)\n  -> END", "", "Hi.", "END"),
            "\u{43e}pen",
            "open",
        ),
        (
            scene("", "plural=c\u{43e}ins ", "One.\n  | Many.", "END"),
            "c\u{43e}ins",
            "coins",
        ),
        (
            scene("", "", "Oh, [sl\u{43e}w] wait.", "END"),
            "sl\u{43e}w",
            "slow",
        ),
    ] {
        let (id, characters, fixed) = help(schema(), &source);
        assert_eq!(
            id, "diagnostic-lookalike-character-help-suggestion",
            "{source}"
        );
        let letters = if wrong.contains('\u{430}') {
            "`\u{430}` (U+0430) / `a` (U+0061)"
        } else {
            "`\u{43e}` (U+043E) / `o` (U+006F)"
        };
        assert_eq!(characters, letters, "{source}");
        assert_eq!(fixed, source.replace(wrong, right));
    }
}

#[test]
fn an_invisible_character_is_named() {
    let joined = "می\u{200c}خواهم";
    let apart = "میخواهم";
    let scene =
        |block: &str, target: &str| format!(":: start default\n-> {target}\n:: {block}\n-> END\n");
    for (block, target, id, character) in [
        ("shop", "sh\u{200b}op", "extra", "U+200B"),
        (apart, joined, "extra", "U+200C"),
        (joined, apart, "missing", "U+200C"),
        ("café", "cafe\u{301}", "stored", ""),
    ] {
        let (found, characters, fixed) = help(schema(), &scene(block, target));
        assert_eq!(found, format!("diagnostic-lookalike-{id}-help-suggestion"));
        assert_eq!(characters, character);
        assert_eq!(fixed, scene(block, block));
    }
}
