#![cfg(test)]
//! What Yarn Spinner's scripts become. Its own compiler reads each of these the same way.

use recite_core::ast::InterpolationType;
use recite_core::schema::load_schema_manifest_str;
use recite_import::{ImportFile, ImportReport, ImportRequest, ImportStatus, SourceFamily, import};

#[test]
fn a_script_becomes_blocks_that_play_the_same() {
    let report = read(include_str!("../../../fixtures/import/bakery.yarn"));
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    insta::assert_snapshot!(report.files[0].source);
    insta::assert_snapshot!("bakery_items", details(&report).join("\n"));
}

/// `script` has each line of a body, and `groups` the options that Yarn Spinner offers together.
#[test]
fn options_are_offered_together_when_yarn_offers_them_together() {
    for (script, groups) in [
        ("-> A|// c|-> B||-> C", "A B, C"),
        ("-> A|    x||    a|-> B", "A, B"),
        ("-> A||    a|-> B", "A, B"),
        ("-> A|    a||// c|-> B", "A, B"),
        ("-> A|    -> A1|        a1||    -> A2|-> B", "A, A1, A2 B"),
        ("-> A|    a|    |-> B", "A B"),
        ("-> A|    a|   |-> B", "A, B"),
        ("-> A|    a|// c||-> B", "A B"),
        ("-> A|    a|  -> B", "A B"),
        ("-> A|    a|  b|-> B", "A, B"),
        ("-> A|\ta|        -> A1|-> B", "A B, A1"),
    ] {
        let report = node(&script.replace('|', "\n"));
        let mut offered = Vec::new();
        let mut in_group = false;
        let mut after_marker = false;
        for line in report.files[0].source.lines() {
            let text = line.trim();
            if after_marker {
                match offered.last_mut() {
                    Some(group) if in_group => *group = format!("{group} {text}"),
                    _ => offered.push(text.to_owned()),
                }
                in_group = true;
            }
            after_marker = text.starts_with('?');
            in_group &= !text.starts_with([':', '>']);
        }
        offered.sort();
        let mut groups = groups.split(", ").collect::<Vec<_>>();
        groups.sort_unstable();
        assert_eq!(offered, groups, "{script}\n{}", report.files[0].source);
    }
}

#[test]
fn text_reads_as_it_does_in_yarn() {
    for (yarn, recite) in [
        ("Hello.  ", "Hello."),
        (r"a \: b", "a : b"),
        (r"No\#1 \{x\} \[y\] \\ z", r"No#1 \{x\} \[y\] \ z"),
        ("Wait. // Not said.", "Wait."),
        ("[b]Bold [i]both[/] none", "[b]Bold [i]both[/i][/b] none"),
        ("One [pause/] two", "One [pause]two"),
        ("One [pause trimwhitespace=false/] two", "One [pause] two"),
        (
            "[wave size=2 name=\"big one\"]x[/wave]",
            "[wave size=2 name=\"big one\"]x[/wave]",
        ),
        ("{1.50} and {007}", "1.5 and 7"),
        ("[nomarkup][b]x[/b][/nomarkup]", r"\[b\]x\[/b\]"),
    ] {
        let report = node(yarn);
        assert!(
            report.files[0].source.contains(&format!("\n  {recite}\n")),
            "{yarn}\n{report:#?}"
        );
    }
}

#[test]
fn a_name_before_a_colon_is_the_speaker() {
    for (yarn, speaker) in [
        ("Hale: Hello.", "Hale"),
        ("Hale:Hello.", "Hale"),
        ("Captain Hale: Hello.", "Captain_Hale"),
        (r"Hale\: junior: Hello.", "Hale__junior"),
    ] {
        let report = node(yarn);
        assert_eq!(report.speakers, [speaker], "{report:#?}");
        assert!(report.files[0].source.contains("\n  Hello.\n"));
    }
    for yarn in ["{$name}: Hello.", "[b]Hale[/b]: Hello."] {
        assert_eq!(node(yarn).status, ImportStatus::Partial, "{yarn}");
    }
}

#[test]
fn two_names_for_one_speaker_are_reported() {
    let report = node("Captain Hale: Hi.\nCaptain_Hale: Hello.\nCaptain Hale: Bye.");
    assert_eq!(report.speakers, ["Captain_Hale"]);
    let details = details(&report);
    assert_eq!(details.len(), 1, "{details:#?}");
    assert!(details[0].contains("now the same speaker"), "{details:#?}");
}

#[test]
fn a_schema_gives_names_and_values_their_types() {
    let manifest = r#"{
      "schema_version": 1,
      "speakers": { "captain": { "display_name": "Captain Hale" } },
      "inputs": { "crates": { "type": "int" } },
      "registries": { "item": { "values": ["lantern"] } },
      "effects": { "give": { "modes": ["blocking"], "params": [
        { "name": "item", "type": "registry:item" }, { "name": "weight", "type": "float" }
      ] } },
      "metadata": { "tone": { "targets": ["line"], "type": "string" } }
    }"#;
    let (schema, _) = load_schema_manifest_str("schema.json", manifest)
        .into_result()
        .expect("schema");
    let source = concat!(
        "title: Start\n---\n",
        "Captain Hale: {$crates} left. #line:left #tone:3\n",
        "<<give lantern 2>>\n",
        "===\n",
    );
    let files = [ImportFile::new("a.yarn", "a.recite", source)];
    let mut request = ImportRequest::new(SourceFamily::Yarn, &files);
    request.schema = Some(&schema);
    let report = import(&request).expect("import");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(
        report.files[0].source,
        concat!(
            ":: Start default\n",
            "> speaker=captain tone=\"3\" @left\n  {crates} left.\n",
            "! blocking give(lantern, 2.0)\n",
            "-> END\n",
        )
    );
}

/// Yarn Spinner finishes a command before it reads the next condition.
#[test]
fn a_command_waits_for_the_game_when_the_schema_allows_it() {
    for (modes, expected) in [
        (r#"["immediate", "blocking"]"#, "blocking"),
        (r#"["deferred", "immediate"]"#, "immediate"),
        (r#"["deferred"]"#, "deferred"),
    ] {
        let manifest =
            format!(r#"{{ "schema_version": 1, "effects": {{ "pay": {{ "modes": {modes} }} }} }}"#);
        let (schema, _) = load_schema_manifest_str("schema.json", &manifest)
            .into_result()
            .expect("schema");
        let source = "title: Start\n---\n<<pay>>\n===\n";
        let files = [ImportFile::new("a.yarn", "a.recite", source)];
        let mut request = ImportRequest::new(SourceFamily::Yarn, &files);
        request.schema = Some(&schema);
        let report = import(&request).expect("import");
        assert_eq!(
            report.files[0].source,
            format!(":: Start default\n! {expected} pay()\n-> END\n")
        );
    }
}

#[test]
fn a_node_that_is_cut_short_is_an_error() {
    for source in [
        "title: Start\n---\nHello.",
        "title: Start\n",
        "---\nHello.\n===\n",
        "title: Start\n---\nOne.\n===\ntitle: Start\n---\nTwo.\n===\n",
    ] {
        assert_eq!(read(source).status, ImportStatus::Invalid, "{source}");
    }
}

#[test]
fn a_jump_that_could_go_to_two_files_is_reported() {
    let shop = "title: Shop\n---\nOpen.\n===\n";
    let files = [
        ImportFile::new(
            "a.yarn",
            "a.recite",
            "title: Start\n---\n<<jump Shop>>\n===\n",
        ),
        ImportFile::new("b.yarn", "b.recite", shop),
        ImportFile::new("c.yarn", "c.recite", shop),
    ];
    let report = import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import");
    assert!(
        details(&report)[0].contains("several files: b.recite, c.recite"),
        "{report:#?}"
    );
}

#[test]
fn the_story_starts_in_the_first_file_that_says_something() {
    let files = [
        ImportFile::new(
            "a.yarn",
            "a.recite",
            "title: Variables\n---\n<<declare $crates = 0>>\n<<declare $fee to 0.0 as number>>\n===\n",
        ),
        ImportFile::new(
            "b.yarn",
            "b.recite",
            "title: Quay\n---\nQuiet.\n===\ntitle: Start\n---\n<<jump Market>>\n===\n",
        ),
        ImportFile::new(
            "c.yarn",
            "c.recite",
            "title: Market\n---\n{$crates} at {$fee}.\n===\n",
        ),
    ];
    let report = import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import");
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    assert_eq!(report.default_block.as_deref(), Some("Start"));
    assert_eq!(report.files.len(), 2);
    let schema = report.schema.expect("schema");
    let (schema, _) = load_schema_manifest_str("schema.json", &schema)
        .into_result()
        .expect("schema");
    let types = schema.inputs.values().map(|input| input.value_type);
    assert!(types.eq([InterpolationType::Integer, InterpolationType::Float]));
}

#[test]
fn a_variable_name_recite_cannot_have_changes() {
    let report = node("Hi, {$playerName}.\nBye, {$playerName}.");
    assert_eq!(report.status, ImportStatus::Partial, "{report:#?}");
    assert_eq!(report.items.len(), 1);
    assert!(report.files[0].source.contains("  Hi, {player_name}.\n"));
    let report = node("{$HPMax} {$_door2Key} {$Name}");
    assert!(
        report.files[0]
            .source
            .contains("  {hp_max} {door2_key} {name}\n"),
        "{report:#?}"
    );
}

#[test]
fn a_carriage_return_on_its_own_ends_a_line() {
    let report = node("// c\r:: Fake\r> @fake\r  Hello.");
    assert!(!report.files[0].source.contains("\n:: Fake"), "{report:#?}");
    let report = node("One.\rTwo.");
    assert_eq!(report.files[0].source.matches("> @").count(), 2);
}

#[test]
fn comments_are_kept_wherever_they_are() {
    let report = read(concat!(
        "// 1\ntitle: Start // 2\n---\n<<if calm()>> // 3\nHi.\n<<elseif late()>> // 4\nHo.\n",
        "<<else>> // 5\nHm.\n<<endif>> // 6\nWell? // 7\n// 8\n-> Go. // 9\n    <<stop>> // 10\n",
        "    // 11\n// 12\n===\n// 13\ntitle: Next\n// 14\n---\nBye.\n<<stop>>\n// 15\n===\n// 16\n",
    ));
    assert_eq!(report.status, ImportStatus::Complete, "{report:#?}");
    for comment in 1..=16 {
        let comment = format!("# {comment}\n");
        assert_eq!(
            report.files[0].source.matches(&comment).count(),
            1,
            "{comment}"
        );
    }
}

/// Recite's parser and compiler follow nesting with the stack.
#[test]
fn nesting_stops_before_the_stack_runs_out() {
    let options = |depth: usize| {
        let options = (0..depth).map(|level| format!("{}-> Go {level}", " ".repeat(level)));
        options.collect::<Vec<_>>().join("\n")
    };
    let ifs = |depth: usize| {
        format!(
            "{}Hi.\n{}",
            "<<if a()>>\n".repeat(depth),
            "<<endif>>\n".repeat(depth)
        )
    };
    let branches = |depth: usize| {
        format!(
            "<<if a()>>\nHi.\n{}<<endif>>",
            "<<elseif b()>>\nHo.\n".repeat(depth - 1)
        )
    };
    let parts = |depth: usize| {
        format!(
            "<<if {}a(){}>>\nHi.\n<<endif>>",
            "(".repeat(depth),
            ")".repeat(depth)
        )
    };
    let shapes: [&dyn Fn(usize) -> String; 4] = [&options, &ifs, &branches, &parts];
    for shape in shapes {
        assert_eq!(node(&shape(64)).status, ImportStatus::Complete);
        let report = node(&shape(2_000));
        assert_eq!(report.status, ImportStatus::Partial);
        assert_eq!(report.items.len(), 1, "{:#?}", details(&report));
    }
}

fn node(body: &str) -> ImportReport {
    read(&format!("title: Start\n---\n{body}\n===\n"))
}

fn read(source: &str) -> ImportReport {
    let files = [ImportFile::new("bakery.yarn", "src/bakery.recite", source)];
    import(&ImportRequest::new(SourceFamily::Yarn, &files)).expect("import")
}

fn details(report: &ImportReport) -> Vec<String> {
    report
        .items
        .iter()
        .map(|item| {
            let line = item.diagnostic.span.start.line();
            format!(
                "{line}: {}",
                item.diagnostic.compatibility_message().unwrap_or_default()
            )
        })
        .collect()
}
