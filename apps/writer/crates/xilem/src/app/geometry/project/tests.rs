use super::*;
use crate::workspaces::{Screen, tests::ToolDriver};
use std::fs;
#[test]
fn project_screen_headers_keep_complete_buttons_inside_the_allocated_window() {
    for scale in [100, 200] {
        for relative in [
            "src/relay_hub.recite",
            "src/dialogue/scenes/relay_hub_station_history_and_courier_notes.recite",
        ] {
            let directory = support::project(recite_writer_model::FIXTURE).unwrap();
            let path = directory.path().join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, recite_writer_model::FIXTURE).unwrap();
            let mut writer = support::open(&directory).unwrap();
            writer.session.project_mut().unwrap().switch(&path).unwrap();
            writer.change(|model| {
                model.set_draft("Unsaved author text.".into());
                model.apply()?;
                Ok(())
            });
            assert!(writer.session.current_dirty());
            let mut config = writer.config.clone();
            config.writer.presentation = config
                .writer
                .presentation
                .with_value(WriterPresentationField::UiScale, scale)
                .unwrap();
            writer.configure(config.clone());
            let mut tools = ToolDriver::new(&mut writer);
            fs::write(
                &path,
                recite_writer_model::FIXTURE.replace("Would you tell me", "Could you tell me"),
            )
            .unwrap();
            writer.compare_disk_changes();
            tools.finish(&mut writer);
            writer.keep_writer_version();
            tools.finish(&mut writer);
            assert_eq!(
                writer.status,
                "Kept Writer's document and draft. The next Save replaces the inspected disk version."
            );
            let mut app = App::with_writer(writer);
            app.preferences.config = config;
            let mut mounted = mount(app, page);
            for width in [900, 1280, 2040] {
                mounted
                    .harness_mut()
                    .process_window_event(WindowEvent::Resize((width, 720).into()));
                for screen in [Screen::External, Screen::Settings, Screen::Localisation] {
                    mounted
                        .state_mut()
                        .writer
                        .as_mut()
                        .unwrap()
                        .workspaces
                        .screen = screen;
                    mounted.settle();
                    let left = mounted.state().writer.as_ref().unwrap().navigation_width() + 16.;
                    // A sheet carries its link in its head, beside its close, not in the toolbar.
                    for title in ["Back", "Forward", "Return to writing", "Workspace", "Save"] {
                        let bounds = mounted.bounds(Query::new().name(title).role(Role::Button));
                        assert!(
                            // Pixel snapping may round a fractional label's button up by
                            // one pixel past its own decoration; that is not clipping.
                            bounds.x0 >= left - 0.01
                                && bounds.x1 <= f64::from(width) - 16. + 1.01
                                && bounds.y0 >= 0.
                                && bounds.y1 <= 720.,
                            "{title}, {relative}, {width}px, {scale}%: {bounds:?}"
                        );
                    }
                }
            }
            assert!(
                mounted
                    .state()
                    .writer
                    .as_ref()
                    .unwrap()
                    .session
                    .current_dirty()
            );
        }
    }
}
