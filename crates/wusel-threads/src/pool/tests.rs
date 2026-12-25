use super::*;
use std::collections::BTreeSet;
use std::time::Duration;

#[test]
fn everything_is_done_once() {
    for threads in [1, 2, 3, 8, 32] {
        with(threads, || {
            for n in [0usize, 1, 2, 7, 100, 1000] {
                let mut items: Vec<usize> = vec![0; n];
                each(&mut items, |i, item| *item += i + 1);
                assert!(items.iter().enumerate().all(|(i, item)| *item == i + 1), "{threads} threads, {n} items");
                assert_eq!(map(n, |i| i * i), (0..n).map(|i| i * i).collect::<Vec<_>>());
            }
        });
    }
}

#[test]
fn short_work_again_and_again() {
    with(8, || {
        let mut sums = vec![0u64; 5];
        for round in 0..20_000u64 {
            each(&mut sums, |i, sum| *sum += round * i as u64);
        }
        let all: u64 = (0..20_000).sum();
        assert_eq!(sums, (0..5).map(|i| i * all).collect::<Vec<u64>>());
    });
}

#[test]
fn several_threads_take_part() {
    with(4, || {
        let who = map(64, |_| {
            std::thread::sleep(Duration::from_millis(2));
            format!("{:?}", std::thread::current().id())
        });
        let who: BTreeSet<String> = who.into_iter().collect();
        assert!((2..=4).contains(&who.len()), "{who:?}");
    });
}

#[test]
fn work_inside_of_work() {
    with(4, || {
        let sums = map(20, |i| map(20, |k| i * k).into_iter().sum::<usize>());
        assert_eq!(sums, (0..20).map(|i| i * 190).collect::<Vec<_>>());
    });
}

/// Several matches in one program, as tests and tournaments have them.
#[test]
fn many_ask_at_the_same_time() {
    std::thread::scope(|s| {
        for t in 0..6usize {
            s.spawn(move || {
                with(2 + t, || {
                    for n in 0..500usize {
                        assert_eq!(map(17, |i| i * n + t), (0..17).map(|i| i * n + t).collect::<Vec<_>>());
                    }
                });
            });
        }
    });
}

#[test]
fn a_panic_comes_through_and_the_threads_go_on() {
    with(4, || {
        let mut done = vec![false; 50];
        let quiet = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let panic = catch_unwind(AssertUnwindSafe(|| {
            each(&mut done, |i, d| {
                assert!(i != 13, "thirteen");
                *d = true;
            });
        }));
        std::panic::set_hook(quiet);
        assert_eq!(panic.unwrap_err().downcast_ref::<&str>(), Some(&"thirteen"));
        assert_eq!(done.iter().filter(|d| **d).count(), 49, "all others are done");
        assert_eq!(map(9, |i| i), (0..9).collect::<Vec<_>>());
    });
}

#[test]
fn as_many_as_somebody_wants() {
    assert!(count() >= 1);
    with(5, || {
        assert_eq!(count(), 5);
        with(1000, || assert_eq!(count(), MOST));
        assert_eq!(count(), 5);
    });
}

#[test]
fn something_in_the_background() {
    for threads in [1, 2, 8] {
        with(threads, || {
            let all: Vec<_> = (0..200usize).map(|i| later(move || map(5, |k| i * k).into_iter().sum::<usize>())).collect();
            // (meanwhile something else)
            assert_eq!(map(30, |i| i), (0..30).collect::<Vec<_>>());
            for (i, l) in all.into_iter().enumerate() {
                assert_eq!(l.get(), i * 10, "{threads} threads");
            }
        });
    }
}

#[test]
fn nobody_waits_for_a_thread_that_does_not_come() {
    with(2, || {
        // the only other thread is busy for a long time
        let long = later(|| std::thread::sleep(Duration::from_secs(2)));
        std::thread::sleep(Duration::from_millis(50));
        let begun = std::time::Instant::now();
        let short = later(|| 7);
        assert_eq!(short.get(), 7);
        assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        long.get();
    });
}

#[test]
fn a_panic_in_the_background_comes_with_the_answer() {
    with(3, || {
        let answer = later(|| if count() > 0 { std::panic::resume_unwind(Box::new("no")) } else { 1 });
        let panic = catch_unwind(AssertUnwindSafe(|| answer.get())).unwrap_err();
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"no"));
        assert_eq!(later(|| 3).get(), 3);
    });
}

#[test]
fn what_nobody_has_begun_is_not_done() {
    let done = Arc::new(AtomicUsize::new(0));
    let work = |done: &Arc<AtomicUsize>| {
        let done = done.clone();
        later(move || done.fetch_add(1, Ordering::Relaxed))
    };
    with(1, || assert!(work(&done).if_begun().is_none()));
    assert_eq!(done.load(Ordering::Relaxed), 0);
    with(2, || {
        let one = work(&done);
        while !one.is_ready() {
            std::thread::yield_now();
        }
        assert_eq!(one.if_begun().map(Later::get), Some(0));
    });
    assert_eq!(done.load(Ordering::Relaxed), 1);
}
