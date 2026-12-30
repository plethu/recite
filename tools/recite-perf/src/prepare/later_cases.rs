//! Cost cases that came with what they measure, so a control without it can't run them.
use std::fs;
use std::path::Path;

const AUTHORING: &str = "tools/recite-perf/benches/authoring.rs";
const PROSE: &str = "tools/recite-perf/benches/prose.rs";

struct LaterCase {
    /// The bench target that declares the case.
    bench: &'static str,
    /// The benchmark function, as it is named in the group list.
    function: &'static str,
    /// The support module the function uses, as the bench target declares it.
    module: &'static str,
    /// A source file every control that can run the case has.
    owner: &'static str,
}

const LATER_CASES: &[LaterCase] = &[
    LaterCase {
        bench: AUTHORING,
        function: "format_document",
        module: "format",
        owner: "crates/recite-parser/src/format.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "editor_presentation",
        module: "presentation",
        owner: "crates/recite-compiler/src/authoring/query/presentation.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "fixture_run",
        module: "hub_fixture",
        owner: "crates/recite-fixture/src/turns.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "dialogue_change_report",
        module: "change_report",
        owner: "crates/recite-compiler/src/authoring/coverage/reached.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "dialogue_script",
        module: "script",
        owner: "crates/recite-compiler/src/authoring/script/stats/loops.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "untranslated_text",
        module: "untranslated",
        owner: "crates/recite-compiler/src/authoring/translation.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "fixture_choices",
        module: "fixture_check",
        owner: "crates/recite-compiler/src/authoring/fixture/check.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "scene_reach",
        module: "scene_paths",
        owner: "crates/recite-compiler/src/authoring/coverage/paths.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "session_reload",
        module: "session_moves",
        owner: "crates/recite-adapter/src/driver/reload.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "lsp_watched_files",
        module: "lsp_watch",
        owner: "crates/recite-lsp/src/workspace/affected_files.rs",
    },
    LaterCase {
        bench: AUTHORING,
        function: "project_import",
        module: "import_project",
        owner: "crates/recite-import/src/dialogue/read.rs",
    },
    LaterCase {
        bench: "tools/recite-perf/benches/workflows.rs",
        function: "scrollback_append",
        module: "scrollback",
        owner: "crates/recite-adapter/src/scrollback/mod.rs",
    },
    LaterCase {
        bench: "tools/recite-perf/benches/workflows.rs",
        function: "scrollback_recent",
        module: "scrollback",
        owner: "crates/recite-adapter/src/scrollback/mod.rs",
    },
    LaterCase {
        bench: PROSE,
        function: "prose_edit",
        module: "edited_prose",
        owner: "crates/recite-prose/src/documents.rs",
    },
];

/// Leaves out of the control each case whose owner it lacks, and names them.
pub(super) fn adapt(control: &Path) -> Result<Vec<&'static str>, Box<dyn std::error::Error>> {
    let mut dropped = Vec::new();
    for case in LATER_CASES {
        let bench = control.join(case.bench);
        if !bench.is_file() || control.join(case.owner).is_file() {
            continue;
        }
        let harness = fs::read_to_string(&bench)?;
        fs::write(&bench, without_case(&harness, case)?)?;
        dropped.push(case.function);
    }
    Ok(dropped)
}

/// `harness` without the case's module declaration, benchmark function and group entry. A
/// harness already without them is returned unchanged.
fn without_case(harness: &str, case: &LaterCase) -> Result<String, Box<dyn std::error::Error>> {
    let declaration = format!(
        "#[path = \"support/{}.rs\"]\nmod {};\n",
        case.module, case.module
    );
    let mut adapted = harness.replacen(&declaration, "", 1);
    let signature = format!("\nfn {}(", case.function);
    if let Some(at) = adapted.find(&signature) {
        // The function's attributes start after the item before it; its body ends at the first
        // closing brace at the start of a line.
        let start = adapted[..at].rfind("\n}\n").map_or(0, |end| end + 3);
        let end = adapted[at..]
            .find("\n}\n")
            .map(|end| at + end + 3)
            .ok_or_else(|| format!("unterminated benchmark function {}", case.function))?;
        adapted.replace_range(start..end, "");
    }
    Ok(adapted.replacen(&format!(",{}", case.function), "", 1))
}

#[cfg(test)]
mod tests;
