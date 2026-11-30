use super::*;
use recite_core::compiled::{CompiledArgument, SchemaFingerprint, canonical_source_fingerprint};
use recite_runtime::snapshot::DialogueSchemaFingerprintSnapshot;

#[test]
fn independent_equal_assets_accept_live_sessions_but_forged_sources_do_not() {
    let source = ":: start default\n> @ffee6p8\n  Café.\n-> END\n";
    let first = compile_asset("dialogue/start.recite", source);
    let second = compile_asset("dialogue/start.recite", source);
    assert!(!std::ptr::eq(
        first.sources.as_ptr(),
        second.sources.as_ptr()
    ));
    let mut session = start_scene(&first, None).expect("session");
    let mut expected = session.clone();
    assert_eq!(next(&second, &mut session), next(&first, &mut expected));
    assert_eq!(
        snapshot_session(&first, &session).expect("session snapshots"),
        snapshot_session(&first, &expected).expect("session snapshots")
    );
    let mut forged = snapshot_session(&first, &session).expect("session snapshots");
    forged.sources[0].path = "forged.recite".into();
    assert!(matches!(
        restore_session(&first, forged),
        Err(DialogueSessionSnapshotError::Runtime(
            DialogueError::AssetContentMismatch {
                difference: AssetContentDifference::SourceFingerprints,
                ..
            }
        ))
    ));
    let mut payload = first.clone().into_payload();
    payload.sources[0].fingerprint = canonical_source_fingerprint("changed");
    let changed = recite_core::compiled::CompiledDialogue::new(payload);
    assert!(matches!(
        next(&changed, &mut session),
        Err(DialogueError::AssetContentMismatch { .. })
    ));
}

#[test]
fn identity_checks_preserve_error_precedence_for_uncached_foreign_assets() {
    let asset = compile_asset(
        "dialogue/start.recite",
        ":: start default\n> @ffee6p8\n  Start.\n-> END\n",
    );
    let session = start_scene(&asset, None).expect("session");
    let mut malformed = asset.clone().into_payload();
    malformed.blocks[0].statements.len = u32::MAX;
    let invalid = recite_core::compiled::CompiledDialogue::new(malformed.clone());
    assert!(matches!(
        next(&invalid, &mut session.clone()),
        Err(DialogueError::MalformedCompiledAsset { .. })
    ));
    malformed.sources[0].fingerprint = canonical_source_fingerprint("changed");
    let invalid_sources = recite_core::compiled::CompiledDialogue::new(malformed.clone());
    assert!(matches!(
        next(&invalid_sources, &mut session.clone()),
        Err(DialogueError::AssetContentMismatch {
            difference: AssetContentDifference::SourceFingerprints,
            ..
        })
    ));
    malformed.header.asset_id = recite_core::compiled::CompiledAssetId::new("other").expect("id");
    let invalid_header = recite_core::compiled::CompiledDialogue::new(malformed);
    assert!(matches!(
        next(&invalid_header, &mut session.clone()),
        Err(DialogueError::AssetMismatch { .. })
    ));
    let mut changed = asset.clone().into_payload();
    changed.lines[0].source_text = "Different.".into();
    changed.lines[0].authored_source_text = "Different.".into();
    let changed = recite_core::compiled::CompiledDialogue::new(changed);
    assert!(matches!(
        next(&changed, &mut session.clone()),
        Err(DialogueError::AssetContentMismatch {
            difference: AssetContentDifference::CompiledPayload,
            ..
        })
    ));
}

#[test]
fn same_id_different_asset_content_is_rejected() {
    let first = compile_asset_with_id(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @swec1vj\n",
            "  First.\n",
            "-> END\n",
        ),
        "dialogue/same.recitec",
    );
    let second = compile_asset_with_id(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @xmyhfpm\n",
            "  Changed.\n",
            "-> END\n",
        ),
        "dialogue/same.recitec",
    );
    let session = start_scene(&first, None).expect("starts");

    assert!(matches!(
        restore_session(
            &second,
            snapshot_session(&first, &session).expect("session snapshots")
        ),
        Err(DialogueSessionSnapshotError::Runtime(
            DialogueError::AssetContentMismatch { .. }
        ))
    ));
}

#[test]
fn same_header_different_compiled_payload_is_rejected() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "! deferred grant_item(original_item)\n",
            "> @swec1vj\n",
            "  Start.\n",
            "-> END\n",
        ),
    );
    let mut session = start_scene(&asset, None).expect("starts");
    next(&asset, &mut session).expect("collects deferred effect and emits line");
    let snapshot = snapshot_session(&asset, &session).expect("session snapshots");

    let mut modified = asset.clone().into_payload();
    modified.effects[0].args[0] = CompiledArgument::Identifier("changed_item".to_owned());
    let modified = recite_core::compiled::CompiledDialogue::new(modified);

    assert_eq!(asset.header, modified.header);
    assert_eq!(asset.sources, modified.sources);
    assert!(matches!(
        restore_session(&modified, snapshot),
        Err(DialogueSessionSnapshotError::Runtime(
            DialogueError::AssetContentMismatch {
                difference: AssetContentDifference::CompiledPayload,
                ..
            }
        ))
    ));
}

#[test]
fn schema_fingerprint_mismatch_returns_structured_error() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @swec1vj\n",
            "  Start.\n",
            "-> END\n",
        ),
    );
    let session = start_scene(&asset, None).expect("starts");
    let mut incompatible_asset = asset.clone().into_payload();
    incompatible_asset.header.schema_fingerprint =
        SchemaFingerprint::Fingerprint(canonical_source_fingerprint("different schema"));
    incompatible_asset.header.compiler_version =
        recite_core::compiled::CompilerVersion::new("0.0.2").expect("valid compiler version");
    let incompatible_asset = recite_core::compiled::CompiledDialogue::new(incompatible_asset);

    let error = restore_session(
        &incompatible_asset,
        snapshot_session(&asset, &session).expect("session snapshots"),
    )
    .expect_err("schema mismatch is rejected");
    let DialogueSessionSnapshotError::SchemaMismatch {
        asset_id,
        expected_schema_fingerprint,
        actual_schema_fingerprint,
    } = error
    else {
        panic!("expected a structured schema mismatch");
    };
    assert_eq!(asset_id, "dialogue/main.recitec");
    assert_eq!(
        expected_schema_fingerprint,
        DialogueSchemaFingerprintSnapshot::NoSchema
    );
    assert!(matches!(
        actual_schema_fingerprint,
        DialogueSchemaFingerprintSnapshot::Fingerprint(_)
    ));
}

#[test]
fn mismatched_asset_identity_returns_structured_error() {
    let first = compile_asset_with_id(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @b2bd2g0\n",
            "  Start.\n",
            "-> END\n",
        ),
        "dialogue/first.recitec",
    );
    let second = compile_asset_with_id(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @tfaegkh\n",
            "  Start.\n",
            "-> END\n",
        ),
        "dialogue/second.recitec",
    );
    let session = start_scene(&first, None).expect("starts");

    assert!(matches!(
        restore_session(
            &second,
            snapshot_session(&first, &session).expect("session snapshots")
        ),
        Err(DialogueSessionSnapshotError::Runtime(
            DialogueError::AssetMismatch { .. }
        ))
    ));
}

#[test]
fn mismatched_asset_version_returns_structured_error() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @dsg2kyc\n",
            "  Start.\n",
            "-> END\n",
        ),
    );
    let session = start_scene(&asset, None).expect("starts");
    let mut snapshot = snapshot_session(&asset, &session).expect("session snapshots");
    snapshot.asset_format_version = 99;

    assert!(matches!(
        restore_session(&asset, snapshot),
        Err(DialogueSessionSnapshotError::Runtime(
            DialogueError::AssetMismatch {
                expected_format_version: 99,
                actual_format_version: 0,
                ..
            }
        ))
    ));
}

#[test]
fn unsupported_session_snapshot_formats_are_rejected() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @dezgqpr\n",
            "  Start.\n",
            "-> END\n",
        ),
    );
    let session = start_scene(&asset, None).expect("starts");
    for snapshot_format_version in [0, 2] {
        let mut snapshot = snapshot_session(&asset, &session).expect("session snapshots");
        snapshot.snapshot_format_version = snapshot_format_version;

        assert_eq!(
            restore_session(&asset, snapshot),
            Err(DialogueSessionSnapshotError::UnsupportedFormat {
                snapshot_format_version,
            })
        );
    }
}

#[test]
fn unsupported_messagepack_snapshot_formats_are_rejected_before_shape_decode() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @ne6f8tc\n",
            "  Start.\n",
            "-> END\n",
        ),
    );
    for snapshot_format_version in [0, 2] {
        let bytes = rmp_serde::to_vec(&[snapshot_format_version])
            .expect("encodes unsupported compact prefix");

        assert_eq!(
            decode_session_messagepack(&asset, &bytes),
            Err(DialogueSessionSnapshotError::UnsupportedFormat {
                snapshot_format_version,
            })
        );
    }
}

#[test]
fn messagepack_snapshot_without_payload_fingerprint_is_rejected() {
    let asset = compile_asset(
        "dialogue/start.recite",
        concat!(
            ":: start default\n",
            "> @kexm0g2\n",
            "  Start.\n",
            "-> END\n",
        ),
    );
    let session = start_scene(&asset, None).expect("starts");
    let mut snapshot =
        serde_json::to_value(snapshot_session(&asset, &session).expect("session snapshots"))
            .expect("serializes snapshot");
    let fields = snapshot
        .as_object_mut()
        .expect("snapshot serializes as a map");
    assert!(fields.remove("compiled_payload_fingerprint").is_some());
    let bytes =
        rmp_serde::to_vec_named(&snapshot).expect("encodes snapshot without payload fingerprint");

    let error = decode_session_messagepack(&asset, &bytes).expect_err("missing fingerprint");
    assert!(matches!(
        error,
        DialogueSessionSnapshotError::DecodeFailed { .. }
    ));
}

#[test]
fn asset_content_mismatches_name_the_first_differing_header_field() {
    use recite_core::compiled::{CompiledDialogue, CompilerVersion, SourceMapId};

    let asset = compile_asset(
        "dialogue/start.recite",
        ":: start default\n> @ffee6p8\n  Start.\n-> END\n",
    );
    let session = start_scene(&asset, None).expect("session");
    let changed_header = |change: &dyn Fn(&mut recite_core::compiled::CompiledAssetHeader)| {
        let mut payload = asset.clone().into_payload();
        change(&mut payload.header);
        CompiledDialogue::new(payload)
    };
    let compiler = changed_header(&|header| {
        header.compiler_version = CompilerVersion::new("9.9.9").expect("version");
    });
    let source_map = changed_header(&|header| {
        header.source_map_id = SourceMapId::new("other-source-map").expect("id");
    });
    let schema = changed_header(&|header| {
        header.schema_fingerprint =
            SchemaFingerprint::Fingerprint(canonical_source_fingerprint("schema"));
    });

    for (candidate, difference) in [
        (&compiler, AssetContentDifference::CompilerVersion),
        (&source_map, AssetContentDifference::SourceMap),
        (&schema, AssetContentDifference::SchemaFingerprint),
    ] {
        assert_eq!(
            next(candidate, &mut session.clone()),
            Err(DialogueError::AssetContentMismatch {
                asset_id: asset.header.asset_id.as_str().to_owned(),
                difference,
            })
        );
    }

    let snapshot = || snapshot_session(&asset, &session).expect("session snapshots");
    for (candidate, difference) in [
        (&compiler, AssetContentDifference::CompilerVersion),
        (&source_map, AssetContentDifference::SourceMap),
    ] {
        assert_eq!(
            restore_session(candidate, snapshot()),
            Err(DialogueSessionSnapshotError::Runtime(
                DialogueError::AssetContentMismatch {
                    asset_id: asset.header.asset_id.as_str().to_owned(),
                    difference,
                }
            ))
        );
    }
    assert!(matches!(
        restore_session(&schema, snapshot()),
        Err(DialogueSessionSnapshotError::SchemaMismatch { .. })
    ));
}
