use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::compiled::{
    BlockIndex, CompiledAssetId, CompiledDialogue, CompiledDivertTarget, CompiledStatementKind,
    SchemaFingerprint, SourceMapId, encode_compiled_dialogue,
};

use super::*;

#[test]
fn coverage_shares_only_valid_identical_dialogue_under_different_ids() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original.recitec");
    let other = dir.path().join("other.recitec");
    let asset = CompileRequest::new(
        [CompileInput::new(
            "two.recite",
            ":: first default\n-> END\n:: second\n-> END\n",
        )],
        CompileOptions::for_asset("original.recitec", SchemaFingerprint::NoSchema).unwrap(),
        None,
    )
    .asset()
    .unwrap()
    .asset
    .unwrap();
    std::fs::write(&path, asset.bytes).unwrap();
    let shared = SharedAsset::load(&path).unwrap();
    let mut payload = asset.dialogue.into_payload();
    payload.header.asset_id = CompiledAssetId::new("one/much/longer.recitec").unwrap();
    payload.header.source_map_id = SourceMapId::new("longer.map").unwrap();
    let bytes = encode_compiled_dialogue(&CompiledDialogue::new(payload.clone())).unwrap();
    std::fs::write(&other, &bytes).unwrap();
    assert!(shared.matches(&other));

    let mut dirty = bytes;
    dirty.push(0);
    std::fs::write(&other, dirty).unwrap();
    assert!(!shared.matches(&other));
    assert!(SharedAsset::load(&other).is_err());

    let mut changed_default = payload.clone();
    changed_default.default_block = BlockIndex::new(1);
    payload.statements[0].kind = CompiledStatementKind::Divert(CompiledDivertTarget::End);
    for changed in [changed_default, payload] {
        std::fs::write(
            &other,
            encode_compiled_dialogue(&CompiledDialogue::new(changed)).unwrap(),
        )
        .unwrap();
        assert!(!shared.matches(&other));
    }
}
