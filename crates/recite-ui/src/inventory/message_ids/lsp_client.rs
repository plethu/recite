macro_rules! lsp_client {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Lsp, VsCode, VsCodium] {
                LspClientStartFailed => "lsp-client-start-failed",
                LspClientError => "lsp-client-error",
                LspClientExited => "lsp-client-exited",
                LspClientRestartScheduled => "lsp-client-restart-scheduled",
            }
            [Lsp, VsCode, VsCodium, Neovim] {
                LspClientRestartExhausted => "lsp-client-restart-exhausted",
            }
            [Lsp, VsCode, VsCodium] {
                LspClientTransportFailed => "lsp-client-transport-failed",
                LspClientProtocolFailed => "lsp-client-protocol-failed",
                LspClientLifecycleFailed => "lsp-client-lifecycle-failed",
            }
            [Lsp, VsCode, VsCodium, Neovim] {
                LspClientDisplayName => "lsp-client-display-name",
            }
            [Lsp, VsCode, VsCodium] {
                LspClientDescription => "lsp-client-description",
                LspClientUntrustedWorkspacesDescription => "lsp-client-untrusted-workspaces-description",
                LspClientConfigurationTitle => "lsp-client-configuration-title",
                LspClientConfigurationPathDescription => "lsp-client-configuration-path-description",
                LspClientConfigurationArgsDescription => "lsp-client-configuration-args-description",
                LspClientConfigurationProjectRootDescription => "lsp-client-configuration-project-root-description",
                LspClientActionStale => "lsp-client-action-stale",
                LspClientActionClosed => "lsp-client-action-closed",
                LspClientActionReopened => "lsp-client-action-reopened",
                LspClientActionExpired => "lsp-client-action-expired",
                LspClientActionEvicted => "lsp-client-action-evicted",
                LspClientActionUnknown => "lsp-client-action-unknown",
                LspClientActionApplyFailed => "lsp-client-action-apply-failed",
                LspClientConfigPathInvalid => "lsp-client-config-path-invalid",
                LspClientConfigArgsInvalid => "lsp-client-config-args-invalid",
                LspClientConfigProjectRootInvalid => "lsp-client-config-project-root-invalid",
                LspClientConfigProjectRootNeedsWorkspace => "lsp-client-config-project-root-needs-workspace",
                LspClientNotRunning => "lsp-client-not-running",
            }
        }
    };
}

pub(super) use lsp_client;
