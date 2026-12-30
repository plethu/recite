//! Native window ownership over the toolkit-independent application shell.
#[cfg(target_os = "linux")]
mod activation;
mod conversion;
pub(super) mod keyboard;
mod opening;
pub(super) mod picker;
mod settings;
mod slot;
mod view;
mod welcome;
pub(crate) use recite_writer_app::shell::*;
use recite_writer_session::startup::LaunchOptions;
use std::ops::{Deref, DerefMut};
use xilem::winit::dpi;
use xilem::winit::error;
use xilem::{WindowId, WindowView};

pub(crate) use welcome::ProjectField;

/// The shell plus what only this native window owns: its identity, theme and measurements.
pub(super) struct App {
    shell: Shell,
    window: WindowId,
    theme: crate::presentation::Theme,
    welcome_layout: welcome::Measurements,
}
impl Deref for App {
    type Target = Shell;
    fn deref(&self) -> &Shell {
        &self.shell
    }
}
impl DerefMut for App {
    fn deref_mut(&mut self) -> &mut Shell {
        &mut self.shell
    }
}
pub(super) fn run(app: App) -> Result<(), error::EventLoopError> {
    let defaults = app.theme.initial_properties();
    crate::native_host::run(app, window, |app| app.keep_running(), defaults)
}
impl App {
    pub fn new(options: LaunchOptions) -> Result<Option<Self>, String> {
        Ok(Shell::new(options)?.map(Self::wrap))
    }
    fn wrap(mut shell: Shell) -> Self {
        shell.host = crate::native_host::services();
        let mut theme = crate::presentation::Theme::new(&recite_config::WriterConfig::default());
        theme.refresh(&shell.preferences.config.writer);
        Self {
            shell,
            window: WindowId::next(),
            theme,
            welcome_layout: Default::default(),
        }
    }
}
pub(super) fn window(app: &mut App) -> WindowView<App> {
    // Preferences may change between rebuilds; the theme cache follows them here.
    app.theme.refresh(&app.shell.preferences.config.writer);
    xilem::window(app.window, "Recite Writer", view::app(app))
        .with_default_properties(app.theme.properties.clone())
        .with_base_color(app.theme.palette.canvas)
        .with_options(|options| {
            options
                .with_initial_inner_size(dpi::LogicalSize::new(1200., 800.))
                .with_min_inner_size(dpi::LogicalSize::new(900., 650.))
                .on_close(|app: &mut App| app.request_close())
        })
}

#[cfg(test)]
pub(crate) mod tests;
