#![cfg(test)]
//! What's left of a Twine story when Recite can't convert all of it.
use recite_core::schema::load_schema_manifest_str;
use recite_import::{ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily};
use recite_import::{import, unconverted_text};

const SUGARCUBE: &str = "SugarCube";
const HARLOWE: &str = "Harlowe";

#[test]
fn sugarcube_that_cannot_be_converted_is_left_as_a_comment() {
    for (twee, reason) in [
        ("<<audio \"bell\" play>>", "play_sound"),
        ("<<return>>", "can't go back"),
        ("<<textbox \"$name\" \"\">>", "Ask for this in your game"),
        ("<<include \"Aside\">>", "one passage inside another"),
        ("<<else>>", "inside an `<<if>>`"),
        ("<<case 1>>", "inside a `<<switch>>`"),
        ("Look in C:\\$folder.", "straight before a variable"),
        ("Look in C:\\''bin''.", "straight before a variable"),
        ("<<for _i to 0; _i lt 3; _i++>>Hi.<</for>>", "has no loops"),
        (
            "<<linkreplace \"Look\">>Hi.<</linkreplace>>",
            "already on screen",
        ),
        ("<<script>>play()<</script>>", "doesn't run scripts"),
        ("<<timed 2s>>Hi.<</timed>>", "doesn't time its text"),
        ("<<glow>>Hi.<</glow>>", "Write the text inside it"),
        ("<<link \"Look\">>Hi.<</link>>", "always goes to a block"),
        ("[img[door.png]]", "show_picture"),
        ("<video src=\"a.webm\"></video>", "Show this `<video>`"),
        ("<<if $list[0]>>Hi.<</if>>", "inside `$list`"),
        ("<<if $list.includes(\"a\")>>Hi.<</if>>", "inside `$list`"),
        ("<<run $list.push(\"a\")>>", "inside `$list`"),
        ("<<set _x to 1>>", "no temporary variables"),
        (
            "<<set $gold to $gold * 2>>",
            "Do `$gold to $gold * 2` in your game",
        ),
        (
            "<<set $gold to random(1, 6)>>",
            "Do `$gold to random(1, 6)`",
        ),
        ("You have <<= $gold + 1>>.", "Work out `$gold + 1`"),
        ("<<if $gold gt $price>>Hi.<</if>>", "compare a variable"),
        ("<<if tags().length>>Hi.<</if>>", "Recite "),
        ("<<give $gold>>", "look up `$gold`"),
        (
            "Hi, <<if $met>>you <<audio \"bell\" play>><</if>>there.",
            "play_sound",
        ),
        (
            "<<if $a>>a<<else>>b<</if>> <<if $b>>c<<else>>d<</if>> <<if $c>>e<</if>>",
            "too many conditions",
        ),
    ] {
        assert_left(SUGARCUBE, twee, reason);
    }
}

#[test]
fn harlowe_that_cannot_be_converted_is_left_as_a_comment() {
    for (twee, reason) in [
        ("(link-undo: \"Back\")", "can't go back"),
        (
            "(dropdown: bind $name, \"a\", \"b\")",
            "Ask for this in your game",
        ),
        ("(display: \"Aside\")", "one passage inside another"),
        ("(for: each _i, 1, 2)[Hi.]", "has no loops"),
        ("(either: \"a\", \"b\")", "never picks at random"),
        ("(link-reveal: \"Look\")[Hi.]", "already on screen"),
        ("(live: 2s)[Hi.]", "doesn't time its text"),
        ("|later)[Hi.]", "can't hide text"),
        ("(else:)[Hi.]", "straight after its `(if:)`"),
        ("(if: $gold > 1)", "no `[` after it"),
        ("(set: $gold to it * 2)", "in your game"),
        ("(set: $gold to (random: 1, 6))", "in your game"),
    ] {
        assert_left(HARLOWE, twee, reason);
    }
}

#[test]
fn code_for_other_story_formats_is_left_as_a_comment() {
    assert_left(
        "Chapbook",
        "{embed passage: 'Aside'}",
        "SugarCube and Harlowe",
    );
    assert_left("Snowman", "<% s.gold = 1 %>", "SugarCube and Harlowe");
}

#[test]
fn a_link_that_cannot_be_converted_is_left_with_its_condition() {
    for (twee, reason) in [
        ("[[Go|$place]]", "can't work out where to jump"),
        ("[[Go|Nowhere]]", "No passage is called `Nowhere`"),
        ("[[Site|https://example.com]]", "can't open a web page"),
        (
            "[[<<if $met>>On<<else>>Back<</if>>|Aside]]",
            "only has one text",
        ),
        (
            "<<if $gold is 1>>[[Go|Aside]]<</if>>\n<<set $gold to 2>>",
            "this condition's variable has changed",
        ),
    ] {
        let report = passage(SUGARCUBE, twee);
        assert_reason(&report, twee, reason);
        let source = &report.files[0].source;
        assert!(source.contains("# TODO: "), "{twee}\n{source}");
    }
}

#[test]
fn a_passage_with_no_way_to_tell_what_is_in_it_is_left_whole() {
    let report = passage(SUGARCUBE, "<<if $gold>>\nHi.");
    assert_reason(&report, "", "`<<if>>` has no `<</if>>`");
    let source = &report.files[0].source;
    let left = ":: Start default\n# TODO: Loud.\n#       <<if $gold>>\n#       Hi.\n";
    assert!(source.starts_with(left), "{source}");
}

#[test]
fn what_is_left_out_is_reported() {
    for (format, twee, reason) in [
        (
            SUGARCUBE,
            "@@color:red;Hi.@@",
            "Recite leaves out `color:red`",
        ),
        (HARLOWE, "(text-colour: red)[Hi.]", "Recite leaves out"),
        (
            SUGARCUBE,
            "<span class=\"a\">Hi.</span>",
            "leaves out `<span>`",
        ),
        (
            SUGARCUBE,
            "Hi, <<if $met>>you <<set $met to false>><</if>>there.",
            "on a line of its own",
        ),
        (SUGARCUBE, "<<if $met>>[[Go|Aside]]<</if>>", "Twine stops"),
        (
            SUGARCUBE,
            "\n:: StoryInit\n<<set $gold to 3>>",
            "`$gold` starts as `3`",
        ),
        (
            SUGARCUBE,
            "\n:: Code [script]\nplay();",
            "doesn't run scripts",
        ),
        (
            SUGARCUBE,
            "\n:: Looks [stylesheet]\na {}",
            "leaves out stylesheets",
        ),
        (
            SUGARCUBE,
            "\n:: StoryCaption\nGold: $gold",
            "around other passages",
        ),
        (
            HARLOWE,
            "\n:: Top [header]\nGold: $gold",
            "around other passages",
        ),
    ] {
        assert_reason(&passage(format, twee), twee, reason);
    }
}

#[test]
fn a_style_that_the_schema_has_no_tag_for_is_reported() {
    let schema = load_schema_manifest_str("schema.json", r#"{"schema_version": 1}"#);
    let (schema, _) = schema.into_result().expect("schema");
    let files = [ImportFile::new(
        "a.twee",
        "src/a.recite",
        ":: Start\n''Hi.''\n",
    )];
    let mut request = ImportRequest::new(SourceFamily::Twee, &files);
    request.schema = Some(&schema);
    let report = import(&request).expect("import");
    assert_reason(&report, "''Hi.''", "Your schema has no `[b]` tag");
    assert!(report.files[0].source.contains("\n  Hi.\n"), "{report:#?}");
}

/// Only text that depends on more than one condition has a limit.
#[test]
fn one_condition_can_have_any_number_of_cases() {
    let report = passage(
        SUGARCUBE,
        concat!(
            "<<if $day is \"a\">>1<<elseif $day is \"b\">>2<<elseif $day is \"c\">>3",
            "<<elseif $day is \"d\">>4<<elseif $day is \"e\">>5<<else>>6<</if>>",
        ),
    );
    assert_eq!(report.files[0].count("todo"), 0, "{report:#?}");
    assert_eq!(report.files[0].count("line"), 10);
}

#[test]
fn what_is_left_says_what_the_story_says() {
    let story = concat!(
        ":: Start\nAda: Hi. <<audio \"bell\" play>>\n",
        "<<linkreplace \"Look\">>Rye.<</linkreplace>>\n",
        "<<set $x to $x * 2>>\n[[Go|$place]]\n",
    );
    let files = [ImportFile::new("a.twee", "src/a.recite", story)];
    let report = import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("import");
    let said = unconverted_text(&report, &files, None).expect("text");
    let said = said.iter().map(|said| {
        (
            said.speaker.as_deref(),
            said.text.as_deref(),
            &*said.original,
        )
    });
    assert_eq!(
        said.collect::<Vec<_>>(),
        [
            (Some("Ada"), Some("Hi."), "Ada: Hi. <<audio \"bell\" play>>"),
            (None, None, "<<linkreplace \"Look\">>Rye.<</linkreplace>>"),
            (None, Some("Go"), "Go"),
        ]
    );
}

fn assert_left(format: &str, twee: &str, reason: &str) {
    let report = passage(format, twee);
    assert_reason(&report, twee, reason);
    let source = &report.files[0].source;
    let first = twee.lines().next().unwrap_or_default();
    assert!(source.contains("\n  Loud.\n"), "{twee}\n{source}");
    assert!(source.contains("\n  Bye.\n"), "{twee}\n{source}");
    let left = format!("# TODO: {first}\n");
    assert!(source.contains(&left), "{twee}\n{source}");
}

fn assert_reason(report: &ImportReport, twee: &str, reason: &str) {
    assert_eq!(report.status, ImportStatus::Partial, "{twee}\n{report:#?}");
    let details = report.items.iter();
    let details = details
        .filter_map(|item| item.diagnostic.compatibility_message())
        .collect::<Vec<_>>();
    assert!(
        details.iter().any(|detail| detail.contains(reason)),
        "{twee}\n{details:#?}\n{}",
        report.files[0].source
    );
}

/// A story with `body` in its first passage, between two lines.
fn passage(format: &str, body: &str) -> ImportReport {
    let (body, more) = body.split_once("\n:: ").unwrap_or((body, "Other\nOh."));
    let story = format!(
        ":: StoryData\n{{\"format\": \"{format}\"}}\n\n:: Start\nLoud.\n{body}\nBye.\n\n\
         :: Aside\nHm.\n\n:: {more}\n"
    );
    let files = [ImportFile::new("left.twee", "src/left.recite", &story)];
    import(&ImportRequest::new(SourceFamily::Twee, &files)).expect("import")
}
