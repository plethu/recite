//! A worker's view mounted on its own, its replies delivered through Xilem's public view boundary.
use super::mounted::Logic;
use std::time::Duration;
use xilem::{
    ViewCtx,
    core::{NoElement, View, views::fork},
    testing::ViewHarness,
    views::label,
};

/// The time a worker has to reply before a test fails.
const REPLY: Duration = Duration::from_secs(5);

/// `worker` mounted beside a caption, as an app forks a worker beside its content.
pub(crate) fn mount_worker<S: 'static, V>(
    state: S,
    worker: impl Fn() -> V + 'static,
) -> ViewHarness<S, impl Logic<S>>
where
    V: View<S, (), ViewCtx, Element = NoElement> + Send + Sync,
{
    ViewHarness::new(state, move |_: &mut S| fork(label("Worker"), worker()))
}

pub(crate) trait Replies {
    /// Waits for the worker's next reply and delivers it with any others already sent.
    fn reply(&mut self) {
        self.reply_within(REPLY);
    }
    /// As [`reply`](Self::reply), for workers whose first result legitimately takes longer.
    fn reply_within(&mut self, timeout: Duration);
}

impl<S: 'static, L: Logic<S>> Replies for ViewHarness<S, L> {
    fn reply_within(&mut self, timeout: Duration) {
        assert!(self.wait_for_message(timeout), "the worker replies");
        self.settle();
    }
}
