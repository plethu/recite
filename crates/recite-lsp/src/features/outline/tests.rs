use lsp_types::SymbolKind;

use super::{document_symbols, folding_ranges};
use crate::position::PositionEncoding;

const SCENE: &str = concat!(
    ":: start default\n",
    "> speaker=innkeeper @greeting\n",
    "  Evening.\n",
    "  ? @stay\n",
    "    Stay the night.\n",
    "    -> END\n",
    "  ? @leave\n",
    "    Leave.\n",
    ":if ready()\n",
    "  > @then_line\n",
    "    Then.\n",
    ":else\n",
    "  -> END\n",
    "\n",
    ":: other\n",
    "> @other\n",
    "  Other.\n",
);

#[test]
fn blocks_branches_and_long_lines_and_choices_fold() {
    let ranges = folding_ranges(SCENE)
        .into_iter()
        .map(|range| (range.start_line, range.end_line))
        .collect::<Vec<_>>();
    // Zero-based: the start block, its greeting with both choices, the long choice, the `:if`
    // and `:else` branches, then the other block. Two-line choices and lines don't fold.
    assert_eq!(
        ranges,
        [(0, 12), (1, 7), (3, 5), (8, 10), (11, 12), (14, 16)]
    );
}

#[test]
fn the_outline_lists_blocks_with_their_lines_and_choices_through_branches() {
    let symbols = serde_json::to_value(document_symbols(SCENE, PositionEncoding::Utf16))
        .expect("symbols serialise");
    let start = &symbols[0];
    assert_eq!(start["name"], "start");
    assert_eq!(
        start["kind"],
        serde_json::to_value(SymbolKind::NAMESPACE).unwrap()
    );
    let greeting = &start["children"][0];
    assert_eq!(greeting["name"], "Evening.");
    assert_eq!(greeting["detail"], "innkeeper @greeting");
    assert_eq!(greeting["children"][0]["name"], "Stay the night.");
    assert_eq!(greeting["children"][1]["detail"], "@leave");
    // The `:if` branch's line is listed under the block, not under a branch symbol.
    assert_eq!(start["children"][1]["name"], "Then.");
    assert_eq!(symbols[1]["name"], "other");
    // The selection is the header without its indentation; the range covers the body.
    assert_eq!(
        greeting["children"][0]["selectionRange"]["start"],
        serde_json::json!({"line": 3, "character": 2})
    );
    assert_eq!(
        greeting["children"][0]["range"]["end"],
        serde_json::json!({"line": 5, "character": 10})
    );
    assert!(start.get("deprecated").is_none());
}
