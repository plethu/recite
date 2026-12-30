macro_rules! cli_project {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Cli] {
                CliHelpCommandProjectValidate => "cli-help-command-project-validate",
                CliHelpArgProjectFresh => "cli-help-arg-project-fresh",
                CliHelpCommandSchemaInspect => "cli-help-command-schema-inspect",
                CliHelpCommandSchemaExport => "cli-help-command-schema-export",
                CliHelpCommandSchemaBindings => "cli-help-command-schema-bindings",
                CliSchemaBindingsWritten => "cli-schema-bindings-written",
                CliSchemaBindingsCurrent => "cli-schema-bindings-current",
                CliErrorSchemaBindingsClash => "cli-error-schema-bindings-clash",
                CliErrorSchemaBindingsNoName => "cli-error-schema-bindings-no-name",
                CliErrorSchemaBindingsLetter => "cli-error-schema-bindings-letter",
                CliErrorSchemaBindingsArray => "cli-error-schema-bindings-array",
                CliErrorSchemaBindingsNamespace => "cli-error-schema-bindings-namespace",
                CliErrorSchemaBindingsPath => "cli-error-schema-bindings-path",
                CliErrorSchemaBindingsNoSchema => "cli-error-schema-bindings-no-schema",
                CliErrorSchemaBindingsNoSettings => "cli-error-schema-bindings-no-settings",
                CliHelpCommandExplain => "cli-help-command-explain",
                CliHelpCommandNew => "cli-help-command-new",
                CliHelpArgNewPath => "cli-help-arg-new-path",
                CliProjectCreated => "cli-project-created",
                CliProjectNext => "cli-project-next",
                CliHelpCommandWatch => "cli-help-command-watch",
            }
        }
    };
}

pub(super) use cli_project;
