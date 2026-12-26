//! What the game code of an import and of an export share.
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use recite_ui::UiArg;

use crate::error::CliError;
use crate::fs::display_path;
use crate::i18n::{Messages, MsgId};
use crate::schema_bindings::names::{camel_case, pascal_case, quoted, snake_case};

pub(crate) struct GameFile {
    pub(crate) path: String,
    pub(crate) contents: String,
}

/// Names for the handlers, which are files too, so no two can differ only by case.
#[derive(Default)]
pub(crate) struct HandlerNames {
    taken: BTreeSet<String>,
}

impl HandlerNames {
    pub(crate) fn reserving(name: &str) -> Self {
        Self {
            taken: BTreeSet::from([name.to_lowercase()]),
        }
    }

    /// `GiveHandler` for `give`, or `GiveEffectHandler` when a condition has that name already.
    pub(crate) fn claim(&mut self, code_name: &str, type_name: &str) -> String {
        let full = format!("{type_name}Handler");
        let short = std::iter::once(format!("{}Handler", pascal_case(code_name)));
        let mut names = short
            .chain(std::iter::once(full.clone()))
            .chain((2..).map(|number| format!("{full}{number}")));
        names
            .find(|name| self.taken.insert(name.to_lowercase()))
            .unwrap_or(full)
    }
}

/// A TypeScript function that gives a handler for one member of an interface.
pub(crate) struct TypeScriptHandler<'a> {
    /// A name from [`HandlerNames`].
    pub(crate) name: &'a str,
    pub(crate) member: &'a str,
    pub(crate) interface: &'a str,
    /// The module `interface` is in, next to the handlers' folder.
    pub(crate) module: &'a str,
}

impl TypeScriptHandler<'_> {
    pub(crate) const FOLDER: &'static str = "game/handlers";

    /// `body` gets the text that says the handler isn't written, and gives the statements to run
    /// until it is.
    pub(crate) fn file(&self, body: impl FnOnce(&str) -> Vec<String>) -> GameFile {
        let Self {
            member,
            interface,
            module,
            ..
        } = self;
        let file = snake_case(self.name).replace('_', "-");
        let function = camel_case(self.name);
        let body = body(&quoted(&format!("{function} isn't written yet"))).join("\n      ");
        GameFile {
            path: format!("{}/{file}.ts", Self::FOLDER),
            contents: format!(
                "import type {{ {interface} }} from \"../{module}\";\n\n\
                 // TODO: take what this needs as a parameter, such as your inventory.\n\
                 export function {function}(): Pick<{interface}, {}> {{\n  return {{\n    \
                 {member}() {{\n      {body}\n    }},\n  }};\n}}\n",
                quoted(member),
            ),
        }
    }
}

/// Where the game code went and what's left to do in it.
pub(crate) struct WrittenGameCode<'a> {
    pub(crate) path: &'a Path,
    pub(crate) handlers: &'a Path,
    /// How many handlers the game's programmers have to finish.
    pub(crate) unfinished_handlers: usize,
}

impl WrittenGameCode<'_> {
    pub(crate) fn describe(
        &self,
        stderr: &mut dyn Write,
        messages: &Messages,
    ) -> Result<(), CliError> {
        let path = display_path(self.path);
        let line = messages.format(MsgId::CliImportGameCode, [("path", path)]);
        writeln!(stderr, "{line}")?;
        if self.unfinished_handlers > 0 {
            let line = messages.format(
                MsgId::CliGameHandlers,
                [
                    ("count", UiArg::from(self.unfinished_handlers)),
                    ("path", UiArg::from(display_path(self.handlers))),
                ],
            );
            writeln!(stderr, "{line}")?;
        }
        Ok(())
    }
}
