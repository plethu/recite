//! The dialogue the bound-text cases render, compiled without a schema and with one.
use recite_compiler::compile::{CompileInput, CompileOptions, CompileRequest};
use recite_core::{
    compiled::{
        CompiledAssetId, CompiledDialogue, CompilerVersion, SchemaFingerprint, SourceMapId,
    },
    schema::{ProjectSchema, load_schema_source_str},
};

const SOURCE: &str = include_str!("../../../../fixtures/recite/valid/language_pressure.recite");
const PLURAL_SOURCE: &str = concat!(
    ":: start default\n",
    "> bind=(count:int=$letters) bind=(name:string=$traveller_name) @pl7n3qx\n",
    "  {name} has one letter waiting.\n",
    "  | {name} has {count} letters waiting.\n",
    "  ? requires=(holds(\"lantern\")) @lk4m2vd\n",
    "    Light the way.\n",
    "    -> END\n",
    "  ? @lv9r6tc\n",
    "    Leave.\n",
    "    -> END\n",
);
const PLURAL_SCHEMA: &str = r#"
schema_version = 1

[producer]
id = "plural-bound-text"

[conditions.holds]
params = [{ name = "item", type = "string" }]
returns = "bool"

[conditions.holds.availability_reason]
reason = "needs_item"

[conditions.holds.availability_reason.args.item]
kind = "binding"
name = "item"

[availability_reasons.needs_item]
template = "You need the {item} first."
params = [{ name = "item", type = "string" }]
"#;

pub(super) fn authored_asset() -> Result<CompiledDialogue, String> {
    compile(
        "fixtures/recite/valid/language_pressure.recite",
        SOURCE,
        "bound-text",
        None,
    )
}

pub(super) fn plural_asset() -> Result<CompiledDialogue, String> {
    let report = load_schema_source_str("schema.toml", PLURAL_SCHEMA);
    if let Some(diagnostic) = report.diagnostics.first() {
        return Err(diagnostic.message.clone());
    }
    let source = report.source.ok_or("the schema did not load")?;
    compile(
        "dialogue/plural.recite",
        PLURAL_SOURCE,
        "plural-bound-text",
        Some(source.schema()),
    )
}

fn compile(
    path: &str,
    source: &str,
    asset: &str,
    schema: Option<&ProjectSchema>,
) -> Result<CompiledDialogue, String> {
    let options = CompileOptions::new(
        CompilerVersion::new("0.0.1").map_err(|error| error.to_string())?,
        CompiledAssetId::new(asset).map_err(|error| error.to_string())?,
        SourceMapId::new(format!("{asset}-map")).map_err(|error| error.to_string())?,
        schema.map_or(
            SchemaFingerprint::NoSchema,
            ProjectSchema::canonical_fingerprint,
        ),
    );
    let report = CompileRequest::new([CompileInput::new(path, source)], options, schema)
        .asset()
        .map_err(|error| format!("{error:?}"))?;
    if let Some(diagnostic) = report.diagnostics.first() {
        return Err(format!(
            "{path}:{}: {}",
            diagnostic.span.start.line(),
            diagnostic.message
        ));
    }
    report
        .asset
        .map(|asset| asset.dialogue)
        .ok_or_else(|| "the compiler returned no asset".to_owned())
}
