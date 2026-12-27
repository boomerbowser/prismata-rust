//! Work that is not done yet (design 01 §8). The library has no runtime of its
//! own: a future is polled on the window's thread, between frames, and one that
//! waits costs nothing.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Wake, Waker};

/// Wakes the window's thread, from any other.
pub type Waken = Arc<dyn Fn() + Send + Sync>;

type Work = Pin<Box<dyn Future<Output = ()>>>;

/// The tasks that can go on, by their numbers.
#[derive(Default)]
struct Ready(Mutex<Vec<u64>>);

impl Ready {
    fn push(&self, id: u64) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !all.contains(&id) {
            all.push(id);
        }
    }

    fn take(&self) -> Vec<u64> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

struct Bell {
    id: u64,
    ready: Arc<Ready>,
    waken: Waken,
}

impl Wake for Bell {
    fn wake(self: Arc<Self>) {
        self.ready.push(self.id);
        (self.waken)();
    }
}

struct Tasks {
    all: RefCell<HashMap<u64, Work>>,
    next: Cell<u64>,
    ready: Arc<Ready>,
    waken: Waken,
}

/// Runs futures on the window's own thread. They need not be `Send`.
#[derive(Clone)]
pub struct Spawner(Rc<Tasks>);

impl fmt::Debug for Spawner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.0.all.try_borrow().map_or(0, |all| all.len());
        f.debug_struct("Spawner").field("tasks", &count).finish()
    }
}

impl Spawner {
    /// One that calls `waken` when there is something to go on with. The host then
    /// calls [`run`](Self::run) on its own thread.
    #[must_use]
    pub fn new(waken: Waken) -> Self {
        Self(Rc::new(Tasks {
            all: RefCell::default(),
            next: Cell::new(0),
            ready: Arc::default(),
            waken,
        }))
    }

    /// Begins `work`. It goes on until it is done, or the application ends.
    pub fn spawn(&self, work: impl Future<Output = ()> + 'static) {
        let id = self.0.next.get();
        self.0.next.set(id.wrapping_add(1));
        self.0.all.borrow_mut().insert(id, Box::pin(work));
        self.0.ready.push(id);
        (self.0.waken)();
    }

    /// Goes on with every task that can. What becomes ready meanwhile waits for
    /// the next time, so that a task that is never done does not stop the window.
    pub fn run(&self) {
        for id in self.0.ready.take() {
            // Nothing is held while it runs: it may begin others.
            let work = self.0.all.borrow_mut().remove(&id);
            let Some(mut work) = work else {
                continue;
            };
            let bell = Waker::from(Arc::new(Bell {
                id,
                ready: Arc::clone(&self.0.ready),
                waken: Arc::clone(&self.0.waken),
            }));
            let poll = work
                .as_mut()
                .poll(&mut std::task::Context::from_waker(&bell));
            if poll == Poll::Pending {
                self.0.all.borrow_mut().insert(id, work);
            }
        }
    }

    /// How many are not done.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.0.all.borrow().len()
    }
}

type Update<S> = Box<dyn FnOnce(&mut S) + Send>;

/// The way from any thread to a window's state.
pub struct Proxy<S> {
    brought: Arc<Mutex<Vec<Update<S>>>>,
    waken: Waken,
}

impl<S> Clone for Proxy<S> {
    fn clone(&self) -> Self {
        Self {
            brought: Arc::clone(&self.brought),
            waken: Arc::clone(&self.waken),
        }
    }
}

impl<S> fmt::Debug for Proxy<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Proxy").finish_non_exhaustive()
    }
}

impl<S> Proxy<S> {
    /// One that calls `waken` when something was brought.
    #[must_use]
    pub fn new(waken: Waken) -> Self {
        Self {
            brought: Arc::default(),
            waken,
        }
    }

    /// Changes the state on the window's own thread, soon. The window is
    /// described again after it. Where the window is closed, nothing happens.
    pub fn update(&self, change: impl FnOnce(&mut S) + Send + 'static) {
        let mut brought = self.brought.lock().unwrap_or_else(PoisonError::into_inner);
        brought.push(Box::new(change));
        drop(brought);
        (self.waken)();
    }

    /// What was brought since the last time, the first first.
    pub(crate) fn take(&self) -> Vec<Update<S>> {
        std::mem::take(&mut *self.brought.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// What a window's state is made with.
pub struct Context<S> {
    /// The way back to this state, from any thread.
    pub proxy: Proxy<S>,
    /// Runs futures beside the window.
    pub spawner: Spawner,
}

impl<S> fmt::Debug for Context<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Context").finish_non_exhaustive()
    }
}
