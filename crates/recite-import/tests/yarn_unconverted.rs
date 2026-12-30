#![cfg(test)]
//! What's left of a Yarn Spinner script when Recite can't convert all of it.

use recite_import::{ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily};
use recite_import::{MigrationFindingKind, MigrationRemedy};
use recite_import::{import, unconverted_text};

#[test]
fn a_passage_that_cannot_be_converted_is_left_as_a_comment() {
    for (yarn, reason) in [
        (
            "<<if visited(\"Start\")>>\nAgain.\n<<endif>>",
            "Recite has no `visited`",
        ),
        (
            "-> Go. <<if tide() == \"low\">>",
            "can't compare what `tide` returns",
        ),
        (
            "<<once>>\nHi.\n<<endonce>>",
            "whether these lines have played",
        ),
        ("<<detour Aside>>", "at the end of the detour"),
        ("<<jump {$place}>>", "a jump to each node"),
        ("=> Hi.\n=> Hello.", "no line groups"),
        ("{$gold + 1} coins.", "only show a variable"),
        ("<<give {$item}>>", "can't use `$item`"),
        ("<<give {\"two words\"}>>", "Put quotes around"),
        ("-> Go. <<if a()>> <<if b()>>", "only have one condition"),
        ("Hi {$name", "has no `}`"),
        ("[plural value={$x} one=\"a\" other=\"b\"]", "no `/`"),
        ("[wave a=\"\\{x\\}\"]x[/wave]", "in a tag"),
        ("[wave a=\"b]c\"]x[/wave]", "in a tag"),
        (
            "{$count} [plural value={$n} one=\"a\" other=\"b\"/]",
            "can't show `$count`",
        ),
        (
            "{$playerName} {$player_name}",
            "would both be `player_name`",
        ),
        ("<<jump Nowhere>>", "No node is called `Nowhere`"),
        ("One. #line:a\nTwo. #line:a", "Another line has `#line:a`"),
        ("[select value={$x} a=\"b\"/]", "a line for each case"),
        ("[plural value={$x} one=\"a\"/]", "no `other`"),
        ("Hi. #shadow:abc", "`#shadow:`"),
        ("\\# Hi.", "can't start with `#`"),
    ] {
        let report = node(&format!("Loud.\n{yarn}\nBye."));
        assert_reason(&report, yarn, reason);
        let source = &report.files[0].source;
        assert!(source.contains("\n  Loud.\n"), "{yarn}\n{source}");
        assert!(source.contains("\n# TODO: "), "{yarn}\n{source}");
    }
}

#[test]
fn a_node_with_no_way_to_tell_what_is_in_it_is_left_whole() {
    for (yarn, reason) in [
        ("<<if has_key()>>\nHi.", "has no `<<endif>>`"),
        ("Hi.\n<<endif>>", "No `<<if>>` is open"),
        (
            "<<if a()>>\nHi.\n<<else if b()>>\nHo.\n<<endif>>",
            "<<elseif",
        ),
        ("<<once>>\nHi.", "has no `<<endonce>>`"),
        ("Hi.\n<<endonce>>", "No `<<once>>` is open"),
        ("<<if a() b", "has no `>>`"),
        (
            "-> A\n    <<if calm()>>\n        a\n\n        b\n    <<endif>>",
            "take out any blank lines",
        ),
    ] {
        let report = node(&format!("Loud.\n{yarn}\nBye."));
        assert_reason(&report, yarn, reason);
        let source = &report.files[0].source;
        assert!(
            source.starts_with(":: Start default\n# TODO: Loud.\n#       "),
            "{yarn}\n{source}"
        );
        assert!(
            source.ends_with("\n#       Bye.\n-> END\n"),
            "{yarn}\n{source}"
        );
    }
}

#[test]
fn what_is_left_stays_where_it_was() {
    let report = read(include_str!("../../../fixtures/import/unsupported.yarn"));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    insta::assert_snapshot!(report.files[0].source);
}

/// Yarn Spinner doesn't always play the lines of a node with a `when:`.
#[test]
fn a_node_with_a_condition_waits_for_the_author_to_jump_to_it() {
    let report = read(concat!(
        "title: Start\n---\n<<jump Nadia>>\n===\n",
        "title: Nadia\nwhen: $met\n---\nYou again.\n===\n",
        "title: Nadia\nwhen: always\n---\nHello.\n===\n",
        "title: Rain\nwhen: always\n---\nWet.\n===\n",
        "title: Sun\nwhen: once\n---\n<<if calm()>>\n===\n",
    ));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    let source = &report.files[0].source;
    for expected in [
        ":: Start default\n-> Nadia\n",
        ":: Nadia\n# TODO: when: $met\n# -> Nadia_2\n# TODO: when: always\n# -> Nadia_3\n-> END\n",
        ":: Rain\n> @",
        ":: Sun\n# TODO: when: once\n# -> Sun_2\n-> END\n",
        ":: Sun_2\n# TODO: <<if calm()>>\n-> END\n",
    ] {
        assert!(source.contains(expected), "{expected}\n{source}");
    }
}

#[test]
fn an_option_that_is_left_says_where_it_goes_next() {
    let report = node("-> A <<if visited(\"X\")>>\n    Hi.\n-> B\nBye.");
    assert!(
        body(&report)
            .starts_with("# TODO: -> A <<if visited(\"X\")>>\n#           Hi.\n# -> Start_2\n? @"),
        "{report:#?}"
    );
}

/// Yarn Spinner goes on to `Bye.` when no option is available.
#[test]
fn what_follows_options_that_can_all_be_unavailable_is_kept() {
    let report = node("-> A <<if calm()>>\n    <<stop>>\nBye.");
    assert!(report.files[0].source.contains("  Bye.\n"), "{report:#?}");
    assert_reason(
        &report,
        "options",
        "without a condition that jumps to `Start_2`",
    );
}

#[test]
fn every_line_that_nothing_leads_to_is_reported() {
    for (yarn, reason) in [
        ("<<stop>>\nOne.", "Nothing leads here"),
        ("<<stop>>\nOne.\n// Two.\nThree.", "lines 4 to 6"),
        ("-> A\n    <<stop>>\n    One.\n    Two.", "lines 5 to 6"),
        ("-> A\n    <<jump Start>>\n    One.", "Nothing leads here"),
    ] {
        assert_reason(&node(yarn), yarn, reason);
    }
}

#[test]
fn a_variable_in_what_is_left_keeps_its_starting_value() {
    let script = "title: Start\n---\n<<declare $price = 5>>\n<<declare $spare = 1>>\nHi.\n<<if $gold > $price>>\n<<endif>>\n===\n";
    let files = [ImportFile::new("a.yarn", "src/a.recite", script)];
    let mut request = ImportRequest::new(SourceFamily::Yarn, &files);
    request.writes_game_code = true;
    let report = import(&request).expect("import");
    let names = report
        .variables
        .iter()
        .map(|variable| variable.name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["price"]);
}

#[test]
fn a_line_with_wide_spaces_is_kept_whole() {
    let report = node("  <<once>>\n\u{3000}\u{3000}雨だ。\n  <<endonce>>");
    assert!(body(&report).contains("雨だ。\n"), "{report:#?}");
}

/// A choice that's left could be the one without a condition.
#[test]
fn options_can_run_out_when_one_is_left() {
    let report = node("-> A <<if calm()>>\n-> B {$gold + 1}\nBye.");
    assert_reason(&report, "options", "If no option here is available");
}

/// A line inside a condition would play every time without it.
#[test]
fn lines_stay_with_a_condition_that_is_left() {
    let report =
        node("<<if calm()>>\nHi.\n<<elseif $gold > $price>>\nHo.\n<<endif>>\nBye. #line:bye");
    assert_eq!(
        body(&report),
        concat!(
            "# TODO: <<if calm()>>\n#       Hi.\n#       <<elseif $gold > $price>>\n",
            "#       Ho.\n#       <<endif>>\n> @bye\n  Bye.\n-> END\n",
        ),
    );
    assert_eq!(report.items.len(), 1, "{report:#?}");
}

#[test]
fn an_authors_own_todo_is_only_a_comment() {
    let report = node("// TODO: more bread\nHi.");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(report.files[0].count("todo"), 0);
}

#[test]
fn what_is_left_says_what_the_script_says() {
    let script = concat!(
        "title: Start\nwhen: $met\n---\nSaid.\n<<once>>\n// Hm.\nNadia: Rye, {$gold + 1}. #line:Rye\n",
        "-> Go \\{on\\}. <<if a()>> // #line:no\n<<endonce>>\n=> [select value={$x} a=\"b\"/]\n===\n",
    );
    let files = [ImportFile::new("a.yarn", "src/a.recite", script)];
    let report = import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import");
    let said = unconverted_text(&report, &files, None).expect("text");
    let said = said.iter().map(|said| {
        (
            said.id.as_deref(),
            said.speaker.as_deref(),
            said.text.as_deref(),
        )
    });
    assert_eq!(
        said.collect::<Vec<_>>(),
        [
            (Some("rye"), Some("Nadia"), Some("Rye, {value}.")),
            (None, None, Some("Go \\{on\\}.")),
            (None, None, None),
        ]
    );
}

fn assert_reason(report: &ImportReport, yarn: &str, reason: &str) {
    assert_eq!(report.status, ImportStatus::Partial, "{yarn}\n{report:#?}");
    let details = report.items.iter();
    let mut details = details.filter_map(|item| item.diagnostic.compatibility_message());
    assert!(
        details.any(|detail| detail.contains(reason)),
        "{yarn}\n{report:#?}"
    );
}

/// What the first block says.
fn body(report: &ImportReport) -> &str {
    let source = &report.files[0].source;
    source.split_once('\n').map_or("", |(_, body)| body)
}

fn node(body: &str) -> ImportReport {
    read(&format!("title: Start\n---\n{body}\n===\n"))
}

fn read(source: &str) -> ImportReport {
    let files = [ImportFile::new("left.yarn", "src/left.recite", source)];
    import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import")
}

#[test]
fn migration_guidance_is_available_without_changing_the_report_wire_format() {
    let report = node("-> Gossip <<if visited(\"Start\")>>\n    Yes.");
    let item = report
        .items
        .iter()
        .find(|item| item.construct == "held_back")
        .expect("held-back option");
    let finding = item.migration_finding().expect("typed finding");
    assert_eq!(finding.kind, MigrationFindingKind::HeldBack);
    assert_eq!(
        finding.remedies().collect::<Vec<_>>(),
        [MigrationRemedy::Visited, MigrationRemedy::Option]
    );

    let wire = serde_json::to_value(&report).unwrap();
    assert_eq!(wire["items"][0]["construct"], "held_back");
    assert_eq!(wire["items"][0].as_object().unwrap().len(), 5);
    let restored: ImportReport = serde_json::from_value(wire).unwrap();
    assert_eq!(restored, report);
}
