use ratatui::style::{Color, Modifier, Style};

use super::{TuiContrast, TuiSettings};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TuiPalette {
    pub(crate) color_enabled: bool,
    pub(crate) contrast: TuiContrast,
}

impl Default for TuiPalette {
    fn default() -> Self {
        Self {
            color_enabled: true,
            contrast: TuiContrast::Standard,
        }
    }
}

impl TuiPalette {
    pub(crate) fn from_settings(settings: &TuiSettings) -> Self {
        Self {
            color_enabled: settings.color_enabled(),
            contrast: settings.contrast,
        }
    }

    pub(crate) fn line_label(self) -> Style {
        self.label()
    }

    pub(crate) fn prompt_label(self) -> Style {
        self.label()
    }

    pub(crate) fn choice_label(self) -> Style {
        self.label()
    }

    pub(crate) fn condition_label(self) -> Style {
        self.label()
    }

    pub(crate) fn effect_label(self) -> Style {
        self.label()
    }

    /// Labels, rules and status: teal, the second ink, as in the rest of the CLI.
    pub(crate) fn teal(self) -> Style {
        self.color(self.accessible(Color::Cyan, Color::LightCyan))
    }

    /// People and what the player acts on: speakers, the speech gutter and choice numbers.
    pub(crate) fn plum(self) -> Style {
        self.color(self.accessible(Color::Magenta, Color::LightMagenta))
    }

    /// A result: a condition's answer.
    pub(crate) fn mint(self) -> Style {
        self.color(self.accessible(Color::Green, Color::LightGreen))
    }

    /// A stable line or choice ID.
    pub(crate) fn navy(self) -> Style {
        self.color(self.accessible(Color::Blue, Color::LightBlue))
    }

    /// A choice that cannot be taken; its words say so too.
    pub(crate) fn disabled(self) -> Style {
        self.color(self.accessible(Color::DarkGray, Color::Gray))
    }

    pub(crate) fn title(self) -> Style {
        Style::default().add_modifier(Modifier::BOLD)
    }

    pub(crate) fn speaker(self) -> Style {
        self.plum().add_modifier(Modifier::BOLD)
    }

    /// What the player acts on next.
    pub(crate) fn selected_marker(self) -> Style {
        self.emphasis()
    }

    /// Every available number is something to type, so it takes the plum; the selected row's is
    /// bold beside its marker.
    pub(crate) fn choice_chrome(self, is_selected: bool, is_available: bool) -> Style {
        match (is_selected, is_available) {
            (true, true) => self.emphasis(),
            (false, true) => self.plum(),
            (_, false) => self.disabled(),
        }
    }

    pub(crate) fn emphasis(self) -> Style {
        self.plum().add_modifier(Modifier::BOLD)
    }

    pub(crate) fn plain(self) -> Style {
        Style::default()
    }

    /// Every role label shares the second ink at normal weight, so the trace stays quieter than
    /// the speech; the words tell the roles apart.
    fn label(self) -> Style {
        self.teal()
    }

    fn accessible(self, standard: Color, accessible: Color) -> Color {
        match self.contrast {
            TuiContrast::Standard => standard,
            TuiContrast::Accessible => accessible,
        }
    }

    fn color(self, color: Color) -> Style {
        if self.color_enabled {
            Style::default().fg(color)
        } else {
            Style::default()
        }
    }
}
