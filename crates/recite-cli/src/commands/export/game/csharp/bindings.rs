//! The classes in `DialogueBindings.cs` that use every handler and placeholder.
use std::fmt::Write;

use recite_core::ast::InterpolationType;

use super::{CSHARP_FLOAT, Handled, Library};
use crate::commands::export::game::Dialogue;
use crate::schema_bindings::BindingsError;
use crate::schema_bindings::csharp::{CSHARP_BOOL, CSHARP_STRING, OBJECT_MEMBERS};
use crate::schema_bindings::names::{Language, Scope, pascal_case, quoted};

pub(super) fn interfaces(library: Library) -> String {
    let mut text = String::from(
        "/// <summary>Something that handles effects or conditions from the dialogue.</summary>\n\
         public interface IDialogueHandler\n{\n}\n\n\
         public interface IEffectHandler<TEffect> : IDialogueHandler\n{\n    void Handle(TEffect effect);\n}\n\n",
    );
    if library.waits() {
        text.push_str(
            "/// <summary>The dialogue waits for the task to finish.</summary>\n\
             public interface IBlockingEffectHandler<TEffect> : IDialogueHandler\n{\n    \
             YarnTask Handle(TEffect effect);\n}\n\n",
        );
    }
    text + "public interface IConditionHandler<TCondition, TAnswer> : IDialogueHandler\n{\n    \
            TAnswer Answer(TCondition condition);\n}\n"
}

pub(super) fn bindings(library: Library, handled: &[Handled]) -> String {
    let (player, parameter) = library.player();
    let mut text = format!(
        "/// <summary>Connects your handlers to the dialogue.</summary>\n\
         public sealed class DialogueBindings\n{{\n    \
         private readonly IEnumerable<IDialogueHandler> handlers;\n\n    \
         public DialogueBindings(IEnumerable<IDialogueHandler> handlers)\n    {{\n        \
         this.handlers = handlers;\n    }}\n\n    \
         /// <summary>Call this before you start the dialogue.</summary>\n    \
         /// <exception cref=\"InvalidOperationException\">A handler is missing.</exception>\n    \
         public void Bind({player} {parameter})\n    {{\n        var problems = new List<string>();\n"
    );
    for handled in handled {
        let _ = writeln!(
            text,
            "        var {} = Find<{}>(nameof({}), problems);",
            handled.variable, handled.interface, handled.type_name
        );
    }
    text.push_str(
        "        if (problems.Count > 0)\n        {\n            \
         throw new InvalidOperationException(string.Join(\" \", problems));\n        }\n\n",
    );
    for handled in handled {
        let _ = writeln!(text, "        {}", handled.connection);
    }
    text + "    }\n\n    \
            private THandler Find<THandler>(string call, List<string> problems)\n        \
            where THandler : class, IDialogueHandler\n    {\n        THandler found = null;\n        \
            foreach (var handler in handlers)\n        {\n            \
            if (!(handler is THandler match) || ReferenceEquals(match, found))\n            {\n                \
            continue;\n            }\n            if (found != null)\n            {\n                \
            problems.Add(\"More than one handler for \" + call + \".\");\n            }\n            \
            found = match;\n        }\n        if (found == null)\n        {\n            \
            problems.Add(\"No handler for \" + call + \".\");\n        }\n        return found;\n    }\n}\n"
}

/// A class with what the dialogue shows from the game.
pub(super) fn dialogue_values(
    library: Library,
    dialogue: &Dialogue<'_>,
) -> Result<String, BindingsError> {
    let taken = OBJECT_MEMBERS
        .into_iter()
        .chain(["ApplyTo", "DialogueValues"]);
    let scope = Scope::reserving(Language::CSharp, taken, "part of the class");
    let names = dialogue.value_names(scope, pascal_case)?;
    let mut text = String::from(
        "/// <summary>What the dialogue shows from your game.</summary>\npublic sealed class DialogueValues\n{\n",
    );
    let mut set = String::new();
    for (name, value) in names.iter().zip(dialogue.values) {
        let field_type = match value.value_type {
            InterpolationType::String => CSHARP_STRING,
            InterpolationType::Integer => "int",
            InterpolationType::Float => CSHARP_FLOAT,
            InterpolationType::Boolean => CSHARP_BOOL,
        };
        let empty = match value.value_type {
            InterpolationType::String => " = \"\"",
            _ => "",
        };
        let _ = writeln!(text, "    public {field_type} {name}{empty};");
        let _ = match library {
            Library::Ink => writeln!(
                set,
                "        story.variablesState[{}] = {name};",
                quoted(&value.exported_name)
            ),
            Library::YarnSpinner => writeln!(
                set,
                "        storage.SetValue({}, {name});",
                quoted(&format!("${}", value.exported_name))
            ),
        };
    }
    let parameter = match library {
        Library::Ink => "Ink.Runtime.Story story",
        Library::YarnSpinner => "Yarn.IVariableStorage storage",
    };
    let _ = write!(
        text,
        "\n    /// <summary>Call this before you start the dialogue, and after you change a value.</summary>\n    \
         public void ApplyTo({parameter})\n    {{\n{set}    }}\n}}\n"
    );
    Ok(text)
}
