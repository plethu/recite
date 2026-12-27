#![cfg(test)]
//! What's left of an Ink story when Recite can't convert all of it.
use recite_import::{ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily};
use recite_import::{import, unconverted_text};

#[test]
fn a_passage_that_cannot_be_converted_is_left_as_a_comment() {
    for (ink, reason) in [
        ("{~one|two}", "no sequences"),
        ("{&one|two}", "no sequences"),
        ("{one|two}", "no sequences"),
        ("{!one|two}", "no sequences"),
        ("{ shuffle once:\n- One.\n- Two.\n}", "no sequences"),
        ("{!gold: Hi.}", "no sequences"),
        ("Then {gold: -> aside}", "can't jump partway"),
        ("Hi, {gold: {met: you -> aside}}.", "can't jump partway"),
        ("Hi, {gold: you # tone: dry}.", "can't have a condition"),
        ("{CHOICE_COUNT() > 0: -> aside}", "only compare a variable"),
        (
            "{CHOICE_COUNT() > 0: -> DONE|Nobody here.}",
            "only compare a variable",
        ),
        (
            "<- aside\n{CHOICE_COUNT() > 0: -> DONE}",
            "can't count choices",
        ),
        ("-> aside ->", "at the end of the tunnel"),
        ("<- aside", "no threads"),
        ("-> aside(3)", "have no parameters"),
        ("{gold + 1} coins.", "only show a variable"),
        ("{\"{gold}\" == \"3\": Hi.}", "can't fill in `\"{gold}\"`"),
        ("~ temp x = 1", "no temporary variables"),
        ("~ gold = gold * 2", "Do `gold = gold * 2` in your game"),
        ("~ gold = RANDOM(1, 6)", "Do `gold = RANDOM(1, 6)`"),
        ("~ give(gold)", "look up `gold`"),
        ("~ SEED_RANDOM(3)", "Recite has no `SEED_RANDOM`"),
        ("{TURNS(): Hi.}", "Recite has no `TURNS`"),
        ("{nothing: Hi.}", "is called `nothing`"),
        (
            "{gold: a|b} {met: c|d} {gold > 1: e}",
            "too many conditions",
        ),
        ("~ add(gold, met)", "look up `gold`"),
        ("{gold: a|b|c}", "only one `|`"),
        ("-> nowhere", "No knot is called `nowhere`"),
        (
            "LIST mood = calm, (angry)\n~ mood = angry",
            "Check or change `mood`",
        ),
        ("Hi. /* there */ Hello.", "comment on a line of its own"),
        ("Hi {gold:\nHo.\n}", "braces on one line"),
        ("{gold:\nHi.\n} Ho.", "what follows this `}`"),
        (
            "{gold:\n* [A] -> aside\n}\n~ gold = 1\n* [B] -> aside",
            "along with any after them",
        ),
        ("One. #id:a\nTwo. #id:a", "Another line has `#id:a`"),
        ("\\# Hi.", "can't start with `#`"),
    ] {
        let report = knot(ink);
        assert_reason(&report, ink, reason);
        let source = &report.files[0].source;
        assert!(source.contains("\n  Loud.\n"), "{ink}\n{source}");
        assert!(source.contains("\n# TODO: "), "{ink}\n{source}");
    }
}

#[test]
fn a_choice_that_cannot_be_converted_is_left_with_what_follows_it() {
    for (ink, reason) in [
        ("* [Go {gold: on|back}]\n  Hi.", "a condition in its text"),
        ("* [Go\n  Hi.", "has no `]`"),
        ("* [Go] /* a */ Hi.", "comment on a line of its own"),
        ("* {gold * 2 > 3} [Go]\n  Hi.", "can't have `*` here"),
        ("* [Go {gold:\n  Hi.\n}]", "braces on one line"),
    ] {
        let report = knot(&format!("{ink}\n* [Stay]\n-"));
        assert_reason(&report, ink, reason);
        let source = &report.files[0].source;
        let first = ink.lines().next().unwrap_or_default();
        assert!(
            source.contains(&format!("\n# TODO: {first}\n")),
            "{ink}\n{source}"
        );
        assert!(source.contains("\n# -> a_2\n"), "{ink}\n{source}");
    }
}

#[test]
fn a_knot_with_no_way_to_tell_what_is_in_it_is_left_whole() {
    for (ink, reason) in [
        ("=== a\nLoud.\n{gold:\nHi.\n", "has no `}`"),
        ("=== a(x)\nLoud.\nHi.\n", "for each parameter in `a(x)`"),
    ] {
        let report = read(&format!("VAR gold = 1\n{ink}"));
        assert_reason(&report, ink, reason);
        let source = &report.files[0].source;
        assert!(
            source.contains(":: a default\n# TODO: Loud.\n#       "),
            "{ink}\n{source}"
        );
        assert!(
            source.ends_with("\n#       Hi.\n-> END\n"),
            "{ink}\n{source}"
        );
    }
}

#[test]
fn what_is_left_out_is_reported() {
    for (ink, reason) in [
        (
            "* [A]\n+ [B]\n* -> END\n-",
            "Another choice is always available",
        ),
        (
            "* {gold} [A]\n-",
            "If no option here is available, Ink stops",
        ),
        ("Hi. <>\n* [A] <> Ho.\n-", "joins two lines here"),
        ("LIST mood = calm", "Store `LIST mood = calm` in your game"),
        ("Hi. #tone:{gold}", "can't use the tag `#tone:{gold}`"),
        ("-> END\nHi.", "Nothing leads to lines 7 to 9"),
        (
            "=== function double(x)\n~ return x * 2",
            "doesn't import the function `double`",
        ),
        (
            "~ pay()\n=== function pay\n~ gold = gold * 2",
            "doesn't import the function `pay`",
        ),
        ("# tone: dry\n* [A]\n-", "leaves out `#tone: dry`"),
        ("* [A]\n  # tone: dry\n* [B]\n-", "leaves out `#tone: dry`"),
        (
            "# tone: dry\n{gold:\nHi.\n}",
            "only adds `#tone: dry` to the lines in the braces",
        ),
        (
            "=== b\n# place: here\n= c\nHi.\n-> END",
            "leaves out `#place: here`",
        ),
    ] {
        assert_reason(&knot(ink), ink, reason);
    }
}

/// The choices come back once the jump is converted.
#[test]
fn a_choice_is_only_offered_once_when_the_way_back_is_left() {
    for (shop, there) in [
        ("shop(x)", "-> shop(5)"),
        ("shop", "-> shop -> hub"),
        ("shop", "{~-> shop|Hm.}"),
    ] {
        let report = read(&format!(
            "=== hub ===\n* [Shop]\n  {there}\n* [Leave] -> END\n=== {shop} ===\nHi.\n-> hub\n"
        ));
        let source = &report.files[0].source;
        assert!(source.contains("not picked_shop()"), "{there}\n{source}");
        assert!(!source.contains("picked_leave"), "{there}\n{source}");
    }
    let report = read(
        "=== hub ===\n-> shop ->\n-> shop ->\n-> END\n=== shop ===\n* [Bread]\n* [Oats]\n- ->->\n",
    );
    let source = &report.files[0].source;
    assert!(source.contains("not picked_bread()"), "{source}");
}

#[test]
fn what_is_too_deep_or_has_too_many_cases_is_left() {
    let deep = |middle: &str| format!("{}{middle}{}", "{gold:".repeat(4_000), "}".repeat(4_000));
    let empty = (0..40).fold(String::new(), |line, over| {
        line + &format!("{{gold > {over}:}}")
    });
    for (ink, reason) in [
        (deep("Hi."), "nested more than"),
        (deep("-> aside"), "nested more than"),
        (empty, "too many conditions"),
    ] {
        assert_reason(&knot(&ink), &ink, reason);
    }
}

/// A jump from elsewhere can still go to a label in something that's left to convert.
#[test]
fn a_label_in_what_is_left_can_be_jumped_to() {
    let report = knot(concat!(
        "{gold * 2 > 3:\n* (deep) [In] Hi.\n  -> aside\n}\n",
        "* [Out {gold: a|b}]\n  - - (deeper) Ho.\n",
        "* [On]\n- -> aside\n=== b\n+ [One] -> a.deep\n+ [Two] -> a.deeper\n",
    ));
    let source = &report.files[0].source;
    for expected in [
        "\n:: a.deep\n> @",
        "\n:: a.deeper\n> @",
        "\n  -> a.deep\n",
        "\n  -> a.deeper\n",
    ] {
        assert!(source.contains(expected), "{expected}\n{source}");
    }
    assert!(report.native_diagnostics.is_empty(), "{report:#?}");
}

#[test]
fn an_authors_own_todo_is_only_a_comment() {
    let report = read("=== a\nTODO: more bread\nHi.\n-> END\n");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(report.files[0].count("todo"), 0);
}

#[test]
fn what_is_left_says_what_the_story_says() {
    let story = concat!(
        "=== a(x)\nSaid. #speaker:nadia #id:Rye\n~ x = 1\n",
        "* (no) {x > 1} [Go \\{on\\}.] Gone. #id:no\n{x: Rye|Oats}, {x + 1}.\n",
        "- (then) Bye. -> END\n// Hm.\n",
    );
    let files = [ImportFile::new("a.ink", "src/a.recite", story)];
    let report = import(&ImportRequest::new(SourceFamily::Ink, &files)).expect("import");
    let said = unconverted_text(&report, &files, None).expect("text");
    let said = said.iter().map(|said| {
        (
            said.id.as_deref(),
            said.speaker.as_deref(),
            said.text.as_deref(),
            &*said.original,
        )
    });
    assert_eq!(
        said.collect::<Vec<_>>(),
        [
            (Some("rye"), Some("nadia"), Some("Said."), "Said."),
            (None, None, Some("Go \\{on\\}."), "Go \\{on\\}."),
            (None, None, None, "{x: Rye|Oats}, {x + 1}."),
            (None, None, Some("Bye."), "Bye."),
        ]
    );
}

/// Tags on lines of their own go with the next text.
#[test]
fn tags_stay_with_the_line_that_is_left() {
    let story = "=== a\nLoud.\n# speaker: ada\n# id: hi\n{Hi.|Hello.}\n~ x = 1\nBye.\n-> END\n";
    let files = [ImportFile::new("a.ink", "src/a.recite", story)];
    let report = import(&ImportRequest::new(SourceFamily::Ink, &files)).expect("import");
    let source = &report.files[0].source;
    let left =
        "\n# TODO: # speaker: ada\n#       # id: hi\n#       {Hi.|Hello.}\n# TODO: ~ x = 1\n> @";
    assert!(source.contains(left), "{source}");

    let story = "=== a\n# speaker: ada\n# id: hi\n{x: Hi.}\n-> END\n";
    let files = [ImportFile::new("a.ink", "src/a.recite", story)];
    let report = import(&ImportRequest::new(SourceFamily::Ink, &files)).expect("import");
    let said = unconverted_text(&report, &files, None).expect("text");
    let [said] = &said[..] else {
        panic!("{said:#?}")
    };
    assert_eq!(said.id.as_deref(), Some("hi"));
    assert_eq!(said.speaker.as_deref(), Some("ada"));
    assert_eq!(said.text.as_deref(), Some("Hi."));
}

fn assert_reason(report: &ImportReport, ink: &str, reason: &str) {
    assert_eq!(report.status, ImportStatus::Partial, "{ink}\n{report:#?}");
    let details = report.items.iter();
    let mut details = details.filter_map(|item| item.diagnostic.compatibility_message());
    assert!(
        details.any(|detail| detail.contains(reason)),
        "{ink}\n{report:#?}"
    );
}

/// A story with `body` in its first knot.
fn knot(body: &str) -> ImportReport {
    read(&format!(
        "VAR gold = 0\nVAR met = false\n-> a\n=== a\nLoud.\n{body}\nBye.\n-> END\n=== aside\nHm.\n-> END\n\
         === function add(ref x, y)\n~ x = x + y\n"
    ))
}

fn read(source: &str) -> ImportReport {
    let files = [ImportFile::new("left.ink", "src/left.recite", source)];
    import(&ImportRequest::new(SourceFamily::Ink, &files)).expect("import")
}
