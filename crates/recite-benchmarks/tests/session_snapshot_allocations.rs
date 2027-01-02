//! Encoding may allocate its result and bounded prompt state, not copies of history or sources.
#[path = "../benches/support/session_fixture.rs"]
mod session_fixture;

use allocation_counter::measure;
use recite_adapter::{SessionDriver, StartRequest};
use recite_runtime::{
    LocaleResolution,
    snapshot::{decode_session_messagepack, snapshot_session},
};

#[test]
fn encoding_allocates_only_the_output_buffer_and_bounded_prompt_state()
-> Result<(), Box<dyn std::error::Error>> {
    for sources in [1, 4_000] {
        for deferred in [false, true] {
            let (asset, choice) = session_fixture::load(deferred, sources)?;
            let asset = recite_adapter::LoadedDialogue::new(asset)?;
            for history in [0, 2_048] {
                let mut driver = SessionDriver::new();
                driver.start(
                    StartRequest::new(&asset),
                    &session_fixture::ready,
                    LocaleResolution::new(),
                )?;
                for _ in 0..history {
                    driver.select_choice(
                        choice.clone(),
                        &session_fixture::ready,
                        LocaleResolution::new(),
                    )?;
                }
                let mut encoded = Ok(Vec::new());
                let cost = measure(|| encoded = driver.snapshot());
                let encoded = encoded?;
                // The buffer doubles as it grows, so all its sizes together come to twice the last.
                let buffer = 2 * encoded.capacity() as u64;
                let resizes = u64::from(encoded.capacity().ilog2());
                assert!(cost.count_total <= resizes + 5, "{cost:?}");
                assert!(cost.bytes_total <= buffer + 128, "{cost:?}");
                let restored = decode_session_messagepack(asset.dialogue(), &encoded)?;
                let owned = snapshot_session(asset.dialogue(), &restored)?;
                assert_eq!(owned.sources.len(), sources);
                assert_eq!(owned.selected_choice_history.len(), history);
                assert_eq!(
                    owned.deferred_effects.len(),
                    if deferred { history + 1 } else { 0 }
                );
                assert_eq!(encoded, rmp_serde::to_vec(&owned)?);
            }
        }
    }
    Ok(())
}
