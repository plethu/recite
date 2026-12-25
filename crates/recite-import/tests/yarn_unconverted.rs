#![cfg(test)]
//! What's left of a Yarn Spinner script when Recite can't convert all of it.

use recite_import::{ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily};
use recite_import::{import, unconverted_text};

#[test]
fn a_passage_that_cannot_be_converted_is_left_as_a_comment() {
    for (yarn, reason) in [
        (
            "<<if visited(\"Start\")>>\nAgain.\n<<endif>>",
            "`visited` is built into Yarn Spinner",
        ),
        (
            "-> Go. <<if tide() == \"low\">>",
            "only compare what `tide` answers",
        ),
        ("<<once>>\nHi.\n<<endonce>>", "nothing like `<<once>>`"),
        ("<<detour Aside>>", "nothing like `<<detour>>`"),
        ("<<jump {$place}>>", "where to jump"),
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
        ("[select value={$x} a=\"b\"/]", "nothing like `[select]`"),
        ("[plural value={$x} one=\"a\"/]", "no `other`"),
        ("Hi. #shadow:abc", "`#shadow:`"),
        ("\\# Hi.", "start a line's text with `#`"),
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

#[test]
fn nodes_that_share_a_title_each_become_a_block() {
    let report = read(concat!(
        "title: Start\n---\n<<jump Nadia>>\n===\n",
        "title: Nadia\nwhen: $met\n---\nYou again.\n===\n",
        "title: Nadia\nwhen: always\n---\nHello.\n===\n",
    ));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    let source = &report.files[0].source;
    for expected in [
        ":: Start default\n-> Nadia\n",
        ":: Nadia\n# TODO: when: $met\n",
        ":: Nadia_2\n# TODO: when: always\n",
    ] {
        assert!(source.contains(expected), "{expected}\n{source}");
    }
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
    let said = unconverted_text(&report, &files).expect("text");
    let said = said
        .iter()
        .map(|said| (said.id.as_deref(), said.text.as_deref()));
    assert_eq!(
        said.collect::<Vec<_>>(),
        [
            (Some("rye"), Some("Rye, {value}.")),
            (None, Some("Go \\{on\\}.")),
            (None, None),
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
