//! Formatting leaves canonical source alone and restores it from any scrambled layout.

use std::path::{Path, PathBuf};

use proptest::prelude::*;
use recite_core::Indent;
use recite_parser::format_source;
use recite_testkit::{Scramble, program, scramble};

/// Source roots whose files are written in the canonical layout. Grammar, editor and fuzz
/// fixtures that are deliberately compact or malformed live elsewhere.
const CANONICAL_ROOTS: [&str; 9] = [
    "fixtures/recite/valid",
    "fixtures/playground",
    "fixtures/realistic",
    "fixtures/synthetic",
    "examples",
    "crates/recite-bevy/examples",
    "Packages",
    "tests/ffi-header",
    "tests/godot-host",
];

const INDENTS: [Indent; 3] = [Indent::TwoSpaces, Indent::FourSpaces, Indent::Tab];

fn formatted(path: &str, source: &str, indent: Indent) -> Result<String, TestCaseError> {
    format_source(path, source, indent)
        .map(|formatted| formatted.text().to_owned())
        .map_err(|error| TestCaseError::fail(format!("{path}: {error:?}")))
}

/// Two-space `canonical` source with each level of nesting written as `indent`.
fn reindented(canonical: &str, indent: Indent) -> String {
    canonical
        .split_inclusive('\n')
        .map(|line| {
            let content = line.trim_start_matches(' ');
            indent.levels((line.len() - content.len()) / 2) + content
        })
        .collect()
}

/// `canonical`, written with two-space nesting, is in the canonical layout for `indent` once
/// re-indented, and formatting restores that from `scramble`.
fn assert_canonical_and_restored(
    path: &str,
    canonical: &str,
    scramble: &Scramble,
    indent: Indent,
) -> Result<(), TestCaseError> {
    let expected = reindented(canonical, indent);
    let unchanged = format_source(path, &expected, indent)
        .map_err(|error| TestCaseError::fail(format!("{path}: {error:?}")))?;
    prop_assert!(
        unchanged.is_unchanged(),
        "{path} is not canonical for {indent:?}: {:?}",
        unchanged.changes()
    );
    // Formatting refuses output that means something else, so matching the canonical text also
    // shows the scramble kept the meaning.
    let scrambled = scramble.apply(canonical);
    prop_assert_eq!(
        formatted(path, &scrambled, indent)?,
        scramble.line_endings(&expected),
        "{} scrambled as {:?} for {:?}:\n{}",
        path,
        scramble,
        indent,
        scrambled
    );
    Ok(())
}

proptest! {
    #[test]
    fn generated_programs_are_canonical_and_restored_from_any_layout(
        program in program(),
        scramble in scramble(),
        indent in prop::sample::select(&INDENTS[..]),
    ) {
        for (path, source) in program.sources() {
            assert_canonical_and_restored(&path, &source, &scramble, indent)?;
        }
    }
}

#[test]
fn every_canonical_source_in_the_repository_is_restored_from_a_scrambled_layout() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut sources = Vec::new();
    for directory in CANONICAL_ROOTS {
        let before = sources.len();
        collect_sources(&root.join(directory), &mut sources);
        assert!(sources.len() > before, "no sources under {directory}");
    }
    let scrambles = [
        Scramble {
            body_indents: vec![4, 1, 3],
            body_offset: 2,
            header_indent: 1,
            tabs: true,
            gap_width: 3,
            trailing_spaces: 2,
            blank_spaces: 2,
            extra_blank_lines: 2,
            crlf: true,
            final_newline: false,
        },
        Scramble {
            body_indents: vec![1],
            body_offset: 0,
            header_indent: 0,
            tabs: false,
            gap_width: 1,
            trailing_spaces: 1,
            blank_spaces: 0,
            extra_blank_lines: 1,
            crlf: false,
            final_newline: true,
        },
    ];
    for path in sources {
        let canonical = std::fs::read_to_string(&path).expect("source is UTF-8");
        let name = path.display().to_string();
        for (scramble, indent) in scrambles
            .iter()
            .flat_map(|scramble| INDENTS.map(|indent| (scramble, indent)))
        {
            if let Err(failure) = assert_canonical_and_restored(&name, &canonical, scramble, indent)
            {
                panic!("{failure}");
            }
        }
    }
}

fn collect_sources(directory: &Path, sources: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
    let mut entries: Vec<PathBuf> = entries
        .map(|entry| entry.expect("listable").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_sources(&path, sources);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "recite")
        {
            sources.push(path);
        }
    }
}
