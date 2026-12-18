//! The formatter's cost case came with the formatter, so a control without it has nothing to
//! measure and keeps no baseline for the case.
use std::fs;
use std::path::Path;

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let authoring = control.join("tools/recite-perf/benches/authoring.rs");
    if !authoring.is_file()
        || control.join("crates/recite-parser/src/format.rs").is_file()
        || !fs::read_to_string(&authoring)?.contains("format::")
    {
        return Ok(());
    }
    rewrite_harness(
        &authoring,
        &[
            (
                "mod coverage;\n#[path = \"support/format.rs\"]\nmod format;\n#[path = \"support/lsp.rs\"]",
                "mod coverage;\n#[path = \"support/lsp.rs\"]",
                1,
            ),
            (
                "black_box(prose::check(input))\n}\n#[library_benchmark(teardown=format::validate)]\n\
                 #[bench::beats_100(args=(100),setup=format::prepare)]\n\
                 #[bench::beats_1000(args=(1_000),setup=format::prepare)]\n\
                 fn format_document(input: format::Input) -> (format::Input, recite_parser::Formatted) {\n    \
                 black_box(format::format(input))\n}\n#[library_benchmark(teardown=build::validate)]",
                "black_box(prose::check(input))\n}\n#[library_benchmark(teardown=build::validate)]",
                1,
            ),
            (",prose_files,format_document);", ",prose_files);", 1),
        ],
        "formatter case",
    )
}
