#![cfg(test)]

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::support;
use support::*;

const MARK: &str = "\u{feff}";
const FILES: [(&str, &str); 5] = [
    (
        "recite.project.toml",
        "format_version = 1\n\n[project]\nschema = \"schema.json\"\n\n[discovery]\ncatalogs = [\"*.po\"]\nfixtures = [\"tests/*.toml\"]\n\n[[scenes]]\nid = \"inn\"\nasset = \"build/inn.recitec\"\nblock = \"start\"\nparticipants = [\"mara\"]\n",
    ),
    (
        "schema.json",
        r#"{"schema_version": 1, "speakers": {"mara": {}}}"#,
    ),
    (
        "inn.recite",
        ":: start default\n> speaker=mara @desk_greeting\n    Hello there.\n-> supper\n\n:: supper\n> @stew\n    Stew?\n-> END\n",
    ),
    (
        "fr.po",
        "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\nmsgctxt \"desk_greeting\"\nmsgid \"Hello there.\"\nmsgstr \"Bonjour.\"\n",
    ),
    ("tests/inn.toml", "[dialogue]\nscene = \"inn\"\n"),
];

fn project(mark: &str) -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    for (path, text) in FILES {
        write_file(temp.path(), path, &format!("{mark}{text}"));
    }
    temp
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).expect("project file")
}

/// Each command does the same with and without marks, and what it saves keeps the mark it had.
#[test]
fn commands_ignore_a_mark_and_keep_it_when_they_save() {
    let (plain, marked) = (project(""), project(MARK));
    for arguments in [
        &["fmt", "--check"][..],
        &["fmt"],
        &["validate"],
        &["compile"],
        &["project", "validate"],
        &["id", "rename", "@desk_greeting", "front_desk"],
        &["block", "rename", "supper", "dinner"],
        &["block", "rename", "start", "arrival"],
        &["extract", "--output", "out.pot"],
        &["catalog", "refresh"],
        &["compile"],
        &["coverage"],
        &["id", "check"],
    ] {
        let outcome = |project: &TempDir| {
            let output = run(recite().current_dir(project.path()).args(arguments));
            let root = project.path().to_string_lossy().into_owned();
            // Compiling prints how long it took.
            let shown = match arguments {
                ["compile"] => String::new(),
                _ => (stdout(&output) + &stderr(&output)).replace(&root, ""),
            };
            (output.status.code(), shown)
        };
        let expected = outcome(&plain);
        assert_eq!(outcome(&marked), expected, "{arguments:?}");
        assert!(
            expected.0 == Some(0) || arguments == ["fmt", "--check"],
            "{arguments:?}: {expected:?}"
        );
        for (path, _) in FILES {
            assert_eq!(
                read(marked.path(), path),
                format!("{MARK}{}", read(plain.path(), path)),
                "{arguments:?}: {path}"
            );
        }
    }
    for (path, text) in FILES {
        let changes = matches!(path, "recite.project.toml" | "inn.recite" | "fr.po");
        assert_eq!(read(plain.path(), path) != text, changes, "{path}");
    }
}
