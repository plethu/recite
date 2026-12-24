/// Messages for `recite schema bindings`.
pub(super) const fn key(id: super::MsgId) -> Option<&'static str> {
    match id {
        super::MsgId::CliHelpCommandSchemaBindings => Some("cli-help-command-schema-bindings"),
        super::MsgId::CliSchemaBindingsWritten => Some("cli-schema-bindings-written"),
        super::MsgId::CliSchemaBindingsCurrent => Some("cli-schema-bindings-current"),
        super::MsgId::CliErrorSchemaBindingsClash => Some("cli-error-schema-bindings-clash"),
        super::MsgId::CliErrorSchemaBindingsNoName => Some("cli-error-schema-bindings-no-name"),
        super::MsgId::CliErrorSchemaBindingsLetter => Some("cli-error-schema-bindings-letter"),
        super::MsgId::CliErrorSchemaBindingsArray => Some("cli-error-schema-bindings-array"),
        super::MsgId::CliErrorSchemaBindingsNamespace => {
            Some("cli-error-schema-bindings-namespace")
        }
        super::MsgId::CliErrorSchemaBindingsPath => Some("cli-error-schema-bindings-path"),
        super::MsgId::CliErrorSchemaBindingsNoSchema => Some("cli-error-schema-bindings-no-schema"),
        super::MsgId::CliErrorSchemaBindingsNoSettings => {
            Some("cli-error-schema-bindings-no-settings")
        }
        _ => None,
    }
}
