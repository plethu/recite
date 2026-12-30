use std::collections::{BTreeMap, BTreeSet};

use fluent_syntax::{ast::Entry, parser};
use recite_ui::{Client, LEGACY_DIAGNOSTIC_RESOURCE, MsgId, UiContract};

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
