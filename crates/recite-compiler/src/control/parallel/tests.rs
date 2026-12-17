use super::*;
use crate::control::CancellationToken;
use std::sync::Mutex;

#[test]
fn large_inputs_keep_item_order() -> Result<(), Interrupted> {
    let items: Vec<usize> = (0..64).collect();
    let threads = Mutex::new(Vec::new());
    let results = map_in_order(
        &items,
        |_| 64 * 1024,
        &CancellationToken::new(),
        |item| {
            if let Ok(mut seen) = threads.lock() {
                let id = thread::current().id();
                if !seen.contains(&id) {
                    seen.push(id);
                }
            }
            Ok(item * 2)
        },
    )?;
    assert_eq!(
        results,
        items.iter().map(|item| item * 2).collect::<Vec<_>>()
    );
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let seen = threads.lock().map(|seen| seen.len()).unwrap_or_default();
    assert!(seen >= 1 && seen <= workers.min(ANALYSIS.max_workers));
    Ok(())
}

#[test]
fn small_inputs_stay_on_the_calling_thread() -> Result<(), Interrupted> {
    let caller = thread::current().id();
    let results = map_in_order(
        &[1, 2, 3],
        |_| 16,
        &CancellationToken::new(),
        |item| {
            assert_eq!(thread::current().id(), caller);
            Ok(*item)
        },
    )?;
    assert_eq!(results, [1, 2, 3]);
    Ok(())
}

#[test]
fn an_interrupted_item_publishes_no_results() {
    let items: Vec<usize> = (0..64).collect();
    let control = CancellationToken::new();
    let result = map_in_order(
        &items,
        |_| 64 * 1024,
        &control,
        |item| {
            if *item == 40 {
                control.interrupt();
            }
            control.checkpoint().map(|()| *item)
        },
    );
    assert_eq!(result, Err(Interrupted));
}

const WIDE: FanOut = FanOut {
    max_workers: 4,
    bytes_per_worker: 1,
};

#[test]
fn the_error_returned_is_the_first_in_item_order_even_when_a_later_one_fails_first() {
    let items: Vec<usize> = (0..64).collect();
    let later_failed = AtomicBool::new(false);
    let parallel = WIDE.workers(items.len(), items.len()) > 1;
    let result = map_in_order_with(
        &items,
        WIDE,
        |_| 1,
        |_| (),
        |(), item| match *item {
            10 => {
                // On several workers, holds item 10 until another has failed item 50. Nothing
                // stops the others before then, so one reaches it.
                while parallel && !later_failed.load(Ordering::Acquire) {
                    thread::yield_now();
                }
                Err(10)
            }
            50 => {
                later_failed.store(true, Ordering::Release);
                Err(50)
            }
            item => Ok(item),
        },
    );
    assert_eq!(result, Err(10));
}

#[test]
fn each_worker_keeps_the_state_it_was_given() {
    let items: Vec<usize> = (0..64).collect();
    let made = AtomicUsize::new(0);
    let results = map_in_order_with(
        &items,
        WIDE,
        |_| 1,
        |worker| {
            made.fetch_add(1, Ordering::Relaxed);
            (worker, 0_usize)
        },
        |(worker, handled), item| {
            *handled += 1;
            Ok::<_, ()>((*item, *worker, *handled))
        },
    );
    let results = results.unwrap_or_default();
    assert_eq!(
        results.iter().map(|(item, _, _)| *item).collect::<Vec<_>>(),
        items
    );
    let workers = made.load(Ordering::Relaxed);
    assert_eq!(workers, WIDE.workers(items.len(), items.len()));
    for worker in 0..workers {
        let handled: Vec<usize> = results
            .iter()
            .filter(|(_, owner, _)| *owner == worker)
            .map(|(_, _, handled)| *handled)
            .collect();
        assert_eq!(handled, (1..=handled.len()).collect::<Vec<_>>());
    }
}

#[test]
fn workers_are_bounded_by_items_bytes_and_the_cap() {
    let policy = FanOut {
        max_workers: 4,
        bytes_per_worker: 100,
    };
    assert_eq!(policy.workers(10, 99), 1);
    assert_eq!(policy.workers(1, 10_000), 1);
    let available = thread::available_parallelism().map_or(1, usize::from);
    assert_eq!(policy.workers(10, 250), available.min(2));
    assert_eq!(policy.workers(10, 10_000), available.min(4));
}
