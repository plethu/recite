//! Writes the checked-in seed corpora: sources, compiled assets and saves
//! taken along runs of deterministic generated programs and the fixed asset.
//!
//! Run from the repository root:
//! `cargo run --manifest-path fuzz/Cargo.toml --bin seed-corpus`.

use std::fs;
use std::path::Path;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::{CompiledAssetId, CompilerVersion, SourceMapId};
use recite_runtime::{snapshot::encode_session_messagepack, start_scene};

const PROGRAMS: usize = 12;

/// `Plural-Forms` values from the gettext manual's language families, plus edge cases.
const PLURAL_RULES: [&str; 10] = [
    "nplurals=1; plural=0;",
    "nplurals=2; plural=(n != 1);",
    "nplurals=2; plural=(n > 1);",
    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n != 0 ? 1 : 2);",
    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "nplurals=4; plural=(n%100==1 ? 0 : n%100==2 ? 1 : n%100==3 || n%100==4 ? 2 : 3);",
    "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5);",
    "nplurals=2; plural=(n == 0 || 1 / 0);",
    "nplurals=2; plural=(n == 1 ? 3 : 1);",
];

fn main() {
    let root = Path::new("fuzz/corpus");
    for target in [
        "compiled_asset",
        "session_snapshot",
        "source",
        "plural_rule",
    ] {
        let directory = root.join(target);
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap_or_else(|error| panic!("{error}"));
    }
    let write = |target: &str, name: String, bytes: &[u8]| {
        fs::write(root.join(target).join(name), bytes).unwrap_or_else(|error| panic!("{error}"));
    };

    for (index, rule) in PLURAL_RULES.iter().enumerate() {
        // The target reads an eight-byte count before the rule.
        let input = [&21_i64.to_le_bytes()[..], rule.as_bytes()].concat();
        write("plural_rule", format!("rule-{index:02}.bin"), &input);
    }

    let mut programs = vec![vec![(
        "dialogue/main.recite".to_owned(),
        recite_fuzz::FIXED_SOURCE.to_owned(),
    )]];
    let mut runner = TestRunner::deterministic();
    for _ in 0..PROGRAMS {
        let tree = recite_testkit::program()
            .new_tree(&mut runner)
            .unwrap_or_else(|error| panic!("{error}"));
        programs.push(tree.current().sources());
    }

    for (index, sources) in programs.iter().enumerate() {
        // The source target reads one input as up to two files split at a NUL.
        let joined: Vec<&str> = sources.iter().map(|(_, source)| source.as_str()).collect();
        write(
            "source",
            format!("program-{index:02}.recite"),
            joined.join("\0").as_bytes(),
        );
        let Some(output) = compile_output(sources) else {
            panic!("seed program {index} compiles");
        };
        write(
            "compiled_asset",
            format!("program-{index:02}.recitec"),
            &output.messagepack,
        );
        // Saves at every boundary of one run, against this program's asset.
        let asset = output.dialogue;
        let Ok(mut session) = start_scene(&asset, None) else {
            continue;
        };
        let mut step = 0;
        recite_fuzz::play_with(&asset, &mut session, 24, &mut |session| {
            if let Ok(bytes) = encode_session_messagepack(&asset, session) {
                write(
                    "session_snapshot",
                    format!("program-{index:02}-save-{step:02}.bin"),
                    &bytes,
                );
            }
            step += 1;
        });
    }
}

fn compile_output(
    sources: &[(String, String)],
) -> Option<recite_compiler::compile::CompiledAssetOutput> {
    let schema = recite_fuzz::schema();
    CompileRequest::new(
        sources
            .iter()
            .map(|(path, source)| CompileInput::new(path.as_str(), source.as_str())),
        CompileOptions::new(
            CompilerVersion::new("0.0.1").ok()?,
            CompiledAssetId::new(recite_testkit::ASSET_ID).ok()?,
            SourceMapId::new("generated.recitec.map").ok()?,
            schema.canonical_fingerprint(),
        ),
        Some(schema),
    )
    .asset()
    .ok()?
    .asset
}
