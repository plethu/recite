//! Source files that give a game one type for each effect and condition in its schema.

pub(crate) mod csharp;
pub(crate) mod fields;
pub(crate) mod gdscript;
pub(crate) mod item;
pub(crate) mod names;
mod output;
#[cfg(test)]
mod tests;
pub(crate) mod typescript;

use std::fmt;

use std::io::Write;
use std::path::Path;

use recite_config::ProjectManifest;

use crate::args::SchemaBindingsArgs;
use crate::diagnostics::report_diagnostics;
use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};

use csharp::unity;
use gdscript::godot;
use item::Item;
pub(crate) use output::{BindingsFile, files, paths};
use typescript::typescript;

/// Why a schema has no bindings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum BindingsError {
    Clash {
        name: String,
        first: Item,
        second: Item,
    },
    NoName {
        item: Item,
    },
    /// The language can't have `letter` in a name.
    Letter {
        item: Item,
        letter: char,
    },
    Array {
        item: Item,
    },
    Namespace(String),
    /// A `[bindings]` path that leaves the project or names another kind of file.
    Path {
        path: String,
        extension: &'static str,
    },
    /// The project has no schema to write types for.
    NoSchema,
    /// The project doesn't say where to write.
    NoSettings,
}

pub(crate) fn run(
    args: &SchemaBindingsArgs,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    let root = args.project_root.as_deref().unwrap_or(Path::new("."));
    let project = recite_config::discover_project(root)
        .map_err(|source| CliError::ProjectDiscovery { source })?;
    let manifest = project.manifest();
    if paths(manifest).is_empty() {
        return Err(BindingsError::NoSettings.into());
    }
    let loaded = manifest
        .load_schema()
        .map_err(|source| CliError::ProjectSchema { source })?
        .ok_or(BindingsError::NoSchema)?
        .into_report();
    let schema = match loaded.into_result() {
        Ok((schema, warnings)) => {
            report_diagnostics(stderr, messages, warnings.iter())?;
            schema
        }
        Err(problems) => {
            report_diagnostics(stderr, messages, problems.iter())?;
            return Err(CliError::Diagnostics);
        }
    };
    for file in files(manifest, &schema)? {
        let message = if file.update()? {
            MsgId::CliSchemaBindingsWritten
        } else {
            MsgId::CliSchemaBindingsCurrent
        };
        let message = messages.format(message, [("path", display_path(file.path()))]);
        writeln!(stdout, "{message}")?;
    }
    Ok(())
}

/// Updates the files after a schema change. Dialogue still builds without them, so a problem is
/// reported and doesn't stop the caller.
pub(crate) fn refresh(
    manifest: &ProjectManifest,
    stderr: &mut dyn Write,
    messages: &Messages,
) -> Result<(), CliError> {
    if paths(manifest).is_empty() {
        return Ok(());
    }
    let Ok(Some(loaded)) = manifest.load_schema() else {
        return Ok(());
    };
    let Ok((schema, _warnings)) = loaded.into_report().into_result() else {
        return Ok(());
    };
    let updated = files(manifest, &schema)
        .map_err(CliError::from)
        .and_then(|files| files.iter().try_for_each(|file| file.update().map(drop)));
    if let Err(error) = updated {
        writeln!(stderr, "{}", error.to_user_message(messages))?;
    }
    Ok(())
}

impl From<BindingsError> for CliError {
    fn from(error: BindingsError) -> Self {
        Self::SchemaBindings(error)
    }
}

impl BindingsError {
    pub(crate) fn to_user_message(&self, messages: &Messages) -> String {
        match self {
            Self::Clash {
                name,
                first,
                second,
            } => messages.format(
                MsgId::CliErrorSchemaBindingsClash,
                [
                    ("name", name.clone()),
                    ("first", first.to_string()),
                    ("second", second.to_string()),
                ],
            ),
            Self::NoName { item } => messages.format(
                MsgId::CliErrorSchemaBindingsNoName,
                [("item", item.to_string())],
            ),
            Self::Letter { item, letter } => messages.format(
                MsgId::CliErrorSchemaBindingsLetter,
                [("item", item.to_string()), ("letter", letter.to_string())],
            ),
            Self::Array { item } => messages.format(
                MsgId::CliErrorSchemaBindingsArray,
                [("item", item.to_string())],
            ),
            Self::Namespace(namespace) => messages.format(
                MsgId::CliErrorSchemaBindingsNamespace,
                [("namespace", namespace.clone())],
            ),
            Self::Path { path, extension } => messages.format(
                MsgId::CliErrorSchemaBindingsPath,
                [
                    ("path", path.clone()),
                    ("extension", (*extension).to_owned()),
                ],
            ),
            Self::NoSchema => messages.text(MsgId::CliErrorSchemaBindingsNoSchema),
            Self::NoSettings => messages.text(MsgId::CliErrorSchemaBindingsNoSettings),
        }
    }
}

impl fmt::Display for BindingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clash {
                name,
                first,
                second,
            } => write!(
                formatter,
                "{first} and {second} are both called `{name}` in code; rename one or give it a \
                 `code_name`"
            ),
            Self::NoName { item } => {
                write!(formatter, "{item} has no letters or digits to name it by")
            }
            Self::Letter { item, letter } => write!(
                formatter,
                "{item} needs a `code_name`, because C# names can't contain `{letter}`"
            ),
            Self::Array { item } => {
                write!(formatter, "{item} is an array, which dialogue can't pass")
            }
            Self::Namespace(namespace) => {
                write!(formatter, "`{namespace}` isn't a C# namespace")
            }
            Self::Path { path, extension } => write!(
                formatter,
                "bindings path `{path}` has to be a .{extension} file inside the project"
            ),
            Self::NoSchema => formatter
                .write_str("recite.project.toml declares no [project].schema to write types for"),
            Self::NoSettings => formatter.write_str(
                "recite.project.toml doesn't say where to write; set path under [bindings.unity], \
                 [bindings.godot] or [bindings.typescript]",
            ),
        }
    }
}

impl std::error::Error for BindingsError {}
