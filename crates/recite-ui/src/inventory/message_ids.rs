use crate::Client;

use super::ResourceId;

mod cli_authoring;
mod cli_edits;
mod cli_errors;
mod cli_execution;
mod cli_export;
mod cli_import;
mod cli_input_errors;
mod cli_play;
mod cli_project;
mod cli_recording;
mod cli_reports;
mod cli_save;
mod cli_watch;
mod lsp;
mod lsp_client;
mod neovim;
mod tui;
mod vscode;
mod writer_declarations;
mod writer_translation;
mod writer_workspace;

macro_rules! define_messages {
    (@clients [$($client:ident),+]) => {
        &[$(Client::$client),+]
    };
    ($($clients:tt { $($variant:ident => $key:literal,)+ })+) => {
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        pub enum MsgId {
            $($($variant,)+)+
        }

        impl MsgId {
            pub const ALL: &'static [Self] = &[$($(Self::$variant,)+)+];

            pub const fn key(self) -> &'static str {
                match self {
                    $($(Self::$variant => $key,)+)+
                }
            }

            pub fn from_key(key: &str) -> Option<Self> {
                match key {
                    $($($key => Some(Self::$variant),)+)+
                    _ => None,
                }
            }

            pub(crate) const fn clients(self) -> &'static [Client] {
                match self {
                    $($(Self::$variant => define_messages!(@clients $clients),)+)+
                }
            }

            pub fn resource_id(self) -> ResourceId {
                ResourceId(self.key().to_owned())
            }
        }
    };
}

macro_rules! collect_messages {
    (([$domain:path, $($remaining:path,)*] [$($entries:tt)*])) => {
        $domain! { collect_messages, ([$($remaining,)*] [$($entries)*]) }
    };
    (([] [$($entries:tt)*])) => {
        define_messages! { $($entries)* }
    };
    (($remaining:tt [$($entries:tt)*]) $($domain_entries:tt)+) => {
        collect_messages! { ($remaining [$($entries)* $($domain_entries)+]) }
    };
}

// Domain order also determines MsgId ordering and the published inventory order.
collect_messages! {
    ([
        writer_workspace::writer_workspace,
        writer_declarations::writer_declarations,
        writer_translation::writer_translation,
        cli_authoring::cli_authoring,
        cli_reports::cli_reports,
        cli_export::cli_export,
        cli_recording::cli_recording,
        cli_project::cli_project,
        cli_import::cli_import,
        cli_execution::cli_execution,
        cli_watch::cli_watch,
        cli_play::cli_play,
        tui::tui,
        cli_errors::cli_errors,
        cli_edits::cli_edits,
        cli_save::cli_save,
        cli_input_errors::cli_input_errors,
        lsp::lsp,
        lsp_client::lsp_client,
        vscode::vscode,
        neovim::neovim,
    ] [])
}
