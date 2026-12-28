//! Reading many sources on bounded workers, in file order (design §8.3).
//!
//! Adapted from ccusage `rust/adapters/common/src/lib.rs` at `bd7f89b`; see PROVENANCE.md
//! and THIRD-PARTY-NOTICES.md. Changes: the two `expect` panics are a
//! [`ParallelReadError`], the worker count is an explicit bound rather than
//! `available_parallelism` alone, capped at [`MAX_DEFAULT_WORKERS`] by default, a file's
//! size only orders the work ([`source_weight`]) instead of silently treating an
//! unreadable file as empty, workers pull items from one shared queue instead of fixed
//! chunks, a fallible read stops starting items after a failure, and the results keep
//! input order and are placed only once every worker has finished.
//!
//! Workers pull items heaviest first from one queue, so an underestimated weight, such as a
//! compressed file that expands more than expected, leaves the other workers free to take
//! the remaining items instead of idling behind a fixed chunk. One very large file still
//! pins one worker, which is why the caller passes a worker bound. Results are returned in
//! input order, so everything downstream of the read is a deterministic merge.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

use crate::sources::manifest::Representation;
use crate::sources::reader::LogicalSource;

/// The most workers [`default_workers`] chooses: past this, contention on the disk and
/// the allocator outweighs more decoding threads.
pub const MAX_DEFAULT_WORKERS: NonZeroUsize = match NonZeroUsize::new(8) {
    Some(workers) => workers,
    None => NonZeroUsize::MIN,
};

/// How many decoded bytes one compressed byte is assumed to expand to when ordering work;
/// zstd and gzip both shrink agent JSONL by roughly this factor.
const COMPRESSED_WEIGHT_EXPANSION: u64 = 8;

/// A worker thread panicked, which no read should do.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("a source-reading worker panicked")]
pub struct ParallelReadError;

/// The default worker bound: the machine's parallelism, at most [`MAX_DEFAULT_WORKERS`],
/// or 1 when it is unknown.
pub fn default_workers() -> NonZeroUsize {
    thread::available_parallelism().unwrap_or(NonZeroUsize::MIN).min(MAX_DEFAULT_WORKERS)
}

/// The estimated decoding work of a logical source: its primary file's length, scaled
/// for compression, or 0 when the file cannot be inspected.
///
/// The weight only orders work, so a file that changes or vanishes before it is read
/// costs speed, never correctness.
pub fn source_weight(files: &LogicalSource) -> u64 {
    let Some((path, representation)) = files.primary() else { return 0 };
    let length = std::fs::metadata(path).map_or(0, |metadata| metadata.len());
    match representation {
        Representation::Plain => length,
        Representation::Zstd | Representation::Gzip => {
            length.saturating_mul(COMPRESSED_WEIGHT_EXPANSION)
        }
    }
}

/// Item indexes heaviest first; equal weights keep input order, so the order is
/// deterministic.
fn heaviest_first(weights: &[u64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|a, b| weights.get(*b).cmp(&weights.get(*a)).then(a.cmp(b)));
    order
}

/// Applies `read` to every item on at most `workers` threads and returns the results in
/// input order.
///
/// `weight` orders the work so that large items start first; a wrong weight costs speed,
/// never correctness.
pub fn read_in_parallel<T, U, W, R>(
    items: &[T],
    workers: NonZeroUsize,
    weight: W,
    read: R,
) -> Result<Vec<U>, ParallelReadError>
where
    T: Sync,
    U: Send,
    W: Fn(&T) -> u64,
    R: Fn(&T) -> U + Sync,
{
    run_in_parallel(items, workers, weight, |_, item| read(item))
}

/// Applies a fallible `read` to every item on at most `workers` threads and returns the
/// values in input order, or the error of the first failing item in input order.
///
/// That is the error a sequential read returns. Once an item has failed, no later item
/// is started, because its result could not change the outcome; earlier items still run,
/// since one of them may fail first.
pub fn try_read_in_parallel<T, U, E, W, R>(
    items: &[T],
    workers: NonZeroUsize,
    weight: W,
    read: R,
) -> Result<Vec<U>, E>
where
    T: Sync,
    U: Send,
    E: Send + From<ParallelReadError>,
    W: Fn(&T) -> u64,
    R: Fn(&T) -> Result<U, E> + Sync,
{
    let worker_count = workers.get().min(items.len());
    if worker_count <= 1 {
        // Push one at a time and return on the first error so a failing or refused run
        // never allocates uncharged slots for skipped items.
        let mut values = Vec::new();
        for item in items {
            values.push(read(item)?);
        }
        return Ok(values);
    }
    let weights: Vec<u64> = items.iter().map(weight).collect();
    let order = heaviest_first(&weights);
    let next = AtomicUsize::new(0);
    let first_failure = AtomicUsize::new(usize::MAX);
    let (read, order, next, first_failure) = (&read, &order, &next, &first_failure);
    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            handles.push(scope.spawn(move || {
                let mut done: Vec<(usize, U)> = Vec::new();
                let mut earliest_err: Option<(usize, E)> = None;
                while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if index > first_failure.load(Ordering::Relaxed) {
                        continue;
                    }
                    let Some(item) = items.get(index) else {
                        continue;
                    };
                    match read(item) {
                        Ok(value) => {
                            if first_failure.load(Ordering::Relaxed) == usize::MAX {
                                done.push((index, value));
                            } else {
                                done.clear();
                                done.shrink_to_fit();
                            }
                        }
                        Err(error) => {
                            first_failure.fetch_min(index, Ordering::Relaxed);
                            done.clear();
                            done.shrink_to_fit();
                            if earliest_err.as_ref().is_none_or(|(seen, _)| index < *seen) {
                                earliest_err = Some((index, error));
                            }
                        }
                    }
                }
                (done, earliest_err)
            }));
        }
        let mut finished = Vec::with_capacity(handles.len());
        let mut earliest: Option<(usize, E)> = None;
        let mut panicked = false;
        for handle in handles {
            if let Ok((done, worker_err)) = handle.join() {
                if let Some((index, error)) = worker_err {
                    finished.clear();
                    if earliest.as_ref().is_none_or(|(seen, _)| index < *seen) {
                        earliest = Some((index, error));
                    }
                }
                if earliest.is_none() && !panicked {
                    finished.push(done);
                }
            } else {
                finished.clear();
                panicked = true;
            }
        }
        if panicked {
            return Err(ParallelReadError.into());
        }
        if let Some((_, error)) = earliest {
            return Err(error);
        }
        if first_failure.load(Ordering::Relaxed) != usize::MAX {
            return Err(ParallelReadError.into());
        }
        let mut results: Vec<Option<U>> = Vec::new();
        results.resize_with(items.len(), || None);
        for done in finished {
            for (index, value) in done {
                if let Some(slot) = results.get_mut(index) {
                    *slot = Some(value);
                }
            }
        }
        results.into_iter().collect::<Option<Vec<U>>>().ok_or_else(|| ParallelReadError.into())
    })
}

/// Applies a fallible `read` to every item on at most `workers` threads and consumes
/// each value as it completes, without collecting the results.
///
/// `consume` receives the item's input index and the value. Consumption order is
/// completion order, not input order. A failure still reports the first failing item in
/// input order. Once an item has failed, later items may be skipped; earlier items still
/// run.
pub fn try_read_in_parallel_for_each<T, U, E, W, R, F>(
    items: &[T],
    workers: NonZeroUsize,
    weight: W,
    read: R,
    mut consume: F,
) -> Result<(), E>
where
    T: Sync,
    U: Send,
    E: Send + From<ParallelReadError>,
    W: Fn(&T) -> u64,
    R: Fn(&T) -> Result<U, E> + Sync,
    F: FnMut(usize, U) -> Result<(), E>,
{
    if items.is_empty() {
        return Ok(());
    }
    let worker_count = workers.get().min(items.len());
    if worker_count <= 1 {
        for (index, item) in items.iter().enumerate() {
            consume(index, read(item)?)?;
        }
        return Ok(());
    }
    let weights: Vec<u64> = items.iter().map(weight).collect();
    let order = heaviest_first(&weights);
    let next = AtomicUsize::new(0);
    let first_failure = AtomicUsize::new(usize::MAX);
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..worker_count {
            let tx = tx.clone();
            let read = &read;
            let order = &order;
            let next = &next;
            let first_failure = &first_failure;
            scope.spawn(move || {
                while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if index > first_failure.load(Ordering::Relaxed) {
                        let _ = tx.send((index, None));
                        continue;
                    }
                    let Some(item) = items.get(index) else {
                        continue;
                    };
                    let result = read(item);
                    if result.is_err() {
                        first_failure.fetch_min(index, Ordering::Relaxed);
                    }
                    let _ = tx.send((index, Some(result)));
                }
            });
        }
        drop(tx);
        let mut remaining = items.len();
        let mut first_error = None;
        while remaining > 0 {
            let (index, result) = rx.recv().map_err(|_| ParallelReadError)?;
            remaining = remaining.saturating_sub(1);
            match result {
                Some(Ok(value)) if first_error.is_none() => consume(index, value)?,
                Some(Err(error)) if first_error.as_ref().is_none_or(|(seen, _)| index < *seen) => {
                    first_error = Some((index, error));
                }
                _ => {}
            }
        }
        match first_error {
            Some((_, error)) => Err(error),
            None => Ok(()),
        }
    })
}

/// Applies `read` to every item and its input index on at most `workers` threads, and
/// returns the results in input order.
fn run_in_parallel<T, U, W, R>(
    items: &[T],
    workers: NonZeroUsize,
    weight: W,
    read: R,
) -> Result<Vec<U>, ParallelReadError>
where
    T: Sync,
    U: Send,
    W: Fn(&T) -> u64,
    R: Fn(usize, &T) -> U + Sync,
{
    let worker_count = workers.get().min(items.len());
    if worker_count <= 1 {
        // Pushed one at a time, so the vector doubles as results arrive, as a worker's
        // `done` vector does. An exact-size `collect` would allocate every item's slot
        // before the first is read, while admission charges each item's share as it
        // finishes (the admission model's `join_copies`).
        let mut results = Vec::new();
        for (index, item) in items.iter().enumerate() {
            results.push(read(index, item));
        }
        return Ok(results);
    }
    let weights: Vec<u64> = items.iter().map(weight).collect();
    let order = heaviest_first(&weights);
    let next = AtomicUsize::new(0);
    let (read, order, next) = (&read, &order, &next);
    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            handles.push(scope.spawn(move || {
                let mut done = Vec::new();
                while let Some(&index) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(item) = items.get(index) {
                        done.push((index, read(index, item)));
                    }
                }
                done
            }));
        }
        // Every worker finishes before `results` is allocated, so a worker's `done` vector,
        // which doubles as it grows, never sits beside them (the admission model's
        // `join_copies`).
        let mut finished = Vec::with_capacity(handles.len());
        let mut panicked = false;
        for handle in handles {
            match handle.join() {
                Ok(done) => finished.push(done),
                Err(_) => panicked = true,
            }
        }
        if panicked {
            return Err(ParallelReadError);
        }
        let mut results: Vec<Option<U>> = Vec::new();
        results.resize_with(items.len(), || None);
        for done in finished {
            for (index, value) in done {
                if let Some(slot) = results.get_mut(index) {
                    *slot = Some(value);
                }
            }
        }
        results.into_iter().collect::<Option<Vec<U>>>().ok_or(ParallelReadError)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::num::NonZeroUsize;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{
        MAX_DEFAULT_WORKERS, ParallelReadError, default_workers, heaviest_first, read_in_parallel,
        source_weight, try_read_in_parallel, try_read_in_parallel_for_each,
    };
    use crate::sources::manifest::Representation;
    use crate::sources::reader::LogicalSource;

    fn workers(n: usize) -> NonZeroUsize {
        NonZeroUsize::new(n).unwrap()
    }

    #[test]
    fn results_keep_input_order_on_every_worker_count() {
        let items: Vec<u64> = (0..64).collect();
        let expected: Vec<u64> = items.iter().map(|item| item * 2).collect();
        for count in [1, 2, 3, 8, 64, 128] {
            let read =
                read_in_parallel(&items, workers(count), |item| *item, |item| item * 2).unwrap();
            assert_eq!(read, expected, "worker count {count}");
            let reversed =
                read_in_parallel(&items, workers(count), |item| 64 - *item, |item| item * 2)
                    .unwrap();
            assert_eq!(reversed, expected, "worker count {count}, reversed weights");
        }
        assert!(
            read_in_parallel(&[] as &[u64], workers(4), |item| *item, |item| *item)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn work_is_ordered_heaviest_first_and_stays_deterministic() {
        let weights = [100, 1, 1, 1, 100, 50];
        let order = heaviest_first(&weights);
        assert_eq!(order, vec![0, 4, 5, 1, 2, 3]);
        assert_eq!(order, heaviest_first(&weights));
    }

    #[test]
    fn a_zero_item_read_never_spawns() {
        let items = vec![7u64];
        assert_eq!(read_in_parallel(&items, workers(8), |_| 0, |item| *item).unwrap(), items);
    }

    #[test]
    fn every_item_is_read_exactly_once() {
        let items: Vec<usize> = (0..257).collect();
        let reads = AtomicUsize::new(0);
        let read = read_in_parallel(
            &items,
            workers(8),
            |item| u64::try_from(*item % 7).unwrap(),
            |item| {
                reads.fetch_add(1, Ordering::Relaxed);
                *item
            },
        )
        .unwrap();
        assert_eq!(read, items);
        assert_eq!(reads.load(Ordering::Relaxed), items.len());
    }

    #[derive(Debug, Eq, PartialEq)]
    enum Failure {
        Item(usize),
        Worker,
    }

    impl From<ParallelReadError> for Failure {
        fn from(_: ParallelReadError) -> Self {
            Self::Worker
        }
    }

    #[test]
    fn the_first_failure_in_input_order_wins_on_every_worker_count() {
        let items: Vec<usize> = (0..64).collect();
        for count in [1, 2, 3, 8, 64] {
            // Later items are heavier, so they start first and fail before item 10 does.
            let result = try_read_in_parallel(
                &items,
                workers(count),
                |item| u64::try_from(*item).unwrap(),
                |item| {
                    if *item % 10 == 0 && *item > 0 { Err(Failure::Item(*item)) } else { Ok(*item) }
                },
            );
            assert_eq!(result, Err(Failure::Item(10)), "worker count {count}");
            let values = try_read_in_parallel(
                &items,
                workers(count),
                |_| 0,
                |item| Ok::<_, Failure>(*item + 1),
            )
            .unwrap();
            assert_eq!(values, (1..=64).collect::<Vec<_>>(), "worker count {count}");
        }
    }

    #[test]
    fn ascending_weight_multi_worker_failure_returns_earliest_and_drops_ok_values() {
        use std::sync::Arc;

        struct Tracked(Arc<AtomicUsize>);
        impl Drop for Tracked {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }

        let items: Vec<usize> = (0..128).collect();
        for count in [2, 4, 8] {
            let live = Arc::new(AtomicUsize::new(0));
            // Ascending weights mean heaviest-first runs highest indices first: item 120
            // fails first, then earlier items run to find item 15 while dropping `Ok` values.
            let result = try_read_in_parallel(
                &items,
                workers(count),
                |item| u64::try_from(*item + 1).unwrap(),
                |item| {
                    if matches!(*item, 15 | 40 | 80 | 120) {
                        Err(Failure::Item(*item))
                    } else {
                        live.fetch_add(1, Ordering::Relaxed);
                        Ok(Tracked(Arc::clone(&live)))
                    }
                },
            );
            assert!(matches!(result, Err(Failure::Item(15))), "workers={count}");
            assert_eq!(live.load(Ordering::Relaxed), 0, "workers={count}: all Ok values dropped");
        }
    }

    #[test]
    fn a_sequential_fallible_read_stops_at_the_first_failure() {
        let items: Vec<usize> = (0..16).collect();
        let reads = AtomicUsize::new(0);
        let result = try_read_in_parallel(
            &items,
            workers(1),
            |_| 0,
            |item| {
                reads.fetch_add(1, Ordering::Relaxed);
                if *item == 3 { Err(Failure::Item(3)) } else { Ok(*item) }
            },
        );
        assert_eq!(result, Err(Failure::Item(3)));
        assert_eq!(reads.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn for_each_visits_every_item_once_on_every_worker_count() {
        let items: Vec<usize> = (0..64).collect();
        for count in [1, 2, 3, 8, 64] {
            let reads = AtomicUsize::new(0);
            let mut seen = Vec::new();
            try_read_in_parallel_for_each(
                &items,
                workers(count),
                |item| u64::try_from(*item % 7).unwrap(),
                |item| {
                    reads.fetch_add(1, Ordering::Relaxed);
                    Ok::<_, Failure>(*item)
                },
                |_, item| {
                    seen.push(item);
                    Ok(())
                },
            )
            .unwrap();
            seen.sort_unstable();
            assert_eq!(seen, items, "worker count {count}");
            assert_eq!(reads.load(Ordering::Relaxed), items.len(), "worker count {count}");
        }
    }

    #[test]
    fn a_panicking_worker_is_an_error() {
        let items: Vec<usize> = (0..8).collect();
        let result = read_in_parallel(
            &items,
            workers(4),
            |_| 0,
            |item| {
                assert_ne!(*item, 5, "synthetic worker panic");
                *item
            },
        );
        assert_eq!(result, Err(ParallelReadError));
    }

    #[test]
    fn the_default_worker_bound_is_capped() {
        assert!(default_workers() <= MAX_DEFAULT_WORKERS);
        assert_eq!(MAX_DEFAULT_WORKERS.get(), 8);
    }

    #[test]
    fn source_weights_scale_compressed_files_and_tolerate_missing_ones() {
        let root = tempfile::tempdir().unwrap();
        let plain = root.path().join("a.jsonl");
        let zstd = root.path().join("b.jsonl.zst");
        let gzip = root.path().join("c.jsonl.gz");
        for path in [&plain, &zstd, &gzip] {
            fs::write(path, [b'x'; 10]).unwrap();
        }

        let weight = |path: &std::path::Path, representation: Representation| {
            source_weight(&LogicalSource::single(path.to_owned(), representation))
        };
        assert_eq!(weight(&plain, Representation::Plain), 10);
        assert_eq!(weight(&zstd, Representation::Zstd), 80);
        assert_eq!(weight(&gzip, Representation::Gzip), 80);
        assert_eq!(weight(&root.path().join("missing.jsonl"), Representation::Plain), 0);
        assert_eq!(source_weight(&LogicalSource::default()), 0);
    }
}
