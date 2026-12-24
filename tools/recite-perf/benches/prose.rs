//! Checking dialogue prose. A target of its own because loading the dictionary outweighs the cases.
#[path = "support/budget.rs"]
mod budget;
#[path = "support/prose.rs"]
mod prose;
use gungraun::{library_benchmark, library_benchmark_group, main};
use std::hint::black_box;

const INSTRUCTIONS_PERCENT: f64 = 20.0;
/// Far enough above the clean case's cost that the group's percentage trips first.
const CLEAN_CEILING: u64 = 1_000_000_000;

#[library_benchmark(config=budget::limits(INSTRUCTIONS_PERCENT,Some(CLEAN_CEILING)),teardown=prose::validate_clean)]
#[bench::clean_50(args=(50),setup=prose::clean)]
fn prose_clean(input: prose::Input) -> (prose::Input, Vec<Vec<recite_prose::ProseFinding>>) {
    black_box(prose::check(input))
}
#[library_benchmark(teardown=prose::validate_files)]
#[bench::files_4(args=(4),setup=prose::files)]
fn prose_files(input: prose::Input) -> (prose::Input, Vec<Vec<recite_prose::ProseFinding>>) {
    black_box(prose::check(input))
}

library_benchmark_group!(name=prose_workflows;config=budget::budget(INSTRUCTIONS_PERCENT);benchmarks=prose_clean,prose_files);
main!(library_benchmark_groups = prose_workflows);
