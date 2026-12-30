use masonry_winit::{MasonryApp, MasonryUserEvent};

pub(super) fn accepts(masonry: &MasonryApp, event: &MasonryUserEvent) -> bool {
    !(masonry.is_suspended()
        && matches!(
            event,
            MasonryUserEvent::AccessKit(_, accesskit_winit::WindowEvent::ActionRequested(_))
        ))
}

#[cfg(test)]
mod tests;
