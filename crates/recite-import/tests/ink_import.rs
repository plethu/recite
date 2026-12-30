#![cfg(test)]
//! What an Ink story becomes.
use recite_core::schema::load_schema_manifest_str;
use recite_import::{
    ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily, VariableValue, import,
};

#[test]
fn a_story_becomes_blocks() {
    let report = read(concat!(
        "// At dusk.\nVAR gold = 0\n-> market\n",
        "=== market ===\n# place: harbour\n# speaker: mira\n",
        "Evening, {gold} \\{coins\\}. #id:hello #tone:dry\n",
        "* [Buy bread #tone:warm] \"Here.\" #speaker:mira\n  ~ give(\"bread\", 1)\n  -> market\n",
        "+ {gold > 3 and is_open(\"ship\")} Board[.] now -> ship.deck\n",
        "+ [Leave] -> END\n",
        "=== ship\n= deck\nThe deck.\n-> END\n",
    ));
    assert_eq!(
        report.files[0].source,
        include_str!("fixtures/ink/blocks.recite")
    );
    assert_eq!(report.default_block.as_deref(), Some("market"));
    assert_eq!(
        details(&report),
        [
            "Ink shows a line that ends in a `->` together with the line it goes to. Recite shows \
          them separately.",
            VISIBILITY_LOSS,
            VISIBILITY_LOSS,
        ]
    );
}

#[test]
fn a_condition_keeps_its_meaning() {
    for (ink, recite) in [
        ("met", "met()"),
        ("not met", "not met()"),
        ("not not met", "met()"),
        ("gold", "not gold_is(0)"),
        ("not gold", "gold_is(0)"),
        ("not gold > 3", ""),
        ("gold > ENOUGH", "gold_over(3)"),
        ("mood == \"calm\"", "mood_is(\"calm\")"),
        (
            "met && gold < 3 || is_open()",
            "(met() and gold_under(3)) or is_open()",
        ),
        ("start", "visited_start()"),
        ("not start.end", "not visited_start_end()"),
        ("start > 2", "visits_start_over(2)"),
    ] {
        let report = read(&format!(
            "VAR met = false\nVAR gold = 0\nVAR mood = \"\"\nCONST ENOUGH = 3\n-> start\n\
             === start\n{{{ink}: Hi.}}\n- (end) Bye.\n-> END\n"
        ));
        let source = &report.files[0].source;
        let expected = match recite {
            "" => format!("\n# TODO: {{{ink}: Hi.}}\n"),
            recite => format!("\n:if {recite}\n"),
        };
        assert!(source.contains(&expected), "{ink}\n{source}");
    }
}

#[test]
fn a_choice_that_cannot_come_up_again_needs_no_variable() {
    let once = read("=== a\n* [Go] -> b\n=== b\nHi.\n-> END\n");
    assert!(!once.files[0].source.contains("picked"), "{once:#?}");
    let again = read("=== a\n* [Go on] -> b\n* [Stop] -> END\n=== b\nHi.\n-> a\n");
    let source = &again.files[0].source;
    assert!(
        source.contains("? requires=(not picked_go_on())"),
        "{source}"
    );
    assert!(!source.contains("picked_stop"), "{source}");
}

#[test]
fn hidden_choices_report_visibility_loss_at_each_source_line() {
    let report = read(include_str!("fixtures/ink/visibility.ink"));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    let sources = report
        .items
        .iter()
        .map(|item| item.provenance.record_key.as_str())
        .collect::<Vec<_>>();
    assert_eq!(sources, ["4", "5"], "{report:#?}");
    assert_eq!(details(&report), [VISIBILITY_LOSS; 2]);
}

#[test]
fn a_whole_prompt_can_disappear_in_favour_of_an_ink_fallback() {
    let report = read(concat!(
        "VAR met = false\n",
        "+ {met} [Ask] -> END\n",
        "+ {met} [Apologise] -> END\n",
        "+ -> END\n",
    ));
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    let source = &report.files[0].source;
    assert!(source.contains(":if met()"), "{source}");
    assert!(!source.contains("requires="), "{source}");
}

const VISIBILITY_LOSS: &str = "Ink hides this choice when it is unavailable. Recite shows its text as a locked option. \
     To hide it, use `:if` to show a prompt that omits this choice.";

/// A name for what the import remembers can already be one of the story's own.
#[test]
fn a_variable_that_is_added_has_a_name_of_its_own() {
    let report = read(concat!(
        "VAR visited_a = 0\n=== a\n{a: Again.}\n{visited_a > 1: One.}\n",
        "* [Go] Go.\n* [Go] Went.\n- -> a\n",
    ));
    let source = &report.files[0].source;
    for name in [
        "visited_a_2()",
        "visited_a_over(1)",
        "picked_go()",
        "picked_go_2()",
    ] {
        assert!(source.contains(name), "{name}\n{source}");
    }
}

#[test]
fn a_story_can_be_in_several_files() {
    let report = files(&[
        (
            "quay.ink",
            "VAR met = false\n=== quay\n{met: Ada.}\n-> END\n",
        ),
        (
            "main.ink",
            "INCLUDE ./quay.ink\nHello.\n~ met = true\n-> quay\n",
        ),
    ]);
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(report.default_block.as_deref(), Some("start"));
    let source = &report.files[1].source;
    assert!(source.ends_with("-> src/quay.recite::quay\n"), "{source}");
}

#[test]
fn a_tag_that_belongs_to_nothing_is_reported() {
    let report = read("# author: Ada\n-> a\n=== a\nHi.\n-> END\n# dry\n");
    assert_eq!(
        details(&report),
        [
            "Recite has no tags for a whole story. If you use `author`, store it in your game.",
            "Recite leaves out `#dry`. Put it at the end of a line to keep it.",
        ]
    );
}

#[test]
fn a_file_that_is_missing_is_reported() {
    let report = files(&[(
        "main.ink",
        "INCLUDE quay.ink\n-> hello\n=== hello\nHello.\n-> END\n",
    )]);
    assert_eq!(
        details(&report),
        ["Recite can't find `quay.ink`. Add the file, then import the story again."]
    );
}

#[test]
fn the_schema_has_what_the_import_adds() {
    let report = read("-> a\n=== a\n{a > 1: Again.}\n* [Go] -> a\n+ [Stop] -> END\n");
    let schema = load_schema_manifest_str("schema.json", report.schema.as_deref().expect("schema"));
    let (schema, _) = schema.into_result().expect("schema");
    assert_eq!(
        schema.conditions.keys().collect::<Vec<_>>(),
        ["picked_go", "visits_a_over"]
    );
    assert_eq!(
        schema.effects.keys().collect::<Vec<_>>(),
        ["change_visits_a", "set_picked_go"]
    );
    let starts = report.variables.iter();
    let starts = starts.map(|variable| (&*variable.name, variable.starting_value.clone()));
    assert_eq!(
        starts.collect::<Vec<_>>(),
        [
            ("picked_go", VariableValue::Boolean(false)),
            ("visits_a", VariableValue::Integer(0)),
        ]
    );
}

#[test]
fn markup_is_kept_when_the_schema_has_it() {
    let source = "=== a\n[b]Hi[/b] [sic].\n-> END\n";
    let (schema, _) = load_schema_manifest_str(
        "schema.json",
        r#"{ "schema_version": 1, "markup": { "sic": { "requires_closing": false, "translatable": false } } }"#,
    )
    .into_result()
    .expect("schema");
    let inputs = [ImportFile::new("a.ink", "a.recite", source)];
    let mut request = ImportRequest::new(SourceFamily::Ink, &inputs);
    for (schema, expected) in [
        (None, "\n  [b]Hi[/b] \\[sic\\].\n"),
        (Some(&schema), "\n  \\[b\\]Hi\\[/b\\] [sic].\n"),
    ] {
        request.schema = schema;
        let report = import(&request).expect("import");
        let source = &report.files[0].source;
        assert!(source.contains(expected), "{source}");
    }
}

fn read(source: &str) -> ImportReport {
    files(&[("story.ink", source)])
}

fn files(files: &[(&str, &str)]) -> ImportReport {
    let paths = files.iter();
    let paths = paths.map(|(name, _)| format!("src/{}", name.replace(".ink", ".recite")));
    let paths = paths.collect::<Vec<_>>();
    let files = files.iter().zip(&paths);
    let files = files.map(|((name, source), path)| ImportFile::new(name, path, source));
    let files = files.collect::<Vec<_>>();
    import(&ImportRequest::new(SourceFamily::Ink, &files)).expect("import")
}

fn details(report: &ImportReport) -> Vec<&str> {
    let items = report.items.iter();
    items
        .filter_map(|item| item.diagnostic.compatibility_message())
        .collect()
}

/// Whichever branch plays, its first line has the tags above the braces.
#[test]
fn tags_above_braces_go_in_each_branch() {
    let report = read(
        "VAR met = false\n=== a\nLoud.\n# tone: dry\n{met:\nHi.\n- else:\nHo.\n}\n{met: Hey # tone: warm|Bye}\n-> END\n",
    );
    let source = &report.files[0].source;
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(source.matches("tone=dry").count(), 2, "{source}");
    assert_eq!(source.matches("tone=warm").count(), 1, "{source}");
}

#[test]
fn an_included_file_says_where_its_first_lines_play() {
    let files = [
        ImportFile::new("main.ink", "src/main.recite", "INCLUDE part.ink\n-> k\n"),
        ImportFile::new(
            "part.ink",
            "src/part.recite",
            "VAR met = false\nHello.\n=== k\nHi.\n-> END\n",
        ),
    ];
    let report = import(&ImportRequest::new(SourceFamily::Ink, &files)).expect("import");
    let expected = "Ink plays this where the file is included. In Recite, jump to `start` there.";
    assert!(details(&report).contains(&expected), "{report:#?}");
}

#[test]
fn an_ink_fallback_guarantees_the_common_part_of_the_choice_conditions() {
    let report = read(concat!(
        "VAR met = false\n",
        "VAR ready = false\n",
        "+ {met} [Ask] -> END\n",
        "+ {met && ready} [Continue] -> END\n",
        "+ -> END\n",
    ));
    assert_eq!(details(&report), [VISIBILITY_LOSS]);
    assert_eq!(report.items[0].provenance.record_key, "4");
}
