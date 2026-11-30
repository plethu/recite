//! Panic containment for every exported function.
//!
//! A panic must not unwind into the host: across `extern "C"` it aborts the whole Unity, Godot or
//! C process. Each exported function runs its body through [`contain_panics`], which turns a
//! panic into [`ReciteStatus::InternalFault`] and a last-error message.

use std::any::Any;
use std::ffi::c_char;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::error::{EMPTY_MESSAGE, ReciteStatus, set_last_error};

/// What an exported function returns after its body panicked.
pub(crate) trait PanicFallback {
    fn after_panic(message: &str) -> Self;
}

impl PanicFallback for ReciteStatus {
    fn after_panic(message: &str) -> Self {
        set_last_error(message);
        Self::InternalFault
    }
}

/// Functions without a status, such as the `_free` family, report through the last error only.
impl PanicFallback for () {
    fn after_panic(message: &str) {
        set_last_error(message);
    }
}

/// `recite_last_error_message` cannot report its own failure, so it returns the empty message.
impl PanicFallback for *const c_char {
    fn after_panic(_message: &str) -> Self {
        EMPTY_MESSAGE.as_ptr()
    }
}

/// Runs an exported function's body, containing any panic it raises.
///
/// State that a panicking body left half-updated is not trusted afterwards: the asset and
/// catalogue registries recover from poisoning because their updates replace whole values, and
/// the session registry discards its sessions. A payload whose destructor panics still aborts.
pub(crate) fn contain_panics<T: PanicFallback>(body: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(|| {
        #[cfg(test)]
        tests::panic_if_injected();
        body()
    })) {
        Ok(value) => value,
        Err(payload) => {
            T::after_panic(&format!("internal Recite fault: {}", panic_text(&*payload)))
        }
    }
}

fn panic_text(payload: &(dyn Any + Send)) -> &str {
    if let Some(text) = payload.downcast_ref::<&str>() {
        text
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text
    } else {
        "panic without a message"
    }
}

#[cfg(test)]
mod tests;
