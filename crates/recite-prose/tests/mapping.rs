#![cfg(test)]

//! Range mapping and settings, using a scripted engine so the expectations
//! do not depend on the bundled checker's rules.

use std::ops::Range;
use std::path::Path;

use recite_core::project::ProjectProse;
use recite_core::schema::{MarkupDefinition, ProjectSchema};
use recite_parser::{ProseText, prose_regions};
use recite_prose::{
    EngineFinding, ProseChecker, ProseEngine, ProseFindingKind, ProseLanguage, ProseSettings,
    ProseSetupError, dictionary_addition,
};

/// Flags every occurrence of each needle in the checked text.
struct Scripted(Vec<&'static str>);

impl ProseEngine for Scripted {
    fn check(&mut self, text: &ProseText) -> Vec<EngineFinding> {
        let mut findings = Vec::new();
        for needle in &self.0 {
            for (start, _) in text.as_str().match_indices(needle) {
                let range = start..start + needle.len();
                findings.push(finding(range));
            }
        }
        findings
    }
}

fn finding(range: Range<usize>) -> EngineFinding {
    EngineFinding {
        kind: ProseFindingKind::Grammar,
        rule: "Scripted".to_owned(),
        message: "scripted".to_owned(),
        range: range.clone(),
        suggestions: vec![(range, "X".to_owned())],
    }
}

fn check(source: &str, needles: Vec<&'static str>) -> Vec<(String, usize)> {
    let mut checker =
        ProseChecker::with_engine(ProseSettings::default(), Box::new(Scripted(needles)));
    checker
        .check("test.recite", source)
        .into_iter()
        .map(|finding| (finding.text, finding.fixes.len()))
        .collect()
}

#[test]
fn findings_inside_one_prose_piece_get_exact_fixes() {
    let source = ":: s default\n> @a1\n  Unicode 🙂 naïve wörd here.\n";
    assert_eq!(check(source, vec!["wörd"]), [("wörd".to_owned(), 1)]);
}

#[test]
fn findings_across_line_breaks_or_markup_are_reported_without_fixes() {
    let source = ":: s default\n> @a1\n  the end of\n  the line [b]bold[/b] text\n";
    let findings = check(source, vec!["of\nthe", "line bold"]);
    assert_eq!(
        findings,
        [("of\n  the".to_owned(), 0), ("line [b]bold".to_owned(), 0)]
    );
}

#[test]
fn findings_on_placeholders_are_dropped() {
    let source = ":: s default\n> bind=(n:string=$n) @a1\n  Take a {n} home.\n";
    assert_eq!(check(source, vec!["a {n}", "{n}"]), []);
    assert_eq!(check(source, vec!["home"]), [("home".to_owned(), 1)]);
}

fn prose(edit: impl FnOnce(&mut ProjectProse)) -> ProjectProse {
    let mut settings = ProjectProse::default();
    edit(&mut settings);
    settings
}

#[test]
fn ignored_owners_and_opt_in_metadata_are_respected() {
    let source = ":: s default\n> speaker=gob caption=\"bad\" @a1\n  bad\n? @c1\n  bad\n";
    let settings = |prose: ProjectProse| {
        ProseSettings::from_project(std::path::Path::new("/project"), &prose, None)
            .expect("settings")
    };
    let run = |settings: ProseSettings| {
        ProseChecker::with_engine(settings, Box::new(Scripted(vec!["bad"])))
            .check("t.recite", source)
            .len()
    };
    assert_eq!(run(settings(ProjectProse::default())), 2);
    assert_eq!(
        run(settings(prose(
            |settings| settings.metadata_keys = vec!["caption".to_owned()]
        ))),
        3
    );
    assert_eq!(
        run(settings(prose(
            |settings| settings.ignore_speakers = vec!["gob".to_owned()]
        ))),
        1
    );
    assert_eq!(
        run(settings(prose(|settings| {
            settings.ignore_ids = vec!["c*".to_owned()];
            settings.ignore_rules = vec![];
        }))),
        1
    );
    assert_eq!(
        run(settings(prose(
            |settings| settings.ignore_rules = vec!["Scripted".to_owned()]
        ))),
        0
    );
}

#[test]
fn settings_validate_language_and_dictionary_paths() {
    let root = std::path::Path::new("/project");
    let resolve = |prose: ProjectProse| ProseSettings::from_project(root, &prose, None);
    assert_eq!(
        resolve(prose(
            |settings| settings.language = Some("EN-gb".to_owned())
        ))
        .map(|settings| settings.language()),
        Ok(ProseLanguage::EnglishGb)
    );
    assert_eq!(
        resolve(prose(
            |settings| settings.language = Some("fr-FR".to_owned())
        )),
        Err(ProseSetupError::UnsupportedLanguage("fr-FR".to_owned()))
    );
    for path in ["../words.txt", "/etc/words", ""] {
        assert!(
            matches!(
                resolve(prose(
                    |settings| settings.dictionaries = vec![path.to_owned()]
                )),
                Err(ProseSetupError::Dictionary { .. })
            ),
            "{path:?} must be rejected"
        );
    }
    let settings = resolve(prose(|settings| {
        settings.dictionaries = vec!["names.txt".to_owned(), "lore/terms.txt".to_owned()]
    }))
    .expect("settings");
    assert_eq!(
        settings.dictionary_for_additions(),
        Some(root.join("names.txt").as_path())
    );
    let diagnostic =
        ProseSetupError::UnsupportedLanguage("fr-FR".to_owned()).diagnostic("recite.project.toml");
    assert_eq!(diagnostic.code.as_str(), "RECITE_PROSE101");
}

#[test]
fn dictionary_additions_append_one_line() {
    let edit = dictionary_addition(None, "Vexmoor").expect("edit");
    assert_eq!((edit.range, edit.replacement.as_str()), (0..0, "Vexmoor\n"));
    let edit = dictionary_addition(Some("# names\nRhea"), "Zoë").expect("edit");
    assert_eq!((edit.range, edit.replacement.as_str()), (12..12, "\nZoë\n"));
    assert!(dictionary_addition(Some("Rhea\n"), "Rhea").is_none());
    assert!(dictionary_addition(Some(""), "two\nlines").is_none());
    assert!(dictionary_addition(Some(""), "# comment").is_none());
}

#[test]
fn tags_and_escaped_brackets_are_not_checked_as_words() {
    let mut schema = ProjectSchema::empty_v1();
    schema
        .markup
        .insert("強調".to_owned(), MarkupDefinition::new(true, true));
    let settings =
        ProseSettings::from_project(Path::new("."), &ProjectProse::default(), Some(&schema))
            .expect("settings");
    let source = ":: s default\n> @a1\n  [強調]Wait[/強調], \\[注] here.\n";
    let region = &prose_regions(source)[0];
    assert_eq!(
        region.text_with_tags(source, settings.tags()).as_str(),
        "Wait, [注] here."
    );
    assert_eq!(
        region.text(source).as_str(),
        "[強調]Wait[/強調], [注] here."
    );

    let source = ":: s default\n> @a1\n  [link to=a\\]b]Here[/link]\n";
    let region = &prose_regions(source)[0];
    assert_eq!(region.text(source).as_str(), "Here");
}
