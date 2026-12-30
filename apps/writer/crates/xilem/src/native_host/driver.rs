use super::keyboard::Keyboard;
use masonry_winit::{AppDriver, DriverCtx, WgpuContext, WindowId};
use std::{cell::Cell, rc::Rc};
use xilem::{
    masonry::{
        app::RenderRoot,
        core::{ErasedAction, TextEvent, WidgetId},
    },
    winit::{event::WindowEvent, window::WindowId as HandleId},
};

pub(super) enum KeyboardRequest {
    Synchronize,
    Suspend,
    Reset,
    Window(HandleId, WindowEvent),
}

pub(super) struct NativeDriver<D> {
    inner: D,
    exit_requested: Rc<Cell<bool>>,
    request: Rc<Cell<Option<KeyboardRequest>>>,
    window: Option<WindowId>,
    keyboard: Keyboard,
}

impl<D> NativeDriver<D> {
    pub(super) fn new(
        inner: D,
        exit_requested: Rc<Cell<bool>>,
        request: Rc<Cell<Option<KeyboardRequest>>>,
    ) -> Self {
        Self {
            inner,
            exit_requested,
            request,
            window: None,
            keyboard: Keyboard::default(),
        }
    }

    fn exit_if_closed(&self, ctx: &mut DriverCtx<'_>) {
        if self.exit_requested.get() {
            ctx.exit();
        }
    }

    fn keyboard(&mut self, ctx: &mut DriverCtx<'_>, request: KeyboardRequest) {
        let window = self.window.filter(|_| !self.exit_requested.get());
        match request {
            KeyboardRequest::Synchronize => {
                if let Some(window) = window {
                    self.keyboard.synchronize(ctx.render_root(window));
                }
            }
            KeyboardRequest::Suspend => {
                if let Some(window) = window {
                    suspend(&mut self.keyboard, ctx.render_root(window));
                } else {
                    self.keyboard.reset();
                }
            }
            KeyboardRequest::Reset => self.keyboard.reset(),
            KeyboardRequest::Window(id, event) => {
                let consumed = window.is_some_and(|window| {
                    let window = ctx.window(window);
                    window.handle().id() == id && self.keyboard.event(window.render_root(), &event)
                });
                if !consumed {
                    self.request.set(Some(KeyboardRequest::Window(id, event)));
                }
            }
        }
    }
}

fn suspend(keyboard: &mut Keyboard, root: &mut RenderRoot) {
    keyboard.blur(root);
    // A platform can suspend without first blurring the window. Disarm held widget keys too.
    root.handle_text_event(TextEvent::WindowFocusChange(false));
}

#[cfg(test)]
mod tests;

impl<D: AppDriver> AppDriver for NativeDriver<D> {
    fn on_first_windows_created(&mut self, windows: Vec<WindowId>, ctx: &mut DriverCtx<'_>) {
        if let [window] = windows.as_slice() {
            self.window = Some(*window);
        }
        self.inner.on_first_windows_created(windows, ctx);
    }

    fn on_wgpu_ready(&mut self, wgpu: &WgpuContext<'_>) {
        self.inner.on_wgpu_ready(wgpu);
    }

    fn on_action(
        &mut self,
        window: WindowId,
        ctx: &mut DriverCtx<'_>,
        widget: WidgetId,
        action: ErasedAction,
    ) {
        self.inner.on_action(window, ctx, widget, action);
        self.exit_if_closed(ctx);
    }

    fn on_root_text_event(&mut self, window: WindowId, ctx: &mut DriverCtx<'_>, event: TextEvent) {
        self.inner.on_root_text_event(window, ctx, event);
        self.exit_if_closed(ctx);
    }

    fn on_close_window_requested(&mut self, window: WindowId, ctx: &mut DriverCtx<'_>) {
        self.inner.on_close_window_requested(window, ctx);
        self.exit_if_closed(ctx);
    }

    fn on_wake_up(&mut self, ctx: &mut DriverCtx<'_>) {
        if let Some(request) = self.request.take() {
            self.keyboard(ctx, request);
        } else {
            self.inner.on_wake_up(ctx);
            self.exit_if_closed(ctx);
        }
    }
}
