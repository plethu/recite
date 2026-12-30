macro_rules! neovim {
    ($collect:ident, $state:tt) => {
        $collect! {
            $state
            [Neovim] {
                NeovimAutocmdDescription => "neovim-autocmd-description",
                NeovimCallbackFailed => "neovim-callback-failed",
                NeovimHealthFiletypeOk => "neovim-health-filetype-ok",
                NeovimHealthFiletypeError => "neovim-health-filetype-error",
                NeovimHealthLspExecutableFound => "neovim-health-lsp-executable-found",
                NeovimHealthLspExecutableMissing => "neovim-health-lsp-executable-missing",
                NeovimHealthLspInstall => "neovim-health-lsp-install",
                NeovimHealthQueryFound => "neovim-health-query-found",
                NeovimHealthQueryMissing => "neovim-health-query-missing",
                NeovimHealthParserFound => "neovim-health-parser-found",
                NeovimHealthParserMissing => "neovim-health-parser-missing",
                NeovimHealthParserBuild => "neovim-health-parser-build",
                NeovimHealthCurrentRoot => "neovim-health-current-root",
                NeovimHealthOpenBuffer => "neovim-health-open-buffer",
                NeovimCommandDescription => "neovim-command-description",
                NeovimCommandDocumentRequired => "neovim-command-document-required",
                NeovimCommandDocumentUnsaved => "neovim-command-document-unsaved",
                NeovimCommandDocumentChanged => "neovim-command-document-changed",
                NeovimCommandInputInvalid => "neovim-command-input-invalid",
                NeovimCommandCliMissing => "neovim-command-cli-missing",
                NeovimCommandOutputDerived => "neovim-command-output-derived",
                NeovimCommandResult => "neovim-command-result",
                NeovimCommandContentDiagnostics => "neovim-command-content-diagnostics",
                NeovimCommandFailure => "neovim-command-failure",
                NeovimCommandProtocolFailure => "neovim-command-protocol-failure",
                NeovimCommandWatchRunning => "neovim-command-watch-running",
                NeovimCommandWatchNotRunning => "neovim-command-watch-not-running",
                NeovimCommandWatchStopTimeout => "neovim-command-watch-stop-timeout",
                NeovimCommandWatchStatus => "neovim-command-watch-status",
            }
        }
    };
}

pub(super) use neovim;
