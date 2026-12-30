#![cfg(test)]

use recite_compiler::authoring::{
    ScriptEntry, ScriptSources, ScriptTarget, WordCount, WordingLanguage, script,
};
use recite_compiler::compile::{CompileInput, CompileOptions, compile_inputs};
use recite_core::ast::EffectMode;
use recite_core::compiled::{
    CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
};
use recite_core::po::PoDocument;
use recite_core::schema::{ProjectSchema, SpeakerDefinition};

const DESK: &str = concat!(
    ":: desk default speaker=captain\n",
    "> @intro\n",
    "  The mill road's shut.\n",
    ":match quest_stage(mill)\n",
    "  :case open\n",
    "    ? @accept\n",
    "      I'll go.\n",
    "      -> armoury\n",
    "    ? requires=(has_coin(10) and not wanted()) @bribe\n",
    "      Here's ten silver.\n",
    "      -> pub_loop\n",
    "  :case _\n",
    "    > speaker=orla @closed\n",
    "      Nothing doing.\n",
    "    -> END\n",
    ":: armoury speaker=captain\n",
    ":if has_item(shield) or has_item(mirror)\n",
    "  > @ready\n",
    "    Good, a shield.\n",
    ":else\n",
    "  > @warn\n",
    "    Buy a mirror shield from Orla before you go, or you'll be a lawn ornament.\n",
    "  > @warn_again\n",
    "    I mean it.\n",
    "! blocking start_quest(mill)\n",
    "-> road\n",
    ":: road\n",
    "> speaker=orla @road\n",
    "  Off you go then.\n",
    ":: pub_loop\n",
    "> @pub_loop\n",
    "  Round and round.\n",
    "-> pub_loop\n",
);

fn compile(source: &str) -> CompiledDialogue {
    let report = compile_inputs(
        [CompileInput::new("scenes/desk.recite", source)],
        CompileOptions::new(
            CompilerVersion::new("0.1.0").expect("version"),
            CompiledAssetId::new("build/desk.recitec").expect("asset id"),
            SourceMapId::new("build/desk.recitec.map").expect("map id"),
            SchemaFingerprint::NoSchema,
        ),
    )
    .expect("compile does not hard fail");
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    report.asset.expect("asset").dialogue
}

#[test]
fn lists_each_block_with_its_lines_cues_and_choices_in_order() {
    let mut schema = ProjectSchema::empty_v1();
    schema.speakers.insert(
        "captain".to_owned(),
        SpeakerDefinition::named("Captain Hale"),
    );
    let mut sources = ScriptSources::default();
    sources.schema = Some(&schema);
    let script = script(&compile(DESK), sources);

    let ids = script
        .blocks
        .iter()
        .map(|block| block.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["desk", "armoury", "road", "pub_loop"]);
    let desk = &script.blocks[0];
    assert_eq!(desk.location.file, "scenes/desk.recite");
    assert_eq!(desk.location.line, 1);

    let ScriptEntry::Line(intro) = &desk.entries[0] else {
        panic!("expected the intro line, got {:?}", desk.entries[0]);
    };
    assert_eq!(intro.id, "intro");
    assert_eq!(intro.wording.forms, ["The mill road's shut."]);
    assert_eq!(intro.wording.language, WordingLanguage::Source);
    let speaker = intro.speaker.as_ref().expect("default speaker");
    assert_eq!(
        (speaker.id.as_str(), speaker.label()),
        ("captain", "Captain Hale")
    );

    let ScriptEntry::Match { condition, arms } = &desk.entries[1] else {
        panic!("expected the match, got {:?}", desk.entries[1]);
    };
    assert_eq!(condition, "quest_stage(mill)");
    assert_eq!(arms[0].case.as_deref(), Some("open"));
    assert_eq!(arms[1].case, None);
    let ScriptEntry::Prompt {
        line: None,
        choices,
    } = &arms[0].entries[0]
    else {
        panic!("expected a prompt, got {:?}", arms[0].entries[0]);
    };
    assert_eq!(choices[0].target, ScriptTarget::Block("armoury".to_owned()));
    assert_eq!(choices[0].requires, None);
    assert_eq!(
        choices[1].requires.as_deref(),
        Some("has_coin(10) and not wanted()")
    );
    assert_eq!(
        choices[1].target,
        ScriptTarget::Block("pub_loop".to_owned())
    );
    let ScriptEntry::Line(closed) = &arms[1].entries[0] else {
        panic!("expected a line, got {:?}", arms[1].entries[0]);
    };
    let orla = closed.speaker.as_ref().expect("speaker");
    assert_eq!((orla.id.as_str(), orla.label()), ("orla", "orla"));
    assert_eq!(arms[1].entries[1], ScriptEntry::Jump(ScriptTarget::End));

    let armoury = &script.blocks[1].entries;
    let ScriptEntry::If {
        condition,
        then,
        otherwise,
    } = &armoury[0]
    else {
        panic!("expected the if, got {:?}", armoury[0]);
    };
    assert_eq!(condition, "has_item(shield) or has_item(mirror)");
    assert_eq!((then.len(), otherwise.len()), (1, 2));
    assert_eq!(
        armoury[1],
        ScriptEntry::Effect {
            call: "start_quest(mill)".to_owned(),
            mode: EffectMode::Blocking,
        }
    );
    assert_eq!(
        armoury[2],
        ScriptEntry::Jump(ScriptTarget::Block("road".to_owned()))
    );
}

#[test]
fn writes_current_translations_and_marks_the_rest() {
    let catalog = PoDocument::parse(concat!(
        "msgid \"\"\n",
        "msgstr \"\"\n",
        "\"Language: fr\\n\"\n",
        "\n",
        "msgctxt \"intro\"\n",
        "msgid \"The mill road's shut.\"\n",
        "msgstr \"La route du moulin est fermée.\"\n",
        "\n",
        "msgctxt \"accept\"\n",
        "msgid \"I'll go later.\"\n",
        "msgstr \"J'irai plus tard.\"\n",
        "\n",
        "#, fuzzy\n",
        "#| msgid \"Here's five silver.\"\n",
        "msgctxt \"bribe\"\n",
        "msgid \"Here's ten silver.\"\n",
        "msgstr \"Voici cinq pièces.\"\n",
    ))
    .expect("catalogue");
    let mut sources = ScriptSources::default();
    sources.catalog = Some(&catalog);
    let script = script(&compile(DESK), sources);

    let ScriptEntry::Line(intro) = &script.blocks[0].entries[0] else {
        panic!("expected the intro line");
    };
    assert_eq!(intro.wording.forms, ["La route du moulin est fermée."]);
    assert_eq!(intro.wording.language, WordingLanguage::Translated);
    let ScriptEntry::Match { arms, .. } = &script.blocks[0].entries[1] else {
        panic!("expected the match");
    };
    let ScriptEntry::Prompt { choices, .. } = &arms[0].entries[0] else {
        panic!("expected a prompt");
    };
    // The catalogue translates an older wording of `accept`.
    assert_eq!(choices[0].wording.forms, ["I'll go."]);
    assert_eq!(choices[0].wording.language, WordingLanguage::Untranslated);
    // A refreshed entry keeps its old translation, marked fuzzy, under the new source.
    assert_eq!(choices[1].wording.forms, ["Here's ten silver."]);
    assert_eq!(choices[1].wording.language, WordingLanguage::Untranslated);
}

#[test]
fn keeps_only_the_blocks_a_conversation_can_reach() {
    let script = script(&compile(DESK), ScriptSources::default());

    let reached = script.reachable_from(["armoury"]);
    let ids = reached
        .blocks
        .iter()
        .map(|block| block.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["armoury", "road"]);
    let named = script.only(["road", "desk"]);
    let ids = named
        .blocks
        .iter()
        .map(|block| block.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["desk", "road"]);
}

#[test]
fn counts_words_per_speaker_and_for_the_players_choices() {
    let stats = script(&compile(DESK), ScriptSources::default()).stats(10);

    let speakers = stats
        .speakers
        .iter()
        .map(|tally| {
            (
                tally.speaker.as_ref().map(|speaker| speaker.id.as_str()),
                tally.count,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        speakers,
        [
            (
                Some("captain"),
                WordCount {
                    lines: 4,
                    words: 25
                }
            ),
            (Some("orla"), WordCount { lines: 2, words: 6 }),
            (None, WordCount { lines: 1, words: 3 }),
        ]
    );
    assert_eq!(stats.choices, WordCount { lines: 2, words: 5 });
    assert_eq!(
        stats.total,
        WordCount {
            lines: 9,
            words: 39
        }
    );
}

#[test]
fn measures_each_stretch_along_its_longest_path_up_to_a_choice() {
    let stats = script(&compile(DESK), ScriptSources::default()).stats(10);

    let stretches = stats
        .stretches
        .iter()
        .map(|stretch| {
            (
                stretch.block.as_str(),
                stretch.first.as_str(),
                stretch.last.as_str(),
                stretch.count,
            )
        })
        .collect::<Vec<_>>();
    // From `armoury`, the longer `:else` arm and on through the jump to `road`. From `desk`, the
    // intro and the wildcard arm's line, which is longer than stopping at the prompt. The loop in
    // `pub_loop` counts its line once.
    assert_eq!(
        stretches,
        [
            (
                "armoury",
                "warn",
                "road",
                WordCount {
                    lines: 3,
                    words: 22
                }
            ),
            ("desk", "intro", "closed", WordCount { lines: 2, words: 6 }),
            (
                "pub_loop",
                "pub_loop",
                "pub_loop",
                WordCount { lines: 1, words: 3 }
            ),
        ]
    );
    assert_eq!(stats.stretches[0].count.seconds_at(183), 8);
    assert_eq!(
        script(&compile(DESK), ScriptSources::default())
            .stats(1)
            .stretches
            .len(),
        1
    );
}

#[test]
fn a_loop_of_jumps_counts_alike_whichever_block_comes_first() {
    let hub = concat!(
        ":: hub default\n",
        "? @to_a\n",
        "  Go to a.\n",
        "  -> a\n",
        "? @to_b\n",
        "  Go to b.\n",
        "  -> b\n",
    );
    let a = concat!(
        ":: a\n",
        "> @a1\n",
        "  One two three four five six seven eight nine ten.\n",
        "-> b\n",
    );
    let b = concat!(
        ":: b\n",
        "> @b1\n",
        "  One two three four five six seven.\n",
        ":if again()\n",
        "  -> a\n",
        "? @stay\n",
        "  Stay.\n",
        "  -> END\n",
    );
    let stretches = |source: String| {
        let stats = script(&compile(&source), ScriptSources::default()).stats(10);
        let mut stretches = stats
            .stretches
            .iter()
            .map(|stretch| {
                (
                    stretch.block.clone(),
                    stretch.first.clone(),
                    stretch.last.clone(),
                    stretch.count,
                )
            })
            .collect::<Vec<_>>();
        stretches.sort_by(|left, right| left.0.cmp(&right.0));
        stretches
    };

    let forward = stretches(format!("{hub}{a}{b}"));
    // A jump back into the loop adds no more lines, so `a` and `b` each count their own.
    assert_eq!(
        forward,
        [
            (
                "a".to_owned(),
                "a1".to_owned(),
                "a1".to_owned(),
                WordCount {
                    lines: 1,
                    words: 10
                }
            ),
            (
                "b".to_owned(),
                "b1".to_owned(),
                "b1".to_owned(),
                WordCount { lines: 1, words: 7 }
            ),
        ]
    );
    assert_eq!(stretches(format!("{hub}{b}{a}")), forward);
}

#[test]
fn translated_script_text_decodes_braces_and_keeps_bracket_backslashes() {
    let source = ":: dock default\n> @note\n  He wrote \\[sic\\] and \\{x\\}.\n-> END\n";
    let catalog = PoDocument::parse(concat!(
        "msgid \"\"\n",
        "msgstr \"\"\n",
        "\"Language: fr\\n\"\n",
        "\n",
        "msgctxt \"note\"\n",
        "msgid \"He wrote \\\\[sic\\\\] and \\\\{x\\\\}.\"\n",
        "msgstr \"Il a écrit \\\\[sic\\\\] et \\\\{x\\\\}.\"\n",
    ))
    .expect("catalogue");
    let mut sources = ScriptSources::default();
    sources.catalog = Some(&catalog);
    let script = script(&compile(source), sources);
    let ScriptEntry::Line(line) = &script.blocks[0].entries[0] else {
        panic!("expected a line");
    };
    assert_eq!(line.wording.language, WordingLanguage::Translated);
    assert_eq!(line.wording.forms, [r"Il a écrit \[sic\] et {x}."]);
}
