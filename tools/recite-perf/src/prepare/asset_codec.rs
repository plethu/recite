//! Adapt the current workload to the control compiler and loader.
use std::{fs, path::Path};

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let compiler = control.join("crates/recite-compiler/src/compile/api.rs");
    if !compiler.is_file() || fs::read_to_string(compiler)?.contains("pub fn asset_bytes(") {
        return Ok(());
    }
    for (relative, snippets) in CODEC_CALLS {
        let path = control.join(relative);
        if path.is_file() {
            rewrite_harness(&path, snippets, relative)?;
        }
    }
    Ok(())
}

type Snippet = (&'static str, &'static str, usize);

const CODEC_CALLS: &[(&str, &[Snippet])] = &[
    (
        "crates/recite-compiler/src/bench_support.rs",
        &[
            (
                "use crate::wire::{self, serialize_asset_bytes};",
                "use crate::wire::{self, serialize_messagepack};",
                1,
            ),
            (
                "serialize_asset_bytes(dialogue)",
                "serialize_messagepack(dialogue)",
                1,
            ),
        ],
    ),
    (
        "crates/recite-benchmarks/examples/compiler_allocations.rs",
        &[
            (
                r#"use recite_benchmarks::runtime_allocations::RuntimeAllocationStats;
use recite_core::compiled::FlatDialogue;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
"#,
                r#"use recite_benchmarks::runtime_allocations::RuntimeAllocationStats;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
"#,
                1,
            ),
            (
                r#"            fs::write(directory.join(format!("{stem}.recitec")), &asset.bytes)?;
"#,
                r#"            fs::write(
                directory.join(format!("{stem}.recitec")),
                &asset.messagepack,
            )?;
"#,
                1,
            ),
            (
                r#"        }
        let flat = FlatDialogue::read(&asset.bytes)?;
        let identity = flat.content_fingerprint();
        let asset_hash = blake3::Hash::from_slice(identity.digest().as_bytes())?;
        operations.push(serde_json::json!({
"#,
                r#"        }
        operations.push(serde_json::json!({
"#,
                1,
            ),
            (
                r#"            "asset_bytes": asset.bytes.len(),
            "asset_hash": asset_hash.to_hex().to_string(),
"#,
                r#"            "asset_bytes": asset.messagepack.len(),
            "asset_hash": blake3::hash(&asset.messagepack).to_hex().to_string(),
"#,
                1,
            ),
        ],
    ),
    (
        "crates/recite-benchmarks/src/memory_profiles/mod.rs",
        &[(
            "asset_bytes: compiled.asset().bytes.len(),",
            "asset_bytes: compiled.asset().messagepack.len(),",
            1,
        )],
    ),
    (
        "crates/recite-benchmarks/src/report/fixture.rs",
        &[(
            "counts.compiled_asset_bytes = Some(compiled.asset().bytes.len() as u64);",
            "counts.compiled_asset_bytes = Some(compiled.asset().messagepack.len() as u64);",
            1,
        )],
    ),
    (
        "crates/recite-benchmarks/src/report/project_root.rs",
        &[
            (
                "compiled::{FlatDialogue, project_source_candidates},",
                "compiled::{decode_compiled_dialogue_messagepack, project_source_candidates},",
                1,
            ),
            (
                r#"                    let dialogue = FlatDialogue::read(std::hint::black_box(&asset.bytes)).map_err(
                        |decode_error| {
                            error(format!(
                                "failed to decode compiled project asset: {decode_error}"
                            ))
                        },
                    )?;
"#,
                r#"                    let dialogue =
                        decode_compiled_dialogue_messagepack(std::hint::black_box(&asset.bytes))
                            .map_err(|decode_error| {
                                error(format!(
                                    "failed to decode compiled project asset: {decode_error}"
                                ))
                            })?;
"#,
                1,
            ),
            (
                r#"            let dialogue = FlatDialogue::read(&bytes)
                .and_then(|asset| asset.materialize_dialogue())
                .map_err(|decode_error| {
"#,
                r#"            let dialogue =
                decode_compiled_dialogue_messagepack(&bytes).map_err(|decode_error| {
"#,
                1,
            ),
        ],
    ),
    (
        "crates/recite-benchmarks/src/runtime.rs",
        &[
            (
                r#"use recite_adapter::LoadedDialogue;
use recite_core::compiled::DialogueRef;
"#,
                r#"use recite_core::compiled::CompiledDialogue;
"#,
                1,
            ),
            (
                "dialogue: LoadedDialogue,",
                "dialogue: CompiledDialogue,",
                1,
            ),
            (
                r#"            dialogue: LoadedDialogue::from_bytes(&compiled.asset().bytes)
                .map_err(|error| crate::error(error.to_string()))?,
"#,
                r#"            dialogue: compiled.asset().dialogue.clone(),
"#,
                1,
            ),
            (
                "asset: self.dialogue.dialogue(),",
                "asset: &self.dialogue,",
                1,
            ),
            ("asset: DialogueRef<'a>,", "asset: &'a CompiledDialogue,", 1),
        ],
    ),
    (
        "crates/recite-benchmarks/src/runtime_allocations/mod.rs",
        &[
            (
                "CompiledDialogue, FlatDialogue, canonical_compiled_dialogue_fingerprint,",
                "CompiledDialogue, canonical_compiled_dialogue_fingerprint, decode_compiled_dialogue_messagepack,",
                1,
            ),
            (
                r#"        FlatDialogue::read(&compiled.asset().bytes)
            .map_err(|error| crate::error(format!("invalid allocation-probe asset: {error}")))
"#,
                r#"        decode_compiled_dialogue_messagepack(&compiled.asset().messagepack)
            .map_err(|error| crate::error(format!("invalid allocation-probe asset: {error}")))
"#,
                1,
            ),
            (
                r#"        FlatDialogue::read(&compiled.asset().bytes)
            .map_err(|error| crate::error(error.to_string()))?
            .content_fingerprint()
            .digest()
            .as_bytes(),
"#,
                r#"        blake3::hash(&compiled.asset().messagepack).as_bytes(),
"#,
                1,
            ),
        ],
    ),
    (
        "tools/recite-perf/benches/support/import_project.rs",
        &[
            (
                r#"use recite_core::compiled::FlatDialogue;
"#,
                r#"use recite_core::compiled::{
    CompiledDialogue, decode_compiled_dialogue_messagepack,
};
"#,
                1,
            ),
            (
                r#"    let asset =
        FlatDialogue::read(&first).unwrap_or_else(|error| panic!("valid compiled asset: {error}"));
    let dialogue = asset
        .materialize_dialogue()
"#,
                r#"    let dialogue = decode_compiled_dialogue_messagepack(&first)
"#,
                1,
            ),
            (
                r#"    let fingerprint = asset
        .fingerprint_ignoring_asset_ids()
        .unwrap_or_else(|error| panic!("first scene tables: {error}"));
"#,
                r#"    let fingerprint = dialogue.content_fingerprint()
        .unwrap_or_else(|error| panic!("first scene identity: {error}"));
"#,
                1,
            ),
            (
                r#"        let scene = FlatDialogue::read(&bytes)
            .unwrap_or_else(|error| panic!("scene header and tables: {error}"));
        let header = scene.header();
        assert_eq!(header.asset_id(), format!("build/{name}"));
        assert_eq!(header.source_map_id(), format!("build/{name}.map"));
        assert_eq!(
            scene
                .fingerprint_ignoring_asset_ids()
"#,
                r#"        let scene = decode_compiled_dialogue_messagepack(&bytes)
            .unwrap_or_else(|error| panic!("scene header and tables: {error}"));
        assert_eq!(scene.header.asset_id.as_str(), format!("build/{name}"));
        assert_eq!(scene.header.source_map_id.as_str(), format!("build/{name}.map"));
        let mut payload = scene.into_payload();
        payload.header.asset_id = dialogue.header.asset_id.clone();
        payload.header.source_map_id = dialogue.header.source_map_id.clone();
        assert_eq!(
            CompiledDialogue::new(payload)
                .content_fingerprint()
"#,
                1,
            ),
        ],
    ),
    (
        "tools/recite-perf/benches/support/mod.rs",
        &[(
            "compiled(fixture).asset().bytes.clone()",
            "compiled(fixture).asset().messagepack.clone()",
            1,
        )],
    ),
    (
        "tools/recite-perf/benches/support/project_build.rs",
        &[(
            r#"    let dialogue = recite_core::compiled::FlatDialogue::read(candidate.bytes())
        .and_then(|asset| asset.materialize_dialogue())
"#,
            r#"    let dialogue = recite_core::compiled::decode_compiled_dialogue_messagepack(candidate.bytes())
"#,
            1,
        )],
    ),
    (
        "tools/recite-perf/benches/workflows.rs",
        &[
            (
                r#"use gungraun::{library_benchmark, library_benchmark_group, main};
use recite_adapter::LoadedDialogue;
use recite_benchmarks::compiler::{CompiledProject, CompilerProject, serialize_compiled_asset};
"#,
                r#"use gungraun::{library_benchmark, library_benchmark_group, main};
use recite_benchmarks::compiler::{CompiledProject, CompilerProject, serialize_compiled_asset};
"#,
                1,
            ),
            (
                r#"use recite_benchmarks::{BenchmarkFixture, BenchmarkScale};
use support::{
"#,
                r#"use recite_benchmarks::{BenchmarkFixture, BenchmarkScale};
use recite_core::compiled::{CompiledDialogue, decode_compiled_dialogue_messagepack};
use support::{
"#,
                1,
            ),
            (
                r#"fn decode(bytes: Vec<u8>) -> LoadedDialogue {
    black_box(
        LoadedDialogue::from_vec(bytes)
            .unwrap_or_else(|error| panic!("validated benchmark asset failed: {error}")),
    )
"#,
                r#"fn decode(bytes: Vec<u8>) -> (Vec<u8>, CompiledDialogue) {
    let result = decode_compiled_dialogue_messagepack(&bytes)
        .unwrap_or_else(|error| panic!("validated benchmark asset failed: {error}"));
    black_box((bytes, result))
"#,
                1,
            ),
        ],
    ),
];

#[cfg(test)]
mod tests;
