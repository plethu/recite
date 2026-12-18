use std::mem;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use recite_core::compiled::BlockIndex;

use super::{BlockWalk, points};

/// A walker whose points are the block numbers it walked.
struct Numbers<'a> {
    fails: &'a [u32],
    slow: &'a [u32],
    walked: &'a AtomicUsize,
    /// Held closed, a block doesn't finish until it opens.
    gate: Option<&'a AtomicBool>,
    points: Vec<u32>,
}

impl<'a> Numbers<'a> {
    fn new(walked: &'a AtomicUsize) -> Self {
        Self {
            fails: &[],
            slow: &[],
            walked,
            gate: None,
            points: Vec::new(),
        }
    }
}

impl BlockWalk for Numbers<'_> {
    type Point = u32;
    type Error = u32;

    fn block(&mut self, index: BlockIndex) -> Result<(), u32> {
        let index = index.as_u32();
        self.walked.fetch_add(1, Ordering::Relaxed);
        if self.slow.contains(&index) {
            thread::sleep(Duration::from_millis(2));
        }
        while self.gate.is_some_and(|gate| !gate.load(Ordering::Relaxed)) {
            thread::yield_now();
        }
        if self.fails.contains(&index) {
            return Err(index);
        }
        self.points.push(index);
        Ok(())
    }

    fn take_points(&mut self) -> Vec<u32> {
        mem::take(&mut self.points)
    }
}

#[test]
fn points_come_back_in_block_order_however_many_workers_walk() {
    let walked = AtomicUsize::new(0);
    for workers in [0, 1, 2, 4, 8] {
        let found = points(1000, workers, || Numbers::new(&walked), || false);
        assert_eq!(found, Ok(Some((0..1000).collect())), "{workers} workers");
    }
    assert_eq!(
        points(0, 4, || Numbers::new(&walked), || false),
        Ok(Some(Vec::new()))
    );
}

#[test]
fn the_failure_returned_is_the_first_in_block_order() {
    let walked = AtomicUsize::new(0);
    // The blocks before 40 are slow, so the failure at 700 happens first.
    let slow = (32..40).collect::<Vec<_>>();
    let found = points(
        1000,
        4,
        || Numbers {
            fails: &[40, 700],
            slow: &slow,
            ..Numbers::new(&walked)
        },
        || false,
    );
    assert_eq!(found, Err(40));
}

#[test]
fn stopping_stops_every_worker_after_its_current_block() {
    let walked = AtomicUsize::new(0);
    let gate = AtomicBool::new(false);
    let checks = AtomicUsize::new(0);
    let caller = thread::current().id();
    let found = points(
        1000,
        4,
        || Numbers {
            // The other workers can't finish a block until the caller's thread has stopped.
            gate: (thread::current().id() != caller).then_some(&gate),
            ..Numbers::new(&walked)
        },
        || {
            let stop = checks.fetch_add(1, Ordering::Relaxed) + 1 == 5;
            if stop {
                gate.store(true, Ordering::Relaxed);
            }
            stop
        },
    );
    assert_eq!(found, Ok(None));
    assert_eq!(checks.load(Ordering::Relaxed), 5);
    // Four blocks on the caller's thread, and at most one on each other worker.
    assert!(walked.load(Ordering::Relaxed) <= 4 + 3);
}
