//! Untrusted `.recitec` bytes: decoding never panics, a decoded asset
//! re-encodes to bytes that decode to the same asset, and starting, playing
//! and analysing it return errors rather than panicking.

#![no_main]

use libfuzzer_sys::fuzz_target;
use recite_core::compiled::{FlatDialogue, encode_compiled_dialogue};
use recite_runtime::{resume::analyze_save_impact, start_scene};

fuzz_target!(|data: &[u8]| {
    let Ok(flat) = FlatDialogue::read(data) else {
        return;
    };
    let asset = flat
        .materialize_dialogue()
        .unwrap_or_else(|error| panic!("validated asset materializes: {error}"));
    let encoded = encode_compiled_dialogue(&asset)
        .unwrap_or_else(|error| panic!("a decoded asset re-encodes: {error}"));
    let decoded = FlatDialogue::read(&encoded)
        .unwrap_or_else(|error| panic!("a re-encoded asset decodes: {error}"));
    assert_eq!(
        decoded.content_fingerprint(),
        flat.content_fingerprint(),
        "re-encoding changed the asset"
    );
    if let Ok(mut session) = start_scene(&flat, None) {
        recite_fuzz::play(&flat, &mut session, 32);
    }
    let _ = analyze_save_impact(&asset, &asset);
    let _ = analyze_save_impact(&asset, recite_fuzz::fixed_asset());
});
