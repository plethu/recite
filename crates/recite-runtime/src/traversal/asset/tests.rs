use recite_core::compiled::{
    BlockLookupEntry, BlockLookupTable, CompiledDialogue, FlatDialogue, encode_compiled_dialogue,
};

use super::*;

#[test]
fn runtime_block_resolution_reads_owned_and_flat_assets() {
    let converted =
        include_bytes!("../../../../../tests/support/literal_brackets_0_3_1.flat.recitec");
    let owned = FlatDialogue::read(converted)
        .unwrap()
        .materialize_dialogue()
        .unwrap();
    let encoded = encode_compiled_dialogue(&owned).unwrap();
    let flat = FlatDialogue::read(&encoded).unwrap();
    let id = owned.blocks[0].id.as_str();
    let expected = AssetView::new(&owned).unwrap().lookup_block(id).unwrap();

    assert_eq!(lookup_block((&flat).into(), id).unwrap(), expected);
    assert!(matches!(
        lookup_block((&flat).into(), "missing"),
        Err(DialogueError::UnknownBlock { .. })
    ));

    let mut malformed = owned.into_payload();
    let id = malformed.blocks[0].id.clone();
    malformed.block_lookup = BlockLookupTable::default();
    let incomplete = CompiledDialogue::new(malformed);
    assert!(matches!(
        crate::start_scene(&incomplete, Some(id.as_str())),
        Err(DialogueError::MalformedCompiledAsset { .. })
    ));

    let mut malformed = incomplete.into_payload();
    malformed.block_lookup = BlockLookupTable::new(vec![BlockLookupEntry {
        id: id.clone(),
        index: BlockIndex::new(u32::MAX),
    }])
    .unwrap();
    let malformed = CompiledDialogue::new(malformed);
    let error = AssetView::new(&malformed)
        .unwrap()
        .lookup_block(id.as_str())
        .unwrap_err();
    assert!(
        matches!(error, DialogueError::MalformedCompiledAsset { reason } if reason == "block index 4294967295 is out of range")
    );
}
