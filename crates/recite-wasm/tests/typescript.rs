//! The package's TypeScript declarations for dialogue output come from the Rust output model, so
//! the types JavaScript sees can't drift from the values it receives.

use std::collections::BTreeMap;
use std::path::Path;

use recite_adapter::host_output::{
    HostCalls, HostOutputBatch, HostReloadReport, HostRestoreReport,
};
use ts_rs::{Config, TS, TypeVisitor};

const DECLARATIONS: &str = "types/output.d.ts";

/// Declarations by type name: ts-rs visits dependencies in no fixed order, so sorting by name
/// keeps the generated file stable.
struct Declarations {
    config: Config,
    rendered: BTreeMap<String, String>,
}

impl TypeVisitor for Declarations {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        let name = T::ident(&self.config);
        if T::output_path().is_none() || self.rendered.contains_key(&name) {
            return;
        }
        self.rendered
            .insert(name, format!("export {}", T::decl(&self.config)));
        T::visit_dependencies(self);
    }
}

#[test]
fn typescript_declarations_match_the_output_model() {
    let mut declarations = Declarations {
        // Integers reach JavaScript as numbers, not bigints.
        config: Config::new().with_large_int("number"),
        rendered: BTreeMap::new(),
    };
    declarations.visit::<HostOutputBatch>();
    declarations.visit::<HostRestoreReport<'static>>();
    declarations.visit::<HostReloadReport<'static>>();
    declarations.visit::<HostCalls<'static>>();
    let rendered = format!(
        "// Generated from recite-adapter's host output model by `cargo test -p recite-wasm`.\n\n{}\n",
        declarations
            .rendered
            .into_values()
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(DECLARATIONS);
    if std::env::var_os("RECITE_UPDATE_TYPES").is_some_and(|value| value == "1") {
        std::fs::write(&path, &rendered).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == rendered,
        "{DECLARATIONS} is out of date; rerun with RECITE_UPDATE_TYPES=1"
    );
}
