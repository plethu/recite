//! Limits apply to these fixed inputs and instrumentation, not elapsed time.
use gungraun::{Callgrind, Dhat, DhatMetric, EventKind, LibraryBenchmarkConfig};

pub(crate) fn budget(instructions_percent: f64) -> LibraryBenchmarkConfig {
    limits(instructions_percent, None)
}

/// [`budget`], with an absolute instruction ceiling when one is given. A case's own config replaces
/// its group's, so a case with a ceiling repeats the group's percentage.
pub(crate) fn limits(instructions_percent: f64, ceiling: Option<u64>) -> LibraryBenchmarkConfig {
    let mut callgrind = Callgrind::with_args(["--cache-sim=no"]);
    callgrind.soft_limits([(EventKind::Ir, instructions_percent)]);
    if let Some(instructions) = ceiling {
        callgrind.hard_limits([(EventKind::Ir, instructions)]);
    }
    LibraryBenchmarkConfig::default()
        .tool(callgrind)
        // Scoped allocations stay here. Whole-process peak heap is checked from DHAT logs:
        // filtering allocation sites cannot move the global peak timestamp into this function.
        .tool(Dhat::with_args(["--num-callers=100"]).soft_limits([
            (DhatMetric::TotalBytes, 10.0),
            (DhatMetric::TotalBlocks, 5.0),
        ]))
        .to_owned()
}
