use std::collections::BTreeSet;

use crate::Scope;

use super::workload_keys;

#[test]
fn required_workload_keys_are_unique_before_collection() {
    for scope in [
        Scope::Pr,
        Scope::Full,
        Scope::Writer,
        Scope::BoundText,
        Scope::Authoring,
        Scope::Prose,
    ] {
        let mut seen = BTreeSet::new();
        for key in workload_keys(scope) {
            assert!(
                seen.insert(key.clone()),
                "duplicate required workload in {scope:?}: {key}"
            );
        }
    }
}
