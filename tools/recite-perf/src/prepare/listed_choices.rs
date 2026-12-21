//! Fixtures list their choices in play order; earlier controls key them by prompt.
use std::path::Path;

use super::rewrite_harness;

pub(super) fn adapt(control: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if control.join("crates/recite-fixture/src/reply.rs").is_file() {
        return Ok(());
    }
    let support = control.join("tools/recite-perf/benches/support");
    for (file, current, historical) in [
        (
            "hub_fixture.rs",
            r#""[dialogue]\nchoices = [{topics}\"leave\"]\n\n[conditions]\n\"greeted()\" = [{greeted}]\n""#,
            r#""[conditions]\n\"greeted()\" = [{greeted}]\n\n[choices]\nmenu = [{topics}\"leave\"]\n""#,
        ),
        (
            "change_report.rs",
            r#"\nchoices = [\"s{scene}_stay\"]\n\n[conditions]\n\"lit()\" = true\n""#,
            r#"\n\n[conditions]\n\"lit()\" = true\n\n[choices]\ns{scene}_ask = \"s{scene}_stay\"\n""#,
        ),
    ] {
        let path = support.join(file);
        if path.is_file() {
            rewrite_harness(&path, &[(current, historical, 1)], "fixture choices")?;
        }
    }
    Ok(())
}
