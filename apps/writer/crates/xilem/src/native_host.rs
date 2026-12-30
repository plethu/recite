//! Single-window host forwarding; command chords are handled before native text input.
mod accessibility;
mod driver;
pub(crate) mod keyboard;
mod logging;

use driver::{KeyboardRequest, NativeDriver};
use imaging_vello::VelloRenderer;
use masonry_winit::{
    EventLoop, MasonryApp, MasonryUserEvent, WakeUpEvent,
    winit::{
        application::ApplicationHandler,
        event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
        event_loop::ActiveEventLoop,
        window::WindowId,
    },
};
use recite_writer_session::typography::BUNDLED_FONTS;
use std::{cell::Cell, rc::Rc};
use xilem::{WindowView, XilemApp, XilemAppParams, masonry::core::DefaultProperties, winit::error};

pub(super) fn run<S: 'static>(
    state: S,
    window: impl FnMut(&mut S) -> WindowView<S> + 'static,
    keep_running: impl Fn(&S) -> bool + 'static,
    defaults: DefaultProperties,
) -> Result<(), error::EventLoopError> {
    logging::init();
    let event_loop = EventLoop::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let exit_requested = Rc::new(Cell::new(false));
    let params = application(state, window, keep_running, exit_requested.clone());
    let (driver, windows, params) = XilemApp::prepare(params, proxy.clone());
    let request = Rc::new(Cell::new(None));
    let driver = NativeDriver::new(driver, exit_requested, request.clone());
    let mut host = Host {
        masonry: MasonryApp::new::<VelloRenderer, _>(
            params,
            proxy,
            event_loop.owned_display_handle(),
            windows,
            defaults,
            driver,
        ),
        request,
    };
    event_loop.run_app(&mut host)
}

pub(super) fn application<S: 'static>(
    state: S,
    mut window: impl FnMut(&mut S) -> WindowView<S> + 'static,
    keep_running: impl Fn(&S) -> bool + 'static,
    exit_requested: Rc<Cell<bool>>,
) -> XilemAppParams<S, impl FnMut(&mut S) -> std::iter::Once<WindowView<S>>> {
    let params = XilemAppParams::new_with_windows(state, move |state| {
        let view = window(state);
        // Keep the window mounted until Masonry drains its signals and exits.
        if !keep_running(state) {
            exit_requested.set(true);
        }
        std::iter::once(view)
    });
    BUNDLED_FONTS.iter().fold(params, |params, (_, bytes)| {
        params.with_font(bytes.to_vec())
    })
}

struct Host {
    masonry: MasonryApp,
    request: Rc<Cell<Option<KeyboardRequest>>>,
}

impl Host {
    fn keyboard(
        &mut self,
        event_loop: &ActiveEventLoop,
        request: KeyboardRequest,
    ) -> Option<KeyboardRequest> {
        // Only the driver can borrow the render root. A synchronous wakeup runs this request
        // before Winit input reaches Masonry and flushes any focus or scrolling signals.
        self.request.set(Some(request));
        self.masonry.user_event(event_loop, WakeUpEvent.into());
        self.request.take()
    }

    fn synchronize_focus(&mut self, event_loop: &ActiveEventLoop) {
        if !self.masonry.is_suspended() {
            self.keyboard(event_loop, KeyboardRequest::Synchronize);
        }
    }
}

impl ApplicationHandler<MasonryUserEvent> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.resumed(event_loop);
    }
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        let request = if self.masonry.is_suspended() {
            KeyboardRequest::Reset
        } else {
            KeyboardRequest::Suspend
        };
        self.keyboard(event_loop, request);
        self.masonry.suspended(event_loop);
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.synchronize_focus(event_loop);
        let input = matches!(
            event,
            WindowEvent::KeyboardInput { .. }
                | WindowEvent::ModifiersChanged(_)
                | WindowEvent::Ime(_)
                | WindowEvent::Focused(false)
                | WindowEvent::CursorMoved { .. }
                | WindowEvent::CursorLeft { .. }
                | WindowEvent::MouseInput { .. }
        );
        if self.masonry.is_suspended() || !input {
            self.masonry.window_event(event_loop, id, event);
        } else if let Some(KeyboardRequest::Window(id, event)) =
            self.keyboard(event_loop, KeyboardRequest::Window(id, event))
        {
            self.masonry.window_event(event_loop, id, event);
        }
        self.synchronize_focus(event_loop);
    }
    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.masonry.device_event(event_loop, id, event);
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: MasonryUserEvent) {
        self.synchronize_focus(event_loop);
        if accessibility::accepts(&self.masonry, &event) {
            self.masonry.user_event(event_loop, event);
        }
        self.synchronize_focus(event_loop);
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.about_to_wait(event_loop);
        self.synchronize_focus(event_loop);
    }
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.masonry.new_events(event_loop, cause);
    }
    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.exiting(event_loop);
    }
    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.masonry.memory_warning(event_loop);
    }
}

/// Native services the authoring state borrows from this frontend.
pub(crate) fn services() -> recite_writer_app::Host {
    recite_writer_app::Host {
        choose_repaired_source: || {
            rfd::FileDialog::new()
                .set_title("Import repaired source")
                .add_filter("Source text", &["txt", "recite"])
                .pick_file()
        },
    }
}
