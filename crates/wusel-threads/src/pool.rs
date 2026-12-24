// SPDX-License-Identifier: GPL-3.0-or-later

//! Several cores for one tick of a match.
//!
//! [`each`] does the same with every item of a list, on as many threads as people allow
//! ([`set`]), and is done when all of them are. The items are independent of each other: whoever
//! works on one sees no other. So **the result is the same with any number of threads**, as long
//! as the work asks for nothing but its item and what nobody changes meanwhile. That is what the
//! rules rely on; the results are put together in the order of the list, never in the order in
//! which they became ready.
//!
//! The threads stay and sleep while there is nothing to do: a match has up to 80 ticks in a
//! second, and starting threads takes longer than many a tick, above all on Windows. The thread
//! that asks works too. So nothing waits for a thread that does not come, and with one thread
//! everything is as if this crate did not exist.
//!
//! Work inside of work ([`each`] called by an item) is done at once on that thread.
//!
//! [`later`] does one thing in the background, while whoever asked goes on with something else.

use std::any::Any;
use std::cell::Cell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

/// Never more than this, however many cores there are: a match has not that much to do.
pub const MOST: usize = 32;

/// What people have chosen; 0: by itself.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

/// How many threads work at the same time, the one that asks included. 0: as many as there are
/// cores without one, which is left for the picture, the sound and the rest of the system.
/// It may change at any time, also in a running match.
pub fn set(threads: usize) {
    CHOSEN.store(threads.min(MOST), Ordering::Relaxed);
}

/// `act` with so many threads for whatever this thread asks for, whatever people have chosen: to
/// compare.
pub fn with<R>(threads: usize, act: impl FnOnce() -> R) -> R {
    struct Before(usize);
    impl Drop for Before {
        fn drop(&mut self) {
            HERE.set(self.0);
        }
    }
    let _before = Before(HERE.replace(threads.min(MOST)));
    act()
}

/// How many threads work at the same time.
pub fn count() -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    let chosen = match HERE.get() {
        0 => CHOSEN.load(Ordering::Relaxed),
        here => here,
    };
    match chosen {
        0 => *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, MOST)),
        n => n,
    }
}

/// Does `work` with every item (its place in the list, itself).
///
/// A panic in one of them is passed on after all others are done.
pub fn each<T: Send>(items: &mut [T], work: impl Fn(usize, &mut T) + Sync) {
    let threads = count().min(items.len());
    if threads <= 1 || BUSY.get() {
        items.iter_mut().enumerate().for_each(|(i, item)| work(i, item));
        return;
    }
    // Each item is in a cell of its own that is emptied by whoever takes it. (It could be done
    // without, but not without `unsafe`, and there are never more than some hundreds.)
    let cells: Vec<Mutex<Option<&mut T>>> = items.iter_mut().map(|item| Mutex::new(Some(item))).collect();
    all(cells.len(), threads, &|i| {
        if let Some(item) = lock(&cells[i]).take() {
            work(i, item);
        }
    });
}

/// The answers for the numbers from 0 to `count`, in their order.
pub fn map<R: Send>(count: usize, work: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let mut answers: Vec<Option<R>> = (0..count).map(|_| None).collect();
    each(&mut answers, |i, answer| *answer = Some(work(i)));
    answers.into_iter().flatten().collect()
}

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // (a panic is passed on by whoever asked)
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

thread_local! {
    /// See [`with`]; 0: nothing.
    static HERE: Cell<usize> = const { Cell::new(0) };
    /// This thread works on an item just now.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

/// Marks this thread as busy as long as it lives.
struct Busy(bool);

impl Busy {
    fn new() -> Busy {
        Busy(BUSY.replace(true))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.set(self.0);
    }
}

type Job = Box<dyn FnOnce() + Send>;

/// Something in the making, see [`later`].
pub struct Later<T> {
    /// Emptied by whoever begins with it.
    job: Arc<Mutex<Option<Job>>>,
    answer: Arc<(Mutex<Option<std::thread::Result<T>>>, Condvar)>,
}

/// Does `work` on another thread while this one goes on. With one thread it is done when somebody
/// asks for the answer, and so it is if no other thread has come to it by then.
pub fn later<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Later<T> {
    let answer = Arc::new((Mutex::new(None), Condvar::new()));
    let to = answer.clone();
    let here = HERE.get();
    let job: Job = Box::new(move || {
        let made = catch_unwind(AssertUnwindSafe(|| with(here, work)));
        *lock(&to.0) = Some(made);
        to.1.notify_all();
    });
    let job = Arc::new(Mutex::new(Some(job)));
    let threads = count();
    if threads > 1 {
        let pool = pool();
        let mut tasks = lock(&pool.tasks);
        pool.grow(&mut tasks, threads - 1);
        tasks.jobs.push_back(job.clone());
        drop(tasks);
        pool.news.notify_one();
    }
    Later { job, answer }
}

impl<T> Later<T> {
    /// The answer, as soon as it is there. A panic in the work is passed on.
    pub fn get(self) -> T {
        let job = lock(&self.job).take();
        if let Some(job) = job {
            job();
        }
        let mut answer = lock(&self.answer.0);
        loop {
            match answer.take() {
                Some(Ok(answer)) => return answer,
                Some(Err(panic)) => {
                    drop(answer);
                    resume_unwind(panic)
                }
                None => answer = self.answer.1.wait(answer).unwrap_or_else(PoisonError::into_inner),
            }
        }
    }

    /// Nothing, if no thread has begun with it: then it is not done at all.
    pub fn if_begun(self) -> Option<Later<T>> {
        let job = lock(&self.job).take();
        job.is_none().then_some(self)
    }

    /// Nobody would have to wait for it.
    pub fn is_ready(&self) -> bool {
        lock(&self.answer.0).is_some()
    }

    /// Another thread is at it. (`false` also if nobody has begun: whoever asks does it then.)
    pub fn is_running(&self) -> bool {
        lock(&self.job).is_none() && !self.is_ready()
    }
}

type Work = dyn Fn(usize) + Sync;

/// A piece of work for everybody.
struct Task {
    /// It is there only as long as [`all`] waits. (So this is no reference.)
    work: *const Work,
    items: usize,
    /// The next item nobody has taken.
    next: AtomicUsize,
    /// Threads that still may join.
    places: AtomicUsize,
    /// How many work on it, and the first panic.
    state: Mutex<(usize, Option<Box<dyn Any + Send>>)>,
    left: Condvar,
}

// SAFETY: `work` may be called by several threads at once (it is `Sync`); everything else in here
// can be sent and shared anyway.
unsafe impl Send for Task {}
unsafe impl Sync for Task {}

impl Task {
    /// Takes items until there are none.
    ///
    /// # Safety
    /// `work` has to live until this has returned.
    unsafe fn run(&self) {
        let _busy = Busy::new();
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.items {
                return;
            }
            // SAFETY: the caller says that it lives.
            let work = unsafe { &*self.work };
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| work(i))) {
                lock(&self.state).1.get_or_insert(panic);
            }
        }
    }
}

#[derive(Default)]
struct Pool {
    tasks: Mutex<Tasks>,
    news: Condvar,
}

#[derive(Default)]
struct Tasks {
    /// For several threads.
    shared: Vec<Arc<Task>>,
    /// For one each. (Those that somebody else has done already are empty.)
    jobs: VecDeque<Arc<Mutex<Option<Job>>>>,
    /// How many threads there are.
    threads: usize,
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(Pool::default)
}

impl Pool {
    /// At least so many threads, if the system gives them.
    fn grow(&'static self, tasks: &mut Tasks, threads: usize) {
        while tasks.threads < threads {
            // (as much room as the first thread of a program usually has)
            let new = std::thread::Builder::new().name(format!("wusel {}", tasks.threads + 1)).stack_size(8 << 20);
            if let Err(error) = new.spawn(|| self.serve()) {
                log::warn!("no more than {} threads: {error}", tasks.threads + 1);
                break;
            }
            tasks.threads += 1;
        }
    }

    /// What a thread does all its life. Shared work comes first: somebody waits for it.
    fn serve(&self) {
        let mut tasks = lock(&self.tasks);
        loop {
            // (whoever takes a place is counted before the lock is given back: `all` can be sure
            // that nobody comes any more once it has taken the task out of the list)
            let free = |t: &&Arc<Task>| t.places.load(Ordering::Relaxed) > 0 && t.next.load(Ordering::Relaxed) < t.items;
            if let Some(task) = tasks.shared.iter().find(free).cloned() {
                task.places.fetch_sub(1, Ordering::Relaxed);
                lock(&task.state).0 += 1;
                drop(tasks);
                // SAFETY: this thread is counted, so `all` waits for it.
                unsafe { task.run() };
                lock(&task.state).0 -= 1;
                task.left.notify_all();
                drop(task);
            } else if let Some(job) = tasks.jobs.pop_front() {
                drop(tasks);
                let job = lock(&job).take();
                if let Some(job) = job {
                    job();
                }
            } else {
                tasks = self.news.wait(tasks).unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            tasks = lock(&self.tasks);
        }
    }
}

/// `work` for every number below `items`, on up to `threads` threads.
fn all(items: usize, threads: usize, work: &(dyn Fn(usize) + Sync)) {
    // SAFETY: only the lifetime is left out, of a pointer. It is followed by `Task::run` alone, which
    // this function and the threads counted in `Task::state` call. The count is raised under the
    // lock of the list of tasks, while the task is in it. Below, the task is taken out of the list
    // and then everybody who is counted is waited for, before this function returns. It cannot
    // unwind in between: `Task::run` catches every panic, and nothing else there can fail.
    let work: *const Work = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync + '_), *const Work>(work) };
    let task = Arc::new(Task {
        work,
        items,
        next: AtomicUsize::new(0),
        places: AtomicUsize::new(threads - 1),
        state: Mutex::default(),
        left: Condvar::new(),
    });
    let pool = pool();
    let mut tasks = lock(&pool.tasks);
    pool.grow(&mut tasks, threads - 1);
    tasks.shared.push(task.clone());
    drop(tasks);
    if threads == 2 { pool.news.notify_one() } else { pool.news.notify_all() }
    // SAFETY: `work` is an argument of this function.
    unsafe { task.run() };
    lock(&pool.tasks).shared.retain(|t| !Arc::ptr_eq(t, &task));
    let mut state = lock(&task.state);
    while state.0 > 0 {
        state = task.left.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
    let panic = state.1.take();
    drop(state);
    if let Some(panic) = panic {
        resume_unwind(panic);
    }
}

#[cfg(test)]
mod tests;
