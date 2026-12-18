use std::fs;
use std::path::Path;

use super::{AUTHORING, LATER_CASES};

/// A moved owner would make every control look too old to run its case, so the case's
/// comparison would quietly stop.
#[test]
fn each_later_case_and_its_owner_are_in_this_tree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let harness = fs::read_to_string(root.join(AUTHORING)).unwrap();
    for case in LATER_CASES {
        assert!(root.join(case.owner).is_file(), "{} is missing", case.owner);
        assert!(
            harness.contains(&format!("\nfn {}(", case.function)),
            "{} is not a benchmark function",
            case.function
        );
        assert!(
            harness.contains(&format!("\nmod {};\n", case.module)),
            "{} is not a support module",
            case.module
        );
    }
}
