//! Keyboard command freshness, context and dispatch; the frontend only delivers invocations.
use super::*;
pub use crate::attention::{DocumentMenu, EditingTarget, FieldRestoration, PaneMotion};
pub use crate::localisation::TranslationTarget;
use crate::workspaces::rename::inline::Target as RenameTarget;
use recite_config::{WriterCommand, WriterShortcuts};
use recite_writer_model::OfferedChoice;

mod invoke;
mod scope;
pub use scope::Scope;

/// Freshness of commands captured from one mounted keyboard context.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommandGeneration(u64);
impl CommandGeneration {
    fn advance(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }
}
/// Picker opening reads current state and does not own an earlier analysis snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PickerOpeningGeneration(u64);
impl PickerOpeningGeneration {
    fn advance(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }
}
/// What the native keyboard host may do now; `P` delivers invocations back to the shell.
pub struct Context<P> {
    pub shortcuts: WriterShortcuts,
    pub generation: CommandGeneration,
    pub picker_opening_generation: PickerOpeningGeneration,
    pub writer_active: bool,
    pub screen: Option<crate::workspaces::Screen>,
    pub picker_open: bool,
    pub picker_instance: Option<picker::PickerInstance>,
    pub project_form_ready: bool,
    pub document_menu: DocumentMenu,
    pub attention: crate::attention::Attention,
    pub editing: Option<EditingTarget>,
    pub field_restoration: Option<FieldRestoration>,
    pub keymap: recite_config::Keymap,
    /// A modal surface over the document: focus moves into it and Esc dismisses it.
    pub modal: Option<Modal>,
    /// The preview's current replies: 1 to 9 choose among the first nine.
    pub preview_choices: usize,
    pub proxy: P,
}
/// A surface that takes focus from the document until it is dismissed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    Conversion,
    Settings,
    /// The decision to keep, save or discard work before closing.
    CloseDecision,
    /// The Configure preview slip: the next run's inputs.
    PreviewInputs,
    /// A beat renamed in place, and its consequence slip.
    Rename,
}
impl Modal {
    /// Whether a press outside the surface puts it away. The preview's inputs have no backdrop
    /// and float over a live preview, so a press elsewhere means the author is done with them;
    /// the others are decisions or carry a backdrop, and close only by their own controls or Esc.
    pub fn closes_on_outside_press(self) -> bool {
        matches!(self, Self::PreviewInputs)
    }
}
pub struct Invocation {
    pub action: Action,
    pub generation: CommandGeneration,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    OpenPicker {
        search: picker::Search,
        generation: PickerOpeningGeneration,
    },
    Command(WriterCommand),
    SaveTranslation(TranslationTarget),
    SubmitPicker,
    SubmitProject,
    PaneHint(bool),
    CyclePane {
        forward: bool,
    },
    FieldFocus(Option<EditingTarget>),
    DismissDocumentMenu,
    /// Esc on a modal surface: close Settings, or keep editing rather than close.
    DismissModal(Modal),
    /// A digit key: the preview's numbered reply.
    ChoosePreview(OfferedChoice),
    /// F2 on a sidebar beat row or a map card: rename that beat in place there.
    RenameBeat(RenameTarget),
    /// Ctrl+Down and Ctrl+Up: the next or previous beat of the scene.
    StepBeat {
        forward: bool,
    },
    /// The open picker hangs from the control that opened it, at this window point.
    PlacePicker {
        x: u32,
        y: u32,
    },
    /// An inline rename's slip hangs from the heading or row being renamed, at this window point.
    PlaceRenameSlip {
        x: u32,
        y: u32,
    },
    /// The Configure preview slip's action and head, measured in the layer it floats in.
    PlaceInputsSlip(crate::trial::InputsAnchor),
}
impl std::fmt::Debug for Invocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandInvocation")
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}
impl Scope {
    /// The command context a host mounted for this scope exposes to native input.
    pub fn context<P>(
        &self,
        shortcuts: &WriterShortcuts,
        generations: Generations,
        proxy: P,
    ) -> Context<P> {
        Context {
            shortcuts: shortcuts.clone(),
            generation: generations.command,
            picker_opening_generation: generations.picker_opening,
            writer_active: self.writer.as_ref().is_some_and(|writer| {
                writer.writing && writer.screen == crate::workspaces::Screen::Write
            }) && !self.welcome
                && !self.settings
                && !self.conversion,
            picker_open: self.picker.is_some(),
            picker_instance: self
                .picker
                .as_ref()
                .map(|(instance, _, _)| instance.clone()),
            project_form_ready: self.project_form.as_ref().is_some_and(|form| form.ready),
            document_menu: self
                .writer
                .as_ref()
                .map_or(DocumentMenu::Closed, |writer| writer.document_menu),
            screen: self
                .writer
                .as_ref()
                .filter(|writer| {
                    writer.writing && !self.welcome && !self.settings && !self.conversion
                })
                .map(|writer| writer.screen),
            attention: self
                .writer
                .as_ref()
                .map(|writer| writer.attention.clone())
                .unwrap_or_default(),
            editing: self
                .writer
                .as_ref()
                .filter(|writer| {
                    writer.writing
                        && writer.screen == crate::workspaces::Screen::Write
                        && !self.welcome
                        && !self.settings
                        && !self.conversion
                        && self.picker.is_none()
                })
                .and_then(|writer| writer.editing.clone()),
            keymap: self.keymap,
            preview_choices: self
                .writer
                .as_ref()
                .filter(|writer| {
                    writer.writing && !self.welcome && !self.settings && !self.conversion
                })
                .map_or(0, |writer| writer.preview_choices),
            modal: if self.conversion {
                Some(Modal::Conversion)
            } else if self.writer.as_ref().is_some_and(|writer| writer.confirming) {
                Some(Modal::CloseDecision)
            } else if self.settings {
                Some(Modal::Settings)
            } else if self
                .writer
                .as_ref()
                .is_some_and(|writer| writer.configuring && !self.welcome)
            {
                Some(Modal::PreviewInputs)
            } else if self
                .writer
                .as_ref()
                .is_some_and(|writer| writer.renaming && !self.welcome && !self.settings)
            {
                Some(Modal::Rename)
            } else {
                None
            },
            field_restoration: self
                .writer
                .as_ref()
                .and_then(|writer| writer.field_restoration.clone()),
            proxy,
        }
    }
}

/// Command and picker-opening freshness captured by one mounted keyboard host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Generations {
    pub command: CommandGeneration,
    pub picker_opening: PickerOpeningGeneration,
}
impl Generations {
    /// Retire invocations captured before the scope or shortcuts changed.
    pub fn update(
        &mut self,
        previous: (&Scope, &WriterShortcuts),
        current: (&Scope, &WriterShortcuts),
    ) {
        if !current.0.same_command_scope(previous.0) || current.1 != previous.1 {
            self.command.advance();
        }
        if !current.0.same_picker_opening_scope(previous.0) || current.1 != previous.1 {
            self.picker_opening.advance();
        }
    }
}
