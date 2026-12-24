#[path = "../benches/support/sessions.rs"]
mod sessions;

use allocation_counter::{AllocationInfo, measure};
use sessions::{SESSION_HISTORY_SIZES, SESSION_SOURCE_COUNTS, SessionWorkload};

fn measured<T>(
    work: impl FnOnce() -> Result<T, Box<dyn std::error::Error>>,
) -> Result<(T, AllocationInfo), Box<dyn std::error::Error>> {
    let mut output = None;
    let cost = measure(|| output = Some(work()));
    Ok((output.ok_or("the measured work did not run")??, cost))
}

#[test]
fn warm_traversal_does_not_clone_accumulated_effect_requests()
-> Result<(), Box<dyn std::error::Error>> {
    let workload = SessionWorkload::new(true)?;
    for history in SESSION_HISTORY_SIZES {
        let checkpoint = workload.adapter_checkpoint(history)?;
        let mut adapter = workload.restore_adapter(&checkpoint)?;
        let checkpoint = workload.preview_checkpoint(history)?;
        let mut preview = workload.restore_preview(&checkpoint)?;
        drop(checkpoint);
        // First growth after restore is allowed to reserve history capacity.
        // Timing/allocation setup includes neither that growth nor old outputs.
        for _ in 0..2 {
            workload.adapter_cycle(&mut adapter)?;
            workload.preview_cycle(&mut preview)?;
        }
        let (adapter_output, adapter_cost) = measured(|| workload.adapter_cycle(&mut adapter))?;
        let (preview_output, preview_cost) = measured(|| workload.preview_cycle(&mut preview))?;
        eprintln!("history={history} adapter={adapter_cost:?} preview={preview_cost:?}");
        assert!(adapter_cost.count_total <= 16, "{adapter_cost:?}");
        assert!(adapter_cost.bytes_total <= 3_500, "{adapter_cost:?}");
        assert!(preview_cost.count_total <= 88, "{preview_cost:?}");
        assert!(preview_cost.bytes_total <= 30_000, "{preview_cost:?}");
        assert_ne!(adapter_output, []);
        assert_eq!(
            preview_output.state().selected_choice_history().len(),
            history + 3
        );
        assert_eq!(preview_output.state().deferred_effects().len(), history + 4);
        assert_eq!(
            adapter.snapshot()?,
            recite_runtime::snapshot::encode_session_messagepack(
                adapter
                    .active_asset()
                    .ok_or("adapter session is active")?
                    .dialogue(),
                preview.session(),
            )?
        );
    }
    for source_count in SESSION_SOURCE_COUNTS {
        let workload = SessionWorkload::with_source_count(false, source_count)?;
        let checkpoint = workload.adapter_checkpoint(0)?;
        let mut adapter = workload.restore_adapter(&checkpoint)?;
        let (output, cost) = measured(|| workload.adapter_cycle(&mut adapter))?;
        eprintln!("source_count={source_count} cost={cost:?}");
        assert!(cost.count_total <= 16, "{cost:?}");
        assert!(cost.bytes_total <= 3_500, "{cost:?}");
        assert_ne!(output, []);
    }
    Ok(())
}
