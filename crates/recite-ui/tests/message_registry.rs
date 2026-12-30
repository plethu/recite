use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{ast::Entry, parser};
use recite_ui::{
    CatalogError, Client, ContractIssue, DEFAULT_RESOURCE, LEGACY_DIAGNOSTIC_RESOURCE, MsgId,
    ResourceId, ResourceSpec, UiArgType, UiCatalog, UiContract,
};
use unic_langid::langid;

#[test]
fn static_fluent_messages_and_registry_are_bijective() {
    let fluent = parser::parse(include_str!("../resources/en-US.ftl"))
        .expect("valid static Fluent resource");
    let mut fluent_keys = BTreeSet::new();
    for entry in fluent.body {
        if let Entry::Message(message) = entry {
            let key = message.id.name;
            assert!(fluent_keys.insert(key), "duplicate Fluent key {key}");
            assert_eq!(MsgId::from_key(key).map(MsgId::key), Some(key));
        }
    }

    let mut registry_keys = BTreeSet::new();
    for &id in MsgId::ALL {
        let key = id.key();
        assert!(registry_keys.insert(key), "duplicate registry key {key}");
        assert_eq!(MsgId::from_key(key), Some(id));
    }
    assert_eq!(fluent_keys, registry_keys);

    for key in [
        "",
        "writer-preview-",
        "Writer-Preview",
        LEGACY_DIAGNOSTIC_RESOURCE,
    ] {
        assert_eq!(MsgId::from_key(key), None, "{key:?}");
    }
}

#[test]
fn static_resource_specs_preserve_client_ownership() {
    let contract = UiContract::default();
    let owners = contract
        .resources
        .iter()
        .map(|spec| (spec.id.as_str(), &spec.clients))
        .collect::<BTreeMap<_, _>>();
    for id in MsgId::ALL {
        assert!(!owners[id.key()].is_empty(), "{} has no client", id.key());
    }

    use Client::{Cli, Lsp, NativeGui, Neovim, Tui, VsCode, VsCodium};
    let cases: &[(MsgId, &[Client])] = &[
        (MsgId::CliFmtSummary, &[Cli]),
        (MsgId::CliHelpCommandLsp, &[Cli]),
        (MsgId::CliHelpArgLspStdio, &[Cli]),
        (MsgId::TuiReady, &[Tui]),
        (MsgId::WriterPreview, &[NativeGui]),
        (MsgId::LspHoverRequires, &[Lsp]),
        (MsgId::NeovimAutocmdDescription, &[Neovim]),
        (MsgId::VscodeCommandImportTitle, &[VsCode, VsCodium]),
        (MsgId::LspClientStartFailed, &[Lsp, VsCode, VsCodium]),
        (
            MsgId::LspClientDisplayName,
            &[Lsp, VsCode, VsCodium, Neovim],
        ),
        (
            MsgId::LspClientRestartExhausted,
            &[Lsp, VsCode, VsCodium, Neovim],
        ),
    ];
    for &(id, clients) in cases {
        assert_eq!(
            *owners[id.key()],
            clients.iter().copied().collect(),
            "{id:?}"
        );
    }
}

#[test]
fn duplicate_declarations_are_errors_even_when_the_fluent_message_is_unique() {
    let id = ResourceId::new("total").expect("resource ID");
    let spec = ResourceSpec::new(id)
        .argument("count", UiArgType::Integer)
        .argument("count", UiArgType::Integer);
    let contract = UiContract::new(vec![spec.clone(), spec], vec![]);
    let error = contract
        .validate("total = { $count } items\n")
        .expect_err("duplicate resource and argument declarations");
    assert_eq!(
        error.issues,
        [
            ContractIssue::DuplicateId("total".into()),
            ContractIssue::DuplicateArgument {
                id: "total".into(),
                name: "count".into(),
            },
        ]
    );
}

#[test]
fn a_complete_requested_locale_cannot_replace_the_default_catalogue() {
    let requested = langid!("en-GB");
    let complete = (requested.clone(), DEFAULT_RESOURCE.to_owned());
    assert!(matches!(
        UiCatalog::from_resources(requested.clone(), [complete.clone()]),
        Err(CatalogError::MissingDefault)
    ));

    let key = MsgId::WriterCommandOpenSource.key();
    let incomplete = DEFAULT_RESOURCE.replace(key, "unknown-writer-command");
    let error = UiCatalog::from_resources(requested, [complete, (langid!("en-US"), incomplete)])
        .expect_err("a missing default label must fail at load time");
    let CatalogError::InvalidResource { locale, details } = error else {
        panic!("unexpected catalogue error: {error}");
    };
    assert_eq!(locale, "en-US");
    assert!(
        details.contains(&format!("missing resource ID `{key}`")),
        "{details}"
    );
}
