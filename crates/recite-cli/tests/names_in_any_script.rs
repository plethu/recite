#![cfg(test)]
//! Scenes and schemas whose names aren't in the Latin alphabet, from source to a played line.

use tempfile::TempDir;

use crate::support;
use support::*;

struct Names {
    condition: &'static str,
    effect: &'static str,
    parameter: &'static str,
    enumeration: &'static str,
    value: &'static str,
    speaker: &'static str,
    metadata: &'static str,
    input: &'static str,
}

const SCRIPTS: [Names; 5] = [
    Names {
        condition: "a_la_clé",
        effect: "donner",
        parameter: "cadeau",
        enumeration: "clés",
        value: "dorée",
        speaker: "Élodie",
        metadata: "humeur_générale",
        input: "prénom",
    },
    Names {
        condition: "есть_ключ",
        effect: "отдать",
        parameter: "предмет",
        enumeration: "ключи",
        value: "золотой",
        speaker: "Мара",
        metadata: "тон",
        input: "имя",
    },
    Names {
        condition: "鍵がある",
        effect: "渡す",
        parameter: "品物",
        enumeration: "鍵の種類",
        value: "金の鍵",
        speaker: "花子",
        metadata: "口調",
        input: "名前",
    },
    Names {
        condition: "کلید_دارد",
        effect: "می\u{200c}دهد",
        parameter: "چیز",
        enumeration: "کلیدها",
        value: "طلایی",
        speaker: "مینا",
        metadata: "لحن",
        input: "نام",
    },
    Names {
        condition: "चाबी_है",
        effect: "दे_दो",
        parameter: "वस्तु",
        enumeration: "चाबियाँ",
        value: "सुनहरी",
        speaker: "हिन्दी",
        metadata: "स्वर",
        input: "हिन्दी_नाम",
    },
];

#[test]
fn names_in_any_script_play_from_source() {
    for names in SCRIPTS {
        let Names {
            condition,
            effect,
            parameter,
            enumeration,
            value,
            speaker,
            metadata,
            input,
        } = names;
        let temp = TempDir::new().expect("tempdir");
        let parameters =
            format!(r#""params": [{{"name": "{parameter}", "type": "enum:{enumeration}"}}]"#);
        let schema = write_file(
            temp.path(),
            "schema.json",
            &format!(
                r#"{{
  "schema_version": 1,
  "types": {{"{enumeration}": {{"kind": "enum", "values": ["{value}"]}}}},
  "speakers": {{"{speaker}": {{}}}},
  "inputs": {{"{input}": {{"type": "string"}}}},
  "conditions": {{"{condition}": {{{parameters}}}}},
  "effects": {{"{effect}": {{"modes": ["immediate"], {parameters}}}}},
  "metadata": {{"{metadata}": {{"type": "enum:{enumeration}", "targets": ["line"]}}}}
}}"#
            ),
        );
        let source = write_recite(
            temp.path(),
            "dialogue.recite",
            &format!(
                ":: start default speaker={speaker}\n\
                 :if {condition}({value})\n  \
                   > {metadata}={value} @unlocked\n    Open, {{{input}}}.\n  \
                   ! immediate {effect}({parameter}={value})\n\
                 -> END\n"
            ),
        );
        let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", Some(&schema));
        let fixture = write_file(
            temp.path(),
            "fixture.toml",
            &format!(
                "[conditions]\n\"{condition}({value})\" = true\n\n\
                 [interpolation_values]\n\"{input}\" = {{ string = \"Ada\" }}\n"
            ),
        );
        let play = |command: &str| {
            run(recite()
                .args([command, "--block", "start"])
                .arg(&asset)
                .arg("--fixture")
                .arg(&fixture))
        };
        let played = play("run");
        played.assert_success().assert_stderr("");
        played.assert_stdout_contains("Open, Ada.  unlocked");
        played.assert_stdout_contains(&format!("{condition}({value})  true"));
        played.assert_stdout_contains(&format!("{effect}({value})"));
        let traced = play("trace");
        for name in [condition, effect, value, speaker, metadata] {
            traced.assert_stdout_contains(name);
        }
    }
}

#[test]
fn a_schema_says_what_is_wrong_with_a_name() {
    let source = ":: start default\n> @greeting\n  Hello.\n-> END\n";
    for (name, message, help) in [
        (
            "cle\u{301}",
            "condition name `cle\u{301}` is stored in an unusual form, so it may not match the same name elsewhere",
            Some("type it again as `clé`, which looks the same"),
        ),
        (
            "鍵（",
            "condition name has a full-width '（'",
            Some("use `(`"),
        ),
        ("鍵 ", "condition name can't have ' ' there", None),
        (
            "鍵\\u200b",
            "condition name can't have '\\u{200b}' there",
            None,
        ),
    ] {
        let temp = TempDir::new().expect("tempdir");
        let schema = write_file(
            temp.path(),
            "schema.json",
            &format!(r#"{{"schema_version": 1, "conditions": {{"{name}": {{}}}}}}"#),
        );
        let scene = write_recite(temp.path(), "scene.recite", source);
        let output = run(recite()
            .arg("validate")
            .arg(&scene)
            .arg("--schema")
            .arg(&schema));
        output.assert_failure();
        output.assert_stderr_contains(message);
        if let Some(help) = help {
            output.assert_stderr_contains(help);
        }
    }
}

#[test]
fn a_translation_keeps_a_placeholder_in_any_script() {
    let source = ":: start default\n> @greeting\n  Привет, {имя}.\n-> END\n";
    for (translation, accepted) in [("Hello, {имя}.", true), ("Hello, {name}.", false)] {
        let temp = TempDir::new().expect("tempdir");
        let source = write_recite(temp.path(), "dialogue.recite", source);
        let asset = compile_project_asset(temp.path(), &source, "dialogue.recitec", None);
        write_file(
            temp.path(),
            "en.po",
            &format!(
                "msgid \"\"\nmsgstr \"\"\n\"Language: en\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n\
                 msgctxt \"greeting\"\nmsgid \"Привет, {{имя}}.\"\nmsgstr \"{translation}\"\n"
            ),
        );
        let fixture = write_file(
            temp.path(),
            "fixture.toml",
            "[dialogue]\nlocale = \"en\"\n\n[dialogue.catalogs]\nen = [\"en.po\"]\n\n\
             [interpolation_values]\n\"имя\" = { string = \"Ada\" }\n",
        );
        let output = run(recite()
            .args(["run", "--block", "start"])
            .arg(&asset)
            .arg("--fixture")
            .arg(&fixture));
        if accepted {
            output.assert_success().assert_stderr("");
            output.assert_stdout_contains("Hello, Ada.");
        } else {
            output.assert_failure();
            output.assert_stderr_contains("{имя}");
        }
    }
}

#[test]
fn a_declared_tag_in_any_script_reaches_the_game_and_its_translations() {
    let temp = TempDir::new().expect("tempdir");
    for folder in ["scenes", "locales"] {
        std::fs::create_dir(temp.path().join(folder)).expect("project folder");
    }
    write_file(
        temp.path(),
        "recite.project.toml",
        "format_version = 1\n\n[project]\ncontent_set = \"tags\"\nschema = \"schema.json\"\n\n\
         [discovery]\nsource_roots = [\"scenes\"]\ncatalogs = [\"locales/*.po\"]\n",
    );
    let schema = write_file(
        temp.path(),
        "schema.json",
        r#"{"schema_version": 1, "markup": {"強調": {"requires_closing": true, "translatable": true}}}"#,
    );
    let source = write_recite(
        temp.path(),
        "scenes/start.recite",
        ":: start default\n> @wait\n  [強調]待って[/強調][注]\\[笑\\]\n-> END\n",
    );
    let asset = compile_project_asset(temp.path(), &source, "start.recitec", Some(&schema));
    let fixture = write_file(temp.path(), "fixture.toml", "[conditions]\n");
    let played = run(recite()
        .args(["run", "--block", "start"])
        .arg(&asset)
        .arg("--fixture")
        .arg(&fixture));
    played.assert_success().assert_stderr("");
    played.assert_stdout_contains(r"[強調]待って[/強調][注]\[笑\]");

    for (translation, accepted) in [("[強調]Wait[/強調]", true), ("Wait", false)] {
        write_file(
            temp.path(),
            "locales/en.po",
            &format!(
                "msgid \"\"\nmsgstr \"\"\n\"Language: en\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\n\
                 msgctxt \"wait\"\nmsgid \"[強調]待って[/強調][注]\\\\[笑\\\\]\"\nmsgstr \"{translation}\"\n"
            ),
        );
        let status = run(recite().args(["catalog", "status"]).arg(temp.path()));
        if accepted {
            status.assert_success().assert_stderr("");
        } else {
            status.assert_failure();
            status.assert_stderr_contains("強調");
        }
    }
}
