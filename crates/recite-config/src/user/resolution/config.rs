use super::super::LoadedUserConfig;
use super::super::model::{
    KeyHints, Keymap, PlayConfig, TuiColorMode, TuiContrast, UserConfig, UserConfigField,
    WriterConfig, WriterPaneSide, WriterPresentation, WriterShortcuts, WriterTheme, WriterView,
};
use super::field::ResolvedField;
use super::invocation::InvocationOverrides;
use recite_ui::UiLocale;

/// Fully resolved user presentation settings with per-field provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedUserConfig {
    ui_locale: ResolvedField<UiLocale>,
    keymap: ResolvedField<Keymap>,
    key_hints: ResolvedField<KeyHints>,
    color: ResolvedField<TuiColorMode>,
    contrast: ResolvedField<TuiContrast>,
    show_unavailable_choices: ResolvedField<bool>,
    writer_confirm_exit: ResolvedField<bool>,
    writer_presentation: ResolvedField<WriterPresentation>,
    writer_view: ResolvedField<WriterView>,
    writer_pane_side: ResolvedField<WriterPaneSide>,
    writer_monochrome: ResolvedField<bool>,
    writer_shortcut_hints: ResolvedField<bool>,
    writer_shortcuts: ResolvedField<WriterShortcuts>,
    writer_theme: ResolvedField<WriterTheme>,
    writer_reduced_motion: ResolvedField<bool>,
    writer_zoom_to_pointer: ResolvedField<bool>,
}

impl ResolvedUserConfig {
    pub const fn writer_shortcuts(&self) -> &ResolvedField<WriterShortcuts> {
        &self.writer_shortcuts
    }
    pub const fn writer_shortcut_hints(&self) -> &ResolvedField<bool> {
        &self.writer_shortcut_hints
    }
    pub const fn writer_monochrome(&self) -> &ResolvedField<bool> {
        &self.writer_monochrome
    }
    pub const fn writer_presentation(&self) -> &ResolvedField<WriterPresentation> {
        &self.writer_presentation
    }
    pub const fn writer_view(&self) -> &ResolvedField<WriterView> {
        &self.writer_view
    }
    pub const fn writer_pane_side(&self) -> &ResolvedField<WriterPaneSide> {
        &self.writer_pane_side
    }
    pub const fn writer_theme(&self) -> &ResolvedField<WriterTheme> {
        &self.writer_theme
    }
    pub const fn writer_reduced_motion(&self) -> &ResolvedField<bool> {
        &self.writer_reduced_motion
    }
    pub const fn writer_zoom_to_pointer(&self) -> &ResolvedField<bool> {
        &self.writer_zoom_to_pointer
    }

    /// Whether to confirm ordinary native writer exits, with user/default provenance.
    #[must_use]
    pub const fn writer_confirm_exit(&self) -> &ResolvedField<bool> {
        &self.writer_confirm_exit
    }

    /// Returns the resolved UI settings.
    #[must_use]
    pub const fn ui(&self) -> ResolvedUiConfig<'_> {
        ResolvedUiConfig { config: self }
    }

    /// Returns the resolved play setting.
    #[must_use]
    pub const fn show_unavailable_choices(&self) -> &ResolvedField<bool> {
        &self.show_unavailable_choices
    }
}

/// Borrowed resolved UI settings.
#[derive(Clone, Copy, Debug)]
pub struct ResolvedUiConfig<'a> {
    config: &'a ResolvedUserConfig,
}

impl ResolvedUiConfig<'_> {
    /// Returns the resolved locale.
    #[must_use]
    pub const fn locale(&self) -> &ResolvedField<UiLocale> {
        &self.config.ui_locale
    }

    /// Returns the resolved keymap.
    #[must_use]
    pub const fn keymap(&self) -> &ResolvedField<Keymap> {
        &self.config.keymap
    }

    /// Returns the resolved key-hint preference.
    #[must_use]
    pub const fn key_hints(&self) -> &ResolvedField<KeyHints> {
        &self.config.key_hints
    }

    /// Returns the resolved colour preference.
    #[must_use]
    pub const fn color(&self) -> &ResolvedField<TuiColorMode> {
        &self.config.color
    }

    /// Returns the resolved contrast preference.
    #[must_use]
    pub const fn contrast(&self) -> &ResolvedField<TuiContrast> {
        &self.config.contrast
    }
}

/// Resolve user-owned fields, with an invocation override only where one is
/// settled (the keymap). No project or generated values enter this
/// resolution, keeping dialogue semantics outside user config.
pub fn resolve_user_config(
    loaded: &LoadedUserConfig,
    invocation: &InvocationOverrides,
) -> ResolvedUserConfig {
    let UserConfig {
        ui, play, writer, ..
    } = &loaded.config;
    let user = |field| loaded.field_is_explicit(field);
    let writer_defaults = WriterConfig::default();
    ResolvedUserConfig {
        ui_locale: ResolvedField::user_owned(
            UiLocale::default(),
            user(UserConfigField::UiLocale).then(|| ui.locale.clone()),
        ),
        keymap: ResolvedField::invocation_overridable(
            Keymap::default(),
            user(UserConfigField::Keymap).then_some(ui.keymap),
            invocation.keymap(),
        ),
        key_hints: ResolvedField::user_owned(
            KeyHints::default(),
            user(UserConfigField::KeyHints).then_some(ui.key_hints),
        ),
        color: ResolvedField::user_owned(
            TuiColorMode::default(),
            user(UserConfigField::Color).then_some(ui.color),
        ),
        contrast: ResolvedField::user_owned(
            TuiContrast::default(),
            user(UserConfigField::Contrast).then_some(ui.contrast),
        ),
        show_unavailable_choices: ResolvedField::user_owned(
            PlayConfig::default().show_unavailable_choices,
            user(UserConfigField::ShowUnavailableChoices).then_some(play.show_unavailable_choices),
        ),
        writer_confirm_exit: ResolvedField::user_owned(
            writer_defaults.confirm_exit,
            user(UserConfigField::WriterConfirmExit).then_some(writer.confirm_exit),
        ),
        writer_presentation: ResolvedField::user_owned(
            WriterPresentation::default(),
            user(UserConfigField::WriterPresentation).then_some(writer.presentation),
        ),
        writer_view: ResolvedField::user_owned(
            writer_defaults.view,
            user(UserConfigField::WriterView).then_some(writer.view),
        ),
        writer_pane_side: ResolvedField::user_owned(
            writer_defaults.pane_side,
            user(UserConfigField::WriterPaneSide).then_some(writer.pane_side),
        ),
        writer_monochrome: ResolvedField::user_owned(
            writer_defaults.monochrome,
            user(UserConfigField::WriterMonochrome).then_some(writer.monochrome),
        ),
        writer_shortcut_hints: ResolvedField::user_owned(
            writer_defaults.shortcut_hints,
            user(UserConfigField::WriterShortcutHints).then_some(writer.shortcut_hints),
        ),
        writer_shortcuts: ResolvedField::user_owned(
            writer_defaults.shortcuts,
            user(UserConfigField::WriterShortcuts).then(|| writer.shortcuts.clone()),
        ),
        writer_theme: ResolvedField::user_owned(
            writer_defaults.theme,
            user(UserConfigField::WriterTheme).then_some(writer.theme),
        ),
        writer_reduced_motion: ResolvedField::user_owned(
            writer_defaults.reduced_motion,
            user(UserConfigField::WriterReducedMotion).then_some(writer.reduced_motion),
        ),
        writer_zoom_to_pointer: ResolvedField::user_owned(
            writer_defaults.zoom_to_pointer,
            user(UserConfigField::WriterZoomToPointer).then_some(writer.zoom_to_pointer),
        ),
    }
}
