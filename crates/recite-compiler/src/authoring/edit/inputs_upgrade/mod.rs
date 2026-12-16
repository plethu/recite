//! Moving a project's `bind=` lines and choices to the game's inputs.
//!
//! Each `bind=` field already names the game's value and its type, so the move is a respelling: the
//! header loses its `bind=` fields (a plural line's count becomes `plural=`), each placeholder takes
//! the name of the value it reads, and the catalogue entries keyed on the line follow the rename.
//! When the project has a schema, the inputs it doesn't declare are listed for the host to declare,
//! or, when the host can't edit the schema, the lines needing them are held back.

use std::collections::BTreeMap;

use recite_core::ast::{
    ChoiceInterpolation, InterpolationBinding, LineInterpolation, PLURAL_COUNT_BINDING, SourceText,
    Statement,
};
use recite_core::po::PoDocument;
use recite_core::{DiagnosticSeverity, DocumentKey, SourceExtent, StableId};

use super::helpers::make_plan;
use super::plan_stable_id_rename::catalog_range;
use super::{AuthoringEditError, AuthoringEditOperation, AuthoringEditPlan, SourceEdit};
use crate::authoring::{AuthoringQuery, CatalogSnapshot};
use schema::{hold_reason, undeclared, used};
use text::{body_edits, header_edits};

mod schema;
mod text;

pub use schema::{HeldStatement, HoldReason, InputDeclaration};

/// Whether the host can write the inputs a schema doesn't yet declare.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpgradeSchemaAccess {
    /// A standalone schema: the upgrade lists inputs to declare in it.
    Editable,
    /// A generated schema: lines needing an input it doesn't declare keep `bind=`.
    ReadOnly,
}

/// The planned move to inputs, and what it couldn't move.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct InputsUpgrade {
    /// The source and catalogue edits, or `None` when no line can move.
    pub plan: Option<AuthoringEditPlan>,
    /// Lines and choices the plan respells.
    pub upgraded: usize,
    /// Inputs the schema must declare for the respelled lines, in name order.
    pub declarations: Vec<InputDeclaration>,
    /// Lines and choices that keep `bind=`, in source order.
    pub held: Vec<HeldStatement>,
}

/// One `bind=` line or choice, as the upgrade reads it.
struct Bound<'a> {
    document: DocumentKey,
    id: Option<StableId>,
    bindings: &'a [InterpolationBinding],
    fields: &'a [SourceExtent],
    texts: Vec<&'a SourceText>,
    plural: bool,
    line: u32,
}

impl Bound<'_> {
    /// The input that picks a plural line's form.
    fn plural_input(&self) -> Option<&str> {
        self.plural
            .then(|| {
                self.bindings
                    .iter()
                    .find(|binding| binding.name == PLURAL_COUNT_BINDING)
            })
            .flatten()
            .map(|binding| binding.value.as_str())
    }
}

pub(super) fn plan_inputs_upgrade(
    snapshot: &AuthoringQuery<'_>,
    access: UpgradeSchemaAccess,
) -> Result<InputsUpgrade, AuthoringEditError> {
    snapshot.checkpoint()?;
    require_valid(snapshot)?;
    let lowered = snapshot
        .documents()
        .iter()
        .map(|document| {
            let source = snapshot.edit_source(document.key()).ok_or_else(|| {
                AuthoringEditError::StaleDocument {
                    document: document.key().clone(),
                }
            })?;
            Ok((
                document.key().clone(),
                recite_parser::parse(document.key().as_str(), source.source_text())
                    .lower_source_file()
                    .source_file,
            ))
        })
        .collect::<Result<Vec<_>, AuthoringEditError>>()?;
    let mut statements = Vec::new();
    for (key, file) in &lowered {
        snapshot.checkpoint()?;
        file.visit_statements_depth_first(&mut |statement| {
            if let Some(bound) = bound(key, statement) {
                statements.push(bound);
            }
        });
    }

    let schema = snapshot.schema.as_deref();
    let declarations = schema.map_or_else(Vec::new, |schema| {
        undeclared(&statements)
            .into_iter()
            .filter(|declaration| !schema.inputs.contains_key(&declaration.name))
            .collect()
    });
    let mut held = Vec::new();
    let mut moving = Vec::new();
    for statement in statements {
        match hold_reason(&statement, schema, &declarations, access) {
            Some(reason) => held.push(HeldStatement {
                document: statement.document.clone(),
                line: statement.line,
                reason,
            }),
            None => moving.push(statement),
        }
    }
    let declarations = match access {
        UpgradeSchemaAccess::Editable => used(declarations, &moving),
        UpgradeSchemaAccess::ReadOnly => Vec::new(),
    };

    let catalogs = parsed_catalogs(snapshot)?;
    let mut edits = Vec::new();
    for statement in &moving {
        snapshot.checkpoint()?;
        edits.extend(statement_edits(snapshot, statement, &catalogs)?);
    }
    let plan = if edits.is_empty() {
        None
    } else {
        let keys = snapshot
            .documents()
            .iter()
            .map(|document| document.key().clone())
            .chain(catalogs.iter().map(|(catalog, _)| catalog.key().clone()))
            .collect::<Vec<_>>();
        Some(make_plan(
            snapshot,
            keys,
            edits,
            AuthoringEditOperation::UpgradeInputs,
        )?)
    };
    Ok(InputsUpgrade {
        plan,
        upgraded: moving.len(),
        declarations,
        held,
    })
}

/// Respelling is only sound for lines that validate: a broken binding has no meaning to keep.
fn require_valid(snapshot: &AuthoringQuery<'_>) -> Result<(), AuthoringEditError> {
    if !snapshot.project_complete {
        return Err(AuthoringEditError::IncompleteProject);
    }
    if snapshot
        .diagnostics()
        .iter()
        .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    {
        return Err(AuthoringEditError::ProjectHasErrors);
    }
    Ok(())
}

fn bound<'a>(document: &DocumentKey, statement: &'a Statement) -> Option<Bound<'a>> {
    match statement {
        Statement::Line(line) => {
            let LineInterpolation::Bound { bindings, fields } = &line.interpolation else {
                return None;
            };
            Some(Bound {
                document: document.clone(),
                id: line.source_id.stable_id().cloned(),
                bindings,
                fields,
                texts: std::iter::once(&line.source_text)
                    .chain(line.plural_source_text.as_ref())
                    .collect(),
                plural: line.plural_source_text.is_some(),
                line: line.span.start.line(),
            })
        }
        Statement::Choice(choice) => {
            let ChoiceInterpolation::Bound { bindings, fields } = &choice.interpolation else {
                return None;
            };
            Some(Bound {
                document: document.clone(),
                id: choice.source_id.stable_id().cloned(),
                bindings,
                fields,
                texts: vec![&choice.source_text],
                plural: false,
                line: choice.span.start.line(),
            })
        }
        _ => None,
    }
}

fn parsed_catalogs<'a>(
    snapshot: &'a AuthoringQuery<'_>,
) -> Result<Vec<(&'a CatalogSnapshot, PoDocument)>, AuthoringEditError> {
    snapshot
        .catalogs()
        .iter()
        .map(|catalog| {
            PoDocument::parse_with_path(catalog.key().as_str(), catalog.source_text())
                .map(|parsed| (catalog, parsed))
                .map_err(|_| AuthoringEditError::MalformedCatalog {
                    document: catalog.key().clone(),
                })
        })
        .collect()
}

fn statement_edits(
    snapshot: &AuthoringQuery<'_>,
    statement: &Bound<'_>,
    catalogs: &[(&CatalogSnapshot, PoDocument)],
) -> Result<Vec<SourceEdit>, AuthoringEditError> {
    let renames = statement
        .bindings
        .iter()
        .filter(|binding| binding.name != binding.value)
        .map(|binding| (binding.name.clone(), binding.value.clone()))
        .collect::<BTreeMap<_, _>>();
    let source = snapshot
        .edit_source(&statement.document)
        .ok_or_else(|| AuthoringEditError::StaleDocument {
            document: statement.document.clone(),
        })?
        .source_text();
    let mut edits = header_edits(
        &statement.document,
        source,
        statement.fields,
        statement.bindings,
        statement.plural_input(),
    )?;
    edits.extend(body_edits(
        &statement.document,
        source,
        &statement.texts,
        &renames,
    )?);
    if let Some(id) = &statement.id
        && !renames.is_empty()
    {
        for (catalog, parsed) in catalogs {
            let replacements = parsed
                .plan_placeholder_rename(id.as_str(), &renames)
                .map_err(|_| AuthoringEditError::MalformedCatalog {
                    document: catalog.key().clone(),
                })?;
            for replacement in replacements {
                edits.push(SourceEdit::new(
                    catalog.key().clone(),
                    catalog_range(catalog, replacement.range())?,
                    replacement.text(),
                ));
            }
        }
    }
    Ok(edits)
}

impl AuthoringQuery<'_> {
    /// Plans moving every `bind=` line and choice to read the game's inputs.
    pub fn plan_inputs_upgrade(
        &self,
        access: UpgradeSchemaAccess,
    ) -> Result<InputsUpgrade, AuthoringEditError> {
        plan_inputs_upgrade(self, access)
    }
}
