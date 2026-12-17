//! Ordered fan-out of independent per-document work.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use super::{Interrupted, WorkControl};

/// How far a fan-out spreads: at most `max_workers` threads, each with at least
/// `bytes_per_worker` of input, so start-up and per-worker state stay repaid.
#[derive(Clone, Copy, Debug)]
pub struct FanOut {
    pub max_workers: usize,
    pub bytes_per_worker: usize,
}

impl FanOut {
    /// How many threads `items` of `bytes` total get; one means the caller's thread.
    #[must_use]
    pub fn workers(self, items: usize, bytes: usize) -> usize {
        thread::available_parallelism()
            .map_or(1, usize::from)
            .min(self.max_workers)
            .min(items)
            .min(bytes / self.bytes_per_worker.max(1))
            .max(1)
    }
}

/// Each worker's allocator arena keeps its own peak working set, about 7.5 MiB
/// per extra worker on the large synthetic project. Two workers keep peak RSS
/// within the LSP regression budget while cutting its index time by a third.
const ANALYSIS: FanOut = FanOut {
    max_workers: 2,
    bytes_per_worker: 64 * 1024,
};

/// Applies `work` to every item and returns the results in item order.
///
/// Items run on up to two scoped worker threads once their combined `bytes`
/// repay it; otherwise they run in order on the caller's thread. Results never
/// depend on scheduling. The first interruption stops the remaining items and
/// is returned; no partial result is published.
pub fn map_in_order<T, R>(
    items: &[T],
    bytes: impl Fn(&T) -> usize,
    control: &dyn WorkControl,
    work: impl Fn(&T) -> Result<R, Interrupted> + Sync,
) -> Result<Vec<R>, Interrupted>
where
    T: Sync,
    R: Send,
{
    let results = map_in_order_with(items, ANALYSIS, bytes, |_| (), |(), item| work(item))?;
    control.checkpoint()?;
    Ok(results)
}

/// Like [`map_in_order`], with state each worker owns, made on the caller's
/// thread by `state(worker)`, and any error type.
///
/// The first error stops items not yet claimed. The error returned is the one
/// at the lowest item index, which is the error running the items in order
/// would have stopped at: every earlier item had been claimed, and every
/// claimed item runs.
pub fn map_in_order_with<T, S, R, E>(
    items: &[T],
    fan_out: FanOut,
    bytes: impl Fn(&T) -> usize,
    mut state: impl FnMut(usize) -> S,
    work: impl Fn(&mut S, &T) -> Result<R, E> + Sync,
) -> Result<Vec<R>, E>
where
    T: Sync,
    S: Send,
    R: Send,
    E: Send,
{
    let workers = fan_out.workers(items.len(), items.iter().map(bytes).sum());
    if workers < 2 {
        let mut state = state(0);
        return items.iter().map(|item| work(&mut state, item)).collect();
    }
    let next = AtomicUsize::new(0);
    let stopped = AtomicBool::new(false);
    let failed = Mutex::new(None::<(usize, E)>);
    let run = |mut state: S| {
        let mut done = Vec::new();
        loop {
            // Checked before claiming, so every claimed item runs.
            if stopped.load(Ordering::Relaxed) {
                return done;
            }
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else {
                return done;
            };
            match work(&mut state, item) {
                Ok(result) => done.push((index, result)),
                Err(error) => {
                    stopped.store(true, Ordering::Relaxed);
                    let mut failed = failed
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if failed.as_ref().is_none_or(|(first, _)| index < *first) {
                        *failed = Some((index, error));
                    }
                    return done;
                }
            }
        }
    };
    let run = &run;
    let states: Vec<S> = (0..workers).map(&mut state).collect();
    let mut indexed = Vec::with_capacity(items.len());
    thread::scope(|scope| {
        // Collected so every worker starts before the first is joined.
        let handles: Vec<_> = states
            .into_iter()
            .map(|state| scope.spawn(move || run(state)))
            .collect();
        for handle in handles {
            indexed.extend(
                handle
                    .join()
                    .unwrap_or_else(|payload| std::panic::resume_unwind(payload)),
            );
        }
    });
    if let Some((_, error)) = failed
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
    {
        return Err(error);
    }
    indexed.sort_unstable_by_key(|(index, _)| *index);
    Ok(indexed.into_iter().map(|(_, result)| result).collect())
}

#[cfg(test)]
mod tests;
