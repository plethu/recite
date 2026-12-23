//! Names that can't be used as written, and the fixes offered for them.

use super::*;

fn kernel(source: &str) -> AuthoringKernel {
    let mut kernel = AuthoringKernel::new();
    kernel
        .apply(AuthoringRequest::new(
            SnapshotGeneration::initial(),
            [SavedDocument::new(key("main.recite"), source)],
            [],
        ))
        .expect("source accepted");
    kernel
}

/// The presentation of the only diagnostic, the text it points at, and the source once its fix is
/// applied.
fn problem(source: &str) -> (String, String, Option<String>) {
    let kernel = kernel(source);
    let snapshot = kernel.snapshot();
    assert_eq!(snapshot.diagnostics().iter().count(), 1, "{source}");
    let diagnostic = snapshot.diagnostics().iter().next().expect("a diagnostic");
    let presentation = diagnostic.presentation.as_ref().expect("a presentation");
    let (start, end) = (diagnostic.span.start, diagnostic.span.end.expect("an end"));
    let line = source
        .lines()
        .nth(start.line() as usize - 1)
        .expect("the line");
    let pointed = line
        .chars()
        .skip(start.column() as usize - 1)
        .take((end.column() - start.column()) as usize + 1)
        .collect();
    let fixed = snapshot
        .plan_apply_suggestion_in_range(&key("main.recite"), SourceRange::point(start))
        .ok()
        .and_then(|plan| {
            apply_plan(&plan, &saved_sources(&[("main.recite", source)]))
                .remove(&key("main.recite"))
        });
    (presentation.id().as_str().to_owned(), pointed, fixed)
}

fn scene(before: &str, after: &str) -> String {
    format!(":: start default\n{before}\n> {after}@greeting\n  Hello.\n-> END\n")
}

#[test]
fn a_name_that_may_not_match_is_replaced_by_its_standard_form() {
    let split = "cle\u{301}";
    for source in [
        scene(&format!("! immediate donner({split})"), ""),
        scene(&format!("! immediate {split}()"), ""),
        scene(&format!("! immediate donner(cadeau={split})"), ""),
        scene("", &format!("ton={split} ")),
        scene("", &format!("tons=[doux,{split}] ")),
    ] {
        let (id, pointed, fixed) = problem(&source);
        assert_eq!(id, "diagnostic-parse-022-not-normalized");
        assert_eq!(pointed, split, "{source}");
        assert_eq!(fixed, Some(source.replace(split, "clé")));
    }
}

#[test]
fn a_full_width_character_is_replaced_by_its_ascii_form() {
    for (source, pointed, fixed) in [
        (
            scene("! immediate 渡す（)", ""),
            "（",
            scene("! immediate 渡す()", ""),
        ),
        (
            scene("! immediate 渡す(鍵１)", ""),
            "１",
            scene("! immediate 渡す(鍵1)", ""),
        ),
        (scene("", "口調=ｃalm "), "ｃ", scene("", "口調=calm ")),
    ] {
        assert_eq!(
            problem(&source),
            (
                "diagnostic-parse-022-full-width".to_owned(),
                pointed.to_owned(),
                Some(fixed)
            )
        );
    }
}

#[test]
fn a_character_no_name_can_have_is_pointed_at() {
    for (source, id, pointed) in [
        (
            scene("", "tone=calm\u{200b}ly "),
            "diagnostic-parse-022",
            "\u{200b}",
        ),
        (scene("", "tone=🦊 "), "diagnostic-parse-022", "🦊"),
        (
            scene("! immediate give(🦊)", ""),
            "diagnostic-parse-012-unexpected-character",
            "🦊",
        ),
        (scene("", "tone=a:b "), "diagnostic-parse-008", "a:b"),
    ] {
        assert_eq!(problem(&source), (id.to_owned(), pointed.to_owned(), None));
    }
}

#[test]
fn an_invalid_placeholder_name_is_replaced_without_touching_the_text_around_it() {
    let lines = |name: &str| {
        format!(
            ":: start default\n> @greeting\n  {{gold}} left.\n\n  Crème for {{{name}}}, please.\n-> END\n"
        )
    };
    let plural = |name: &str| {
        format!(
            ":: start default\n> plural=gold @greeting\n  One coin.\n  | Des pièces : {{{name}}}.\n-> END\n"
        )
    };
    for (name, fixed) in [("Name", "name"), ("cle\u{301}", "clé"), ("鍵１", "鍵1")] {
        for (source, fixed) in [(lines(name), lines(fixed)), (plural(name), plural(fixed))] {
            assert_eq!(
                problem(&source),
                (
                    "diagnostic-validate-045-invalid-name".to_owned(),
                    name.to_owned(),
                    Some(fixed)
                )
            );
        }
    }
    let (_, pointed, fixed) = problem(&lines("🦊"));
    assert_eq!((pointed.as_str(), fixed), ("🦊", None));
}

#[test]
fn an_unmatched_brace_is_pointed_at() {
    for (text, id, pointed) in [
        ("Ça va }?", "diagnostic-validate-045-unescaped", "}"),
        ("Ça va {name", "diagnostic-validate-045-unterminated", "{"),
    ] {
        let source = format!(":: start default\n> @greeting\n  First.\n  {text}\n-> END\n");
        assert_eq!(problem(&source), (id.to_owned(), pointed.to_owned(), None));
    }
}
