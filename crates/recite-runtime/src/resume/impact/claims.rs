//! The baseline's blocks walked on a few threads, each with its own walker, with the points put
//! back in block order so the report never depends on scheduling.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use recite_core::compiled::BlockIndex;

#[cfg(test)]
mod tests;

/// Blocks a worker takes at a time: few enough claims to keep them cheap, small enough that the
/// workers finish close together.
const BLOCKS_PER_CLAIM: usize = 32;

/// Workers, the caller's thread included. The analysis also runs in the language server while
/// someone writes, so it takes a few cores rather than all of them.
const MAX_WORKERS: usize = 4;

/// Walks blocks one at a time, keeping the points found since the last take.
pub(super) trait BlockWalk {
    type Point: Send;
    type Error: Send;

    fn block(&mut self, index: BlockIndex) -> Result<(), Self::Error>;

    fn take_points(&mut self) -> Vec<Self::Point>;
}

/// How many workers this machine gives the analysis. Where threads aren't available, such as on
/// WASM, the caller's thread walks alone.
pub(super) fn available_workers() -> usize {
    thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAX_WORKERS)
}

/// Every point of `blocks` blocks, in block order, walked on up to `workers` threads with a walker
/// each from `walker`. `stop` is asked on the caller's thread before each of its blocks; once it
/// answers true every worker stops before its next block and the result is `None`. The error
/// returned is the one walking the blocks in order would have stopped at.
pub(super) fn points<W: BlockWalk>(
    blocks: usize,
    workers: usize,
    walker: impl Fn() -> W + Sync,
    stop: impl Fn() -> bool,
) -> Result<Option<Vec<W::Point>>, W::Error> {
    let claims = Claims {
        blocks,
        count: blocks.div_ceil(BLOCKS_PER_CLAIM),
        // The caller's thread holds claim 0, so it asks `stop` before any block is walked.
        next: AtomicUsize::new(1),
        stopped: AtomicBool::new(false),
        failed: AtomicBool::new(false),
    };
    let workers = workers.min(claims.count).max(1);
    let mut walked = thread::scope(|scope| {
        let others = (1..workers)
            .map(|_| scope.spawn(|| claims.walk(&mut walker(), None, || false)))
            .collect::<Vec<_>>();
        let mut walked = claims.walk(&mut walker(), Some(Claim(0)), stop);
        for other in others {
            walked.extend(
                other
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            );
        }
        walked
    });
    if claims.stopped.load(Ordering::Relaxed) {
        return Ok(None);
    }
    walked.sort_unstable_by_key(|(claim, _)| *claim);
    let mut points = Vec::new();
    for (_, claimed) in walked {
        points.extend(claimed?);
    }
    Ok(Some(points))
}

/// One run of [`BLOCKS_PER_CLAIM`] blocks, numbered in block order.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Claim(usize);

type Walked<W> = Vec<(
    Claim,
    Result<Vec<<W as BlockWalk>::Point>, <W as BlockWalk>::Error>,
)>;

/// Claims are handed out in block order, so when one fails every earlier claim has been taken,
/// and a taken claim is walked to its end unless the analysis stops.
struct Claims {
    blocks: usize,
    count: usize,
    next: AtomicUsize,
    stopped: AtomicBool,
    failed: AtomicBool,
}

impl Claims {
    fn walk<W: BlockWalk>(
        &self,
        walker: &mut W,
        mut held: Option<Claim>,
        stop: impl Fn() -> bool,
    ) -> Walked<W> {
        let mut walked = Vec::new();
        while !self.failed.load(Ordering::Relaxed) {
            let claim = held
                .take()
                .unwrap_or_else(|| Claim(self.next.fetch_add(1, Ordering::Relaxed)));
            if claim.0 >= self.count {
                break;
            }
            let start = claim.0 * BLOCKS_PER_CLAIM;
            for index in start..(start + BLOCKS_PER_CLAIM).min(self.blocks) {
                if stop() {
                    self.stopped.store(true, Ordering::Relaxed);
                }
                if self.stopped.load(Ordering::Relaxed) {
                    return walked;
                }
                let index = BlockIndex::new(u32::try_from(index).unwrap_or(u32::MAX));
                if let Err(error) = walker.block(index) {
                    self.failed.store(true, Ordering::Relaxed);
                    walked.push((claim, Err(error)));
                    return walked;
                }
            }
            walked.push((claim, Ok(walker.take_points())));
        }
        walked
    }
}
