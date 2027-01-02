use crate::support;

use recite_core::LocaleId;
use recite_core::schema::{ProducerFingerprint, ProducerFreshness, compare_producer_fingerprints};
use recite_godot::{ReciteDialogueAsset, ReciteDialogueDriver};
use recite_runtime::snapshot::{DialogueSchemaFingerprintSnapshot, DialogueSessionSnapshotError};

use support::{
    assert_deferred_effects, assert_effect, assert_line, assert_prompt_choice_ids, compile_asset,
    compile_bytes, must_ok, output_kinds, temp_asset_path,
};

#[test]
fn adapter_preflight_reports_stale_producer_content_without_host_scanning() {
    let expected = [ProducerFingerprint::new(
        "dialogue-schema",
        "adapter",
        "blake3",
        "expected",
    )];
    let actual = [{
        let mut fingerprint = expected[0].clone();
        fingerprint.value = "stale".to_owned();
        fingerprint
    }];
    assert!(matches!(
        compare_producer_fingerprints(&expected, &actual),
        ProducerFreshness::Mismatch { .. }
    ));
}

#[test]
fn loads_flat_bytes_and_runs_full_scene_flow() {
    let asset = compile_asset(
        "dialogue/full.recite",
        "dialogue/full.recitec",
        concat!(
            ":: start default\n",
            "> @ffee6p8\n",
            "  Hello.\n",
            "> @vmw0zj5\n",
            "  Choose.\n",
            "  ? @t3key0n\n",
            "    Work.\n",
            "    -> work\n",
            "  ? @yc305e7\n",
            "    Leave.\n",
            "    -> END\n",
            ":: work\n",
            "> @qx5xccq\n",
            "  Work waits.\n",
            "! immediate ping(work)\n",
            "! deferred remember(work)\n",
            "-> END\n",
        ),
    );
    let mut driver = ReciteDialogueDriver::new();

    let start_outputs =
        must_ok(driver.start(&asset, None, Some(&LocaleId::new("en-GB").expect("locale"))));
    assert_eq!(output_kinds(&start_outputs), ["line", "prompt"]);
    assert_line(&start_outputs[0], "ffee6p8", "Hello.");
    assert_prompt_choice_ids(&start_outputs[1], ["t3key0n", "yc305e7"]);

    let choice_outputs = must_ok(driver.select_choice("t3key0n"));
    assert_eq!(output_kinds(&choice_outputs), ["line", "effect", "end"]);
    assert_line(&choice_outputs[0], "qx5xccq", "Work waits.");
    assert_effect(&choice_outputs[1], "ping", "immediate");
    assert_deferred_effects(&choice_outputs[2], ["remember"]);
}

#[test]
fn loads_flat_from_path() {
    let bytes = compile_bytes(
        "dialogue/path.recite",
        "dialogue/path.recitec",
        concat!(
            ":: start default\n",
            "> @intro\n",
            "  Loaded from disk.\n",
            "-> END\n",
        ),
    );
    let path = temp_asset_path("recite-godot-load-path.recitec");
    if let Err(error) = std::fs::write(&path, &bytes) {
        panic!("failed to write test asset: {error}");
    }

    let asset = match ReciteDialogueAsset::load_from_path(&path) {
        Ok(asset) => asset,
        Err(error) => panic!("asset should load from path: {error}"),
    };
    let _ = std::fs::remove_file(&path);

    let mut driver = ReciteDialogueDriver::new();
    let outputs = must_ok(driver.start(&asset, None, None));
    assert_eq!(output_kinds(&outputs), ["line", "end"]);
    assert_line(&outputs[0], "intro", "Loaded from disk.");
}

#[test]
fn malformed_flat_bytes_use_contract_error_category() {
    let error = match ReciteDialogueAsset::load_from_bytes(b"RECITEF\0") {
        Ok(_) => panic!("malformed compiled bytes should fail"),
        Err(error) => error,
    };

    assert_eq!(error.code(), "asset_load_or_decode_error");
}

#[test]
fn schema_mismatch_uses_dedicated_adapter_error_category() {
    let error = recite_godot::AdapterError::from(DialogueSessionSnapshotError::SchemaMismatch {
        asset_id: "dialogue/main.recitec".to_owned(),
        expected_schema_fingerprint: DialogueSchemaFingerprintSnapshot::NoSchema,
        actual_schema_fingerprint: DialogueSchemaFingerprintSnapshot::NoSchema,
    });

    assert_eq!(error.code(), "schema_mismatch_error");
}

#[test]
fn a_retained_flat_asset_plays_after_the_caller_drops_its_bytes() {
    use recite_core::compiled::{decode_compiled_dialogue_messagepack, encode_compiled_dialogue};

    let legacy = include_bytes!("../../../tests/support/literal_brackets_0_3_1.recitec");
    let error = ReciteDialogueAsset::load_from_bytes(legacy).unwrap_err();
    assert!(error.message().contains("recite upgrade FILE.recitec"));
    let asset = {
        let compiled = decode_compiled_dialogue_messagepack(legacy).unwrap();
        let flat = encode_compiled_dialogue(&compiled).unwrap();
        ReciteDialogueAsset::load_from_bytes(&flat).unwrap()
    };
    let mut driver = ReciteDialogueDriver::new();
    let outputs = must_ok(driver.start(&asset, None, None));
    assert_line(&outputs[0], "note", r"Read \[sic\] now.");
}
