use recite_adapter::{
    AdapterErrorKind, LoadedDialogue, RestoreOutcome, SessionDriver, StartRequest,
    host_output::HostCalls,
};
use recite_core::compiled::{FlatDialogue, LineIndex, encode_compiled_dialogue};
use recite_runtime::{
    DialogueEvent, EmptyDialogueContext, LocaleResolution, resume::ResumeOptions,
};

use crate::support::compiled;

const RELEASED: &[u8] = include_bytes!("../../../tests/support/literal_brackets_0_3_1.recitec");
const CONVERTED: &[u8] =
    include_bytes!("../../../tests/support/literal_brackets_0_3_1.flat.recitec");
const SAVE: &[u8] = include_bytes!("../../../tests/support/literal_brackets_0_3_1.save.bin");

#[test]
fn transferred_and_copied_assets_survive_a_move_and_the_original_owner() {
    fn assert_owned<T: Send + Sync + 'static>() {}
    assert_owned::<LoadedDialogue>();

    let original = FlatDialogue::read(CONVERTED)
        .unwrap()
        .materialize_dialogue()
        .unwrap();
    let bytes = encode_compiled_dialogue(&original).unwrap();
    let first = bytes.as_ptr().addr();
    let end = first + bytes.len();
    let copied = LoadedDialogue::from_bytes(&bytes).unwrap();
    let transferred = LoadedDialogue::from_vec(bytes).unwrap();
    let first_line = |asset: &LoadedDialogue| {
        asset
            .dialogue()
            .line(LineIndex::new(0))
            .unwrap()
            .interpolation
            .singular
            .decoded
            .as_ptr()
            .addr()
    };
    assert!((first..end).contains(&first_line(&transferred)));
    assert!(!(first..end).contains(&first_line(&copied)));

    let retained = transferred.clone();
    drop(transferred);
    for asset in [retained, copied] {
        assert_eq!(
            asset.content_fingerprint().unwrap(),
            original.content_fingerprint().unwrap()
        );
        assert!(!format!("{asset:?} {:?}", asset.dialogue()).contains("Read "));
        std::thread::spawn(move || {
            let mut driver = SessionDriver::new();
            let result = driver
                .restore(
                    &asset,
                    SAVE,
                    &ResumeOptions::new(),
                    &EmptyDialogueContext,
                    LocaleResolution::new(),
                )
                .unwrap();
            drop(asset);
            let RestoreOutcome::Resumed { output, .. } = result else {
                panic!("expected exact restore");
            };
            assert!(matches!(&output[0], DialogueEvent::Line(line)
                if line.id.as_str() == "note" && line.text == r"Read \[sic\] now."));
        })
        .join()
        .unwrap();
    }
}

#[test]
fn flat_ingress_reports_legacy_and_corruption_without_fallback() {
    let error = LoadedDialogue::from_bytes(RELEASED).unwrap_err();
    assert_eq!(error.kind(), AdapterErrorKind::AssetLoadOrDecode);
    assert!(error.message().contains("recite upgrade"));

    let original = FlatDialogue::read(CONVERTED)
        .unwrap()
        .materialize_dialogue()
        .unwrap();
    let mut bytes = encode_compiled_dialogue(&original).unwrap();
    bytes.pop();
    let error = LoadedDialogue::from_vec(bytes).unwrap_err();
    assert_eq!(error.kind(), AdapterErrorKind::AssetLoadOrDecode);
    assert!(error.message().contains("corrupt flat compiled asset"));
}

#[test]
fn host_inspection_keeps_legacy_call_order_and_wire_values() {
    let original = compiled(concat!(
        ":: start default\n",
        "! deferred remember(map, \"map\", 1, 1.25, true)\n",
        ":if ready(1) and ready(2)\n",
        "  ! immediate chime()\n",
        ":match mood(scout)\n",
        "  :case _\n",
        "    ! deferred remember(scout)\n",
        "> @prompt\n",
        "  Pick.\n",
        "  ? requires=(ready(3) or ready(4)) @leave\n",
        "    Leave.\n",
        "    -> END\n",
    ))
    .unwrap();
    let bytes = encode_compiled_dialogue(&original).unwrap();
    let owned = LoadedDialogue::new(original).unwrap();
    let flat = LoadedDialogue::from_vec(bytes).unwrap();
    let owned_calls = HostCalls::new(owned.dialogue()).unwrap();
    let flat_calls = HostCalls::new(flat.dialogue()).unwrap();
    assert_eq!(
        rmp_serde::to_vec_named(&flat_calls).unwrap(),
        rmp_serde::to_vec_named(&owned_calls).unwrap()
    );
    let calls = serde_json::to_value(flat_calls).unwrap();
    let conditions = calls["conditions"].as_array().unwrap();
    assert_eq!(
        conditions
            .iter()
            .map(|call| &call["args"][0]["value"])
            .collect::<Vec<_>>(),
        [
            &serde_json::json!("scout"),
            &serde_json::json!(4),
            &serde_json::json!(3),
            &serde_json::json!(2),
            &serde_json::json!(1)
        ]
    );
    assert_eq!(calls["effects"][0]["args"][0]["kind"], "identifier");
    assert_eq!(calls["effects"][0]["args"][1]["kind"], "string");
}

#[test]
fn a_driver_keeps_its_flat_asset_after_the_source_owner_is_dropped() {
    let original = FlatDialogue::read(CONVERTED)
        .unwrap()
        .materialize_dialogue()
        .unwrap();
    let flat = LoadedDialogue::from_vec(encode_compiled_dialogue(&original).unwrap()).unwrap();
    let mut driver = SessionDriver::new();
    driver.prepare(StartRequest::new(&flat)).unwrap();
    drop(flat);
    let output = driver
        .begin(&EmptyDialogueContext, LocaleResolution::new())
        .unwrap();
    assert!(matches!(&output[0], DialogueEvent::Line(line) if line.id.as_str() == "note"));
}
