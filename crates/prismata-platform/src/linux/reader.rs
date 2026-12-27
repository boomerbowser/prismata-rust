//! What Orca and the rest read on Linux, through AT-SPI (design 08 §3).
//!
//! The adapter answers on a thread of its own, and the library is on the
//! application's. So what is asked waits here for the application, which its
//! `wake` calls.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use accesskit_unix::Adapter;
use prismata_a11y::accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, Rect, Role,
    TreeId, TreeInfo, TreeUpdate,
};
use prismata_a11y::{Plain, Source};

/// What the adapter's thread leaves for the application's.
struct Shared {
    wake: Box<dyn Fn() + Send + Sync>,
    active: AtomicBool,
    /// All of it is wanted, and not what differs.
    fresh: AtomicBool,
    asked: Mutex<Vec<ActionRequest>>,
}

#[derive(Clone)]
struct Handler(Arc<Shared>);

impl ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.fresh.store(true, Ordering::SeqCst);
        self.0.active.store(true, Ordering::SeqCst);
        // It is told with the next frame, from the thread that has it.
        (self.0.wake)();
        None
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        let mut asked = self.0.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(request);
        drop(asked);
        (self.0.wake)();
    }
}

impl DeactivationHandler for Handler {
    fn deactivate_accessibility(&mut self) {
        self.0.active.store(false, Ordering::SeqCst);
    }
}

/// Lets assistive technology read and work a window.
///
/// Nothing is told until something asks.
pub struct LinuxReader {
    shared: Arc<Shared>,
    source: Plain,
    adapter: RefCell<Adapter>,
}

impl core::fmt::Debug for LinuxReader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LinuxReader")
            .field("active", &self.shared.active.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

impl LinuxReader {
    /// Reads `source`. `wake` is called on another thread whenever something was
    /// asked. It asks the application's own loop to call [`deliver`](Self::deliver)
    /// and to draw a frame.
    #[must_use]
    pub fn new(source: Rc<dyn Source>, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            wake: Box::new(wake),
            active: AtomicBool::new(false),
            fresh: AtomicBool::new(false),
            asked: Mutex::default(),
        });
        let handler = Handler(Arc::clone(&shared));
        Self {
            shared,
            source: Plain::new(source).writing(),
            adapter: RefCell::new(Adapter::new(handler.clone(), handler.clone(), handler)),
        }
    }

    /// Does what was asked. For the application's own thread, whenever `wake` was
    /// called.
    pub fn deliver(&self) {
        // Nothing is held while it is done: more may be asked meanwhile.
        let asked = std::mem::take(
            &mut *self
                .shared
                .asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for request in asked {
            self.source.act(&request);
        }
    }

    /// Tells what the last frame changed. A host calls this after each. `scale` is
    /// how many pixels the window has to a point.
    pub fn frame(&self, scale: f64) {
        if !self.shared.active.load(Ordering::SeqCst) {
            return;
        }
        self.source.set_scale(scale);
        let told = self.source.changes();
        if told.update.is_none() && !self.shared.fresh.load(Ordering::SeqCst) {
            return;
        }
        // Someone may come between the two lines above, and wants all of it then.
        // So that is asked where nobody can come between.
        self.adapter.borrow_mut().update_if_active(|| {
            let whole = self.shared.fresh.swap(false, Ordering::SeqCst);
            let whole = whole.then(|| self.source.whole()).flatten();
            whole.or(told.update).unwrap_or_else(nothing)
        });
    }

    /// The window has the keyboard, or no longer.
    pub fn focused(&self, focused: bool) {
        self.adapter.borrow_mut().update_window_focus_state(focused);
    }

    /// Where the window stands on the screen, with its frame and without it, in
    /// pixels. Only X11 tells an application that, and on Wayland this is not
    /// called.
    pub fn placed(&self, outer: Rect, inner: Rect) {
        self.adapter
            .borrow_mut()
            .set_root_window_bounds(outer, inner);
    }
}

/// A window with nothing in it, for the moment that the library has no answer.
fn nothing() -> TreeUpdate {
    let window = NodeId(u64::MAX);
    TreeUpdate {
        nodes: vec![(window, Node::new(Role::Window))],
        tree: Some(TreeInfo::new(window)),
        tree_id: TreeId::ROOT,
        focus: window,
    }
}
