use super::StructuredCommand;
use super::errors::{
    ErrorCategory, ErrorCode, ErrorDetails, ErrorDetailsDiscriminants, ErrorOperation, LineDetails,
    PromptDetails,
};
use crate::args::Cli;
use clap::CommandFactory;
use serde::Serialize;
use std::fmt::Write as _;
use std::{fs, path::Path};
use strum::IntoEnumIterator;

fn names<T: Serialize>(variants: impl Iterator<Item = T>) -> Vec<String> {
    variants
        .map(|variant| {
            let serde_json::Value::String(name) = serde_json::to_value(variant).expect("wire enum")
            else {
                panic!("wire vocabulary must be strings");
            };
            name
        })
        .collect()
}

#[test]
fn error_vocabulary_projections_are_current() {
    // The editors expose finite dialogue commands and watch, not import, prose or
    // schema export. Dispatch is an unreachable CLI routing fallback.
    let vocabularies = [
        ("errorCategories", names(ErrorCategory::iter())),
        (
            "errorCodes",
            names(ErrorCode::iter().filter(|code| {
                !matches!(
                    code,
                    ErrorCode::Import
                        | ErrorCode::ImportJson
                        | ErrorCode::ImportInputsMissing
                        | ErrorCode::ImportFormatUnknown
                        | ErrorCode::ImportFormatsMixed
                        | ErrorCode::ImportPathNotUtf8
                        | ErrorCode::ImportInputRepeated
                        | ErrorCode::ImportDestinationShared
                )
            })),
        ),
        (
            "operations",
            names(ErrorOperation::iter().filter(|operation| {
                !matches!(
                    operation,
                    ErrorOperation::ExportSchema
                        | ErrorOperation::CheckProse
                        | ErrorOperation::Import
                        | ErrorOperation::Dispatch
                )
            })),
        ),
    ];
    let mut js =
        "// Generated from CLI error enums; update with `just editor protocol`.\n".to_owned();
    let mut lua =
        "-- Generated from CLI error enums; update with `just editor protocol`.\nreturn {\n"
            .to_owned();
    for (name, values) in vocabularies {
        let _ = writeln!(js, "export const {name} = new Set([");
        let _ = writeln!(lua, "  {name} = {{");
        for value in values {
            let quoted = serde_json::to_string(&value).expect("wire name");
            let _ = writeln!(js, "  {quoted},");
            let _ = writeln!(lua, "    [{quoted}] = true,");
        }
        js.push_str("]);\n");
        lua.push_str("  },\n");
    }
    lua.push_str("}\n");
    let samples = ErrorDetailsDiscriminants::iter()
        .map(detail_sample)
        .collect::<Vec<_>>();
    let mut samples = serde_json::to_string_pretty(&samples).expect("detail samples");
    samples.push('\n');
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (relative, expected) in [
        ("editors/vscode/src/error-vocabulary.generated.js", js),
        ("editors/recite-neovim/lua/recite_error_vocabulary.lua", lua),
        ("tests/editor-protocol/error-details.json", samples),
    ] {
        let path = root.join(relative);
        if std::env::var_os("RECITE_UPDATE_PROTOCOL").is_some_and(|value| value == "1") {
            fs::write(&path, &expected).expect("write generated vocabulary");
        }
        assert_eq!(
            fs::read_to_string(&path).expect("read generated vocabulary"),
            expected,
            "{relative} is stale; run `just editor protocol`"
        );
    }
}

/// One value of each kind of error detail, for the editors' tests to check that they accept it.
fn prompt_sample() -> PromptDetails {
    PromptDetails {
        at: LineDetails {
            file: "src/bounty.recite".to_owned(),
            line: 14,
        },
        choices: vec!["accept".to_owned(), "later".to_owned()],
    }
}

fn detail_sample(kind: ErrorDetailsDiscriminants) -> ErrorDetails {
    let prompt_keys = vec!["line-id".to_owned(), "block".to_owned()];
    match kind {
        ErrorDetailsDiscriminants::FixtureChoice => ErrorDetails::FixtureChoice {
            choice: "absent".to_owned(),
            prompt_keys,
        },
        ErrorDetailsDiscriminants::FixtureChoiceIndex => ErrorDetails::FixtureChoiceIndex {
            index: 4,
            choice_count: 2,
            prompt_keys,
        },
        ErrorDetailsDiscriminants::AmbiguousFixture => ErrorDetails::AmbiguousFixture {
            block: "start".to_owned(),
            prompt_count: 3,
        },
        ErrorDetailsDiscriminants::MissingFixtureChoice => {
            ErrorDetails::MissingFixtureChoice { prompt_keys }
        }
        ErrorDetailsDiscriminants::FixtureConditionValuesUsedUp => {
            ErrorDetails::FixtureConditionValuesUsedUp {
                query: "asked(mill)".to_owned(),
                listed: 2,
            }
        }
        ErrorDetailsDiscriminants::FixtureChoicesUsedUp => ErrorDetails::FixtureChoicesUsedUp {
            key: "captain_hub".to_owned(),
            listed: 1,
        },
        ErrorDetailsDiscriminants::FixtureReplyNotOffered => ErrorDetails::FixtureReplyNotOffered {
            prompt: prompt_sample(),
            reply: "leave".to_owned(),
            offered_at: Some(LineDetails {
                file: "src/bounty.recite".to_owned(),
                line: 22,
            }),
        },
        ErrorDetailsDiscriminants::FixtureReplyUnavailable => {
            ErrorDetails::FixtureReplyUnavailable {
                prompt: prompt_sample(),
                reply: "accept".to_owned(),
            }
        }
        ErrorDetailsDiscriminants::FixtureRepliesUsedUp => ErrorDetails::FixtureRepliesUsedUp {
            prompt: prompt_sample(),
            listed: 1,
        },
        ErrorDetailsDiscriminants::FixtureRepliesLeftOver => ErrorDetails::FixtureRepliesLeftOver {
            replies: vec!["leave".to_owned(), "leave".to_owned()],
        },
        ErrorDetailsDiscriminants::BlockingEffect => ErrorDetails::BlockingEffect {
            effect: "wait".to_owned(),
        },
        ErrorDetailsDiscriminants::Locale => ErrorDetails::Locale {
            field: "dialogue.locale",
            locale: "bad locale".to_owned(),
        },
        ErrorDetailsDiscriminants::CatalogSpec => ErrorDetails::CatalogSpec {
            spec: "catalog.po".to_owned(),
        },
        ErrorDetailsDiscriminants::Watch => ErrorDetails::Watch { kind: "discovery" },
        ErrorDetailsDiscriminants::WatchTarget => ErrorDetails::WatchTarget {
            kind: "aliases_input",
            target: "game".to_owned(),
        },
    }
}

/// The clap leaf command paths, space-joined (`schema export`).
fn command_paths(command: &clap::Command, prefix: &str, paths: &mut Vec<String>) {
    for sub in command.get_subcommands() {
        let path = if prefix.is_empty() {
            sub.get_name().to_owned()
        } else {
            format!("{prefix} {}", sub.get_name())
        };
        if sub.has_subcommands() {
            command_paths(sub, &path, paths);
        } else {
            paths.push(path);
        }
    }
}

#[test]
fn structured_command_wire_names_are_real_command_paths() {
    // The wire `command` is what a caller typed, so it must resolve in the clap tree. This catches
    // a rename of a command that forgets its structured name, and a typo in a new one.
    let mut paths = Vec::new();
    command_paths(&Cli::command(), "", &mut paths);
    for command in StructuredCommand::iter() {
        assert!(
            paths.iter().any(|path| path == command.wire_name()),
            "{command:?} wire name {:?} is not a CLI command path; commands: {paths:?}",
            command.wire_name()
        );
    }
}

#[test]
fn structured_commands_have_distinct_wire_names_and_operations() {
    let wire_names = StructuredCommand::iter()
        .map(StructuredCommand::wire_name)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(wire_names.len(), StructuredCommand::iter().count());
    let operations = names(StructuredCommand::iter().map(StructuredCommand::operation));
    let distinct = operations.iter().collect::<std::collections::BTreeSet<_>>();
    assert_eq!(distinct.len(), operations.len());
}
