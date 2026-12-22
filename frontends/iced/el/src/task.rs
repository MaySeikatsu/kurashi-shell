//! The shell's tasks: futures on the main thread, a thread that waits for timers, one that works in the background. All sleep
//! while there is nothing to do.

use std::{
    cell::{Cell, RefCell},
    collections::{BinaryHeap, HashMap, VecDeque},
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    time::{Duration, Instant},
};

use futures::channel::oneshot;

type Fut = Pin<Box<dyn Future<Output = ()>>>;

/// What is ready to run, and the way to tell the event loop about it.
struct Queue {
    ready: Mutex<VecDeque<u64>>,
    poked: AtomicBool,
    poke: Box<dyn Fn() + Send + Sync>,
}

struct Woken {
    id: u64,
    queue: Arc<Queue>,
}

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.queue.push(self.id);
    }
}

impl Queue {
    fn push(&self, id: u64) {
        self.ready.lock().unwrap_or_else(|e| e.into_inner()).push_back(id);
        if !self.poked.swap(true, Ordering::AcqRel) {
            (self.poke)();
        }
    }
}

struct Inner {
    next: Cell<u64>,
    tasks: RefCell<HashMap<u64, Rc<RefCell<Option<Fut>>>>>,
    queue: Arc<Queue>,
    background: BackgroundExecutor,
}

#[derive(Clone)]
pub(crate) struct Executor(Rc<Inner>);

impl Executor {
    /// `poke` is called from any thread when [`Executor::run_ready`] has something to do.
    pub fn new(poke: impl Fn() + Send + Sync + 'static) -> Self {
        let queue = Queue { ready: Default::default(), poked: AtomicBool::new(false), poke: Box::new(poke) };
        Executor(Rc::new(Inner {
            next: Cell::new(0),
            tasks: Default::default(),
            queue: Arc::new(queue),
            background: BackgroundExecutor(()),
        }))
    }

    pub fn background(&self) -> &BackgroundExecutor {
        &self.0.background
    }

    pub fn spawn<R: 'static>(&self, f: impl Future<Output = R> + 'static) -> Task<R> {
        let id = self.0.next.get();
        self.0.next.set(id + 1);
        let (tx, rx) = oneshot::channel();
        let future: Fut = Box::pin(async move {
            let _ = tx.send(f.await);
        });
        self.0.tasks.borrow_mut().insert(id, Rc::new(RefCell::new(Some(future))));
        self.0.queue.push(id);
        Task { rx, stop: Some(Stop::Local(self.clone(), id)) }
    }

    /// Runs what is ready until nothing is. The app must be free.
    pub fn run_ready(&self) {
        self.0.queue.poked.store(false, Ordering::Release);
        loop {
            let next = self.0.queue.ready.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
            let Some(id) = next else { break };
            let Some(task) = self.0.tasks.borrow().get(&id).cloned() else { continue };
            let waker = Waker::from(Arc::new(Woken { id, queue: self.0.queue.clone() }));
            let mut slot = task.borrow_mut();
            let Some(future) = slot.as_mut() else { continue };
            if future.as_mut().poll(&mut Context::from_waker(&waker)).is_ready() {
                *slot = None;
                let done = self.0.tasks.borrow_mut().remove(&id);
                drop(done);
            }
        }
    }
}

enum Stop {
    Local(Executor, u64),
}

/// A running future. It ends when this is dropped, unless detached.
#[must_use]
pub struct Task<R> {
    rx: oneshot::Receiver<R>,
    stop: Option<Stop>,
}

impl<R> Task<R> {
    pub fn detach(mut self) {
        self.stop = None;
    }
}

impl<R> Drop for Task<R> {
    fn drop(&mut self) {
        if let Some(Stop::Local(executor, id)) = self.stop.take() {
            // (one that drops itself while it runs is let go after this turn: its slot is borrowed)
            let gone = executor.0.tasks.borrow_mut().remove(&id);
            drop(gone);
        }
    }
}

impl<R> Future for Task<R> {
    type Output = R;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<R> {
        match Pin::new(&mut self.rx).poll(cx) {
            Poll::Ready(Ok(out)) => {
                self.stop = None;
                Poll::Ready(out)
            }
            // (its worker panicked: nothing will come)
            Poll::Ready(Err(_)) | Poll::Pending => Poll::Pending,
        }
    }
}

struct Due {
    at: Instant,
    tell: oneshot::Sender<()>,
}

impl PartialEq for Due {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}
impl Eq for Due {}
impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Due {
    // (the heap gives the greatest first: the earliest is that)
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.at.cmp(&self.at)
    }
}

struct Clock {
    due: Mutex<BinaryHeap<Due>>,
    changed: Condvar,
}

fn clock() -> &'static Clock {
    static CLOCK: OnceLock<&'static Clock> = OnceLock::new();
    CLOCK.get_or_init(|| {
        let clock: &'static Clock = Box::leak(Box::new(Clock { due: Default::default(), changed: Condvar::new() }));
        let run = move || {
            let mut due = clock.due.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let now = Instant::now();
                // A timer nobody waits for any more is not worth a wake.
                due.retain(|d| !d.tell.is_canceled());
                while due.peek().is_some_and(|d| d.at <= now) {
                    if let Some(d) = due.pop() {
                        let _ = d.tell.send(());
                    }
                }
                due = match due.peek().map(|d| d.at - now) {
                    Some(wait) => clock.changed.wait_timeout(due, wait).unwrap_or_else(|e| e.into_inner()).0,
                    None => clock.changed.wait(due).unwrap_or_else(|e| e.into_inner()),
                };
            }
        };
        std::thread::Builder::new()
            .name("timers".into())
            .stack_size(64 << 10)
            .spawn(run)
            .expect("a thread for timers");
        clock
    })
}

type Job = Box<dyn FnOnce() + Send>;

fn worker() -> &'static std::sync::mpsc::Sender<Job> {
    static WORKER: OnceLock<std::sync::mpsc::Sender<Job>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let run = move || {
            for job in rx {
                job();
            }
        };
        std::thread::Builder::new().name("worker".into()).spawn(run).expect("a thread for work");
        tx
    })
}

#[derive(Clone)]
pub struct BackgroundExecutor(());

impl BackgroundExecutor {
    pub fn timer(&self, wait: Duration) -> impl Future<Output = ()> + Send + 'static {
        let (tell, rx) = oneshot::channel();
        let clock = clock();
        clock.due.lock().unwrap_or_else(|e| e.into_inner()).push(Due { at: Instant::now() + wait, tell });
        clock.changed.notify_one();
        async move {
            let _ = rx.await;
        }
    }

    /// Off the main thread, one after the other.
    pub fn spawn<R: Send + 'static>(&self, f: impl Future<Output = R> + Send + 'static) -> Task<R> {
        let (tx, rx) = oneshot::channel();
        let _ = worker().send(Box::new(move || {
            let _ = tx.send(futures::executor::block_on(f));
        }));
        Task { rx, stop: None }
    }
}
