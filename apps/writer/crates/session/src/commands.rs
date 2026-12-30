//! Shared command wording for menus, search and personal shortcuts.
pub mod keybindings;
pub mod search;
pub mod targets;
pub mod vim;
use crate::messages::{MsgId, text};
use recite_config::WriterCommand;

#[cfg(test)]
mod tests;

pub fn vim_alias(query: &str) -> Option<WriterCommand> {
    match query.trim().trim_start_matches(':') {
        "w" => Some(WriterCommand::Save),
        "wa" => Some(WriterCommand::SaveAll),
        "q" => Some(WriterCommand::Close),
        _ => None,
    }
}

pub fn label(command: WriterCommand, focused: bool) -> String {
    text(label_id(command, focused))
}

fn label_id(command: WriterCommand, focused: bool) -> MsgId {
    match command {
        WriterCommand::Script => MsgId::WriterWorkspaceScriptView,
        WriterCommand::Map => MsgId::WriterWorkspaceMapView,
        WriterCommand::Source => MsgId::WriterWorkspaceSourceView,
        WriterCommand::Split => MsgId::WriterWorkspaceSplitView,
        WriterCommand::Focus if focused => MsgId::WriterWorkspaceExitFocus,
        WriterCommand::Focus => MsgId::WriterWorkspaceFocusWriting,
        WriterCommand::Sidebar => MsgId::WriterCommandSidebar,
        WriterCommand::CopyLink => MsgId::WriterCommandCopyLink,
        WriterCommand::Commands => MsgId::WriterWorkspaceCommands,
        WriterCommand::GoTo => MsgId::WriterWorkspaceGoTo,
        WriterCommand::OpenProject => MsgId::WriterGuiOpenProject,
        WriterCommand::Save => MsgId::WriterWorkspaceSave,
        WriterCommand::SaveAll => MsgId::WriterWorkspaceSaveAll,
        WriterCommand::Apply => MsgId::WriterApplyDraft,
        WriterCommand::Undo => MsgId::WriterWorkspaceUndo,
        WriterCommand::Redo => MsgId::WriterWorkspaceRedo,
        WriterCommand::AddBeat => MsgId::WriterGuiAddBeat,
        WriterCommand::AddLine => MsgId::WriterGuiAddLine,
        WriterCommand::AddReply => MsgId::WriterGuiAddReply,
        WriterCommand::Preview => MsgId::WriterGuiTryScene,
        WriterCommand::Localise => MsgId::WriterLocalise,
        WriterCommand::Declarations => MsgId::WriterDeclarations,
        WriterCommand::Coverage => MsgId::WriterCommandCoverage,
        WriterCommand::Build => MsgId::WriterBuildScenes,
        WriterCommand::Rename => MsgId::WriterRenameProject,
        WriterCommand::Settings => MsgId::WriterGuiUserPreferences,

        WriterCommand::Back => MsgId::WriterCommandBack,
        WriterCommand::Forward => MsgId::WriterCommandForward,
        WriterCommand::Find => MsgId::WriterCommandFind,
        WriterCommand::NextMatch => MsgId::WriterCommandNextMatch,
        WriterCommand::PreviousMatch => MsgId::WriterCommandPreviousMatch,
        WriterCommand::PaneLeft => MsgId::WriterCommandPaneLeft,
        WriterCommand::PaneRight => MsgId::WriterCommandPaneRight,
        WriterCommand::PaneUp => MsgId::WriterCommandPaneUp,
        WriterCommand::PaneDown => MsgId::WriterCommandPaneDown,
        WriterCommand::Close => MsgId::WriterCommandCloseApplication,
    }
}
