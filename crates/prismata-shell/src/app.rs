//! An application, and its windows. It is written once: what runs it on each
//! system is that system's host.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use prismata_core::preferences::Preferences;
use prismata_ui::{Fonts, Guard, OnPanic, View};

use crate::host::{self, Surface};
use crate::paint::Painter;
use crate::pane::Pane;
use crate::renderer::Renderer;
use crate::task::{Context, Proxy, Spawner, Waken};

/// Why an application did not begin, or a window did not open.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The system gave no event loop: there may be no desktop.
    Loop(String),
    /// It gave no window.
    Window(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loop(why) => write!(f, "The system gave no event loop. {why}"),
            Self::Window(why) => write!(f, "The system gave no window. {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// Everything that windows of one application share.
pub(crate) struct Common {
    pub(crate) product: Preferences,
    pub(crate) fonts: Rc<Fonts>,
    pub(crate) spawner: Spawner,
    pub(crate) waken: Waken,
    pub(crate) start: Instant,
}

impl Common {
    /// The application's own clock, which only goes on.
    pub(crate) fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

pub(crate) type Make = Box<dyn FnOnce(&Common) -> Pane>;
pub(crate) type Paints = Box<dyn FnMut(Surface) -> Box<dyn Painter>>;

/// A window that is to be opened.
pub struct Window {
    pub(crate) title: String,
    pub(crate) size: (f64, f64),
    pub(crate) least: Option<(f64, f64)>,
    pub(crate) shown: bool,
    pub(crate) make: Make,
    pub(crate) paints: Paints,
}

impl fmt::Debug for Window {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Window")
            .field("title", &self.title)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// How large a window is, in points, until it says otherwise.
const SIZE: (f64, f64) = (960.0, 640.0); // lint-tokens: allow(a window's first size, which the system and the person change)

impl Window {
    /// A window that shows `describe` of its state. `state` makes that, and is
    /// given the way back to it.
    pub fn new<S, V, F>(
        title: impl Into<String>,
        state: impl FnOnce(Context<S>) -> S + 'static,
        describe: F,
    ) -> Self
    where
        S: 'static,
        V: View<S> + 'static,
        F: FnMut(&mut S) -> V + 'static,
    {
        Self {
            title: title.into(),
            size: SIZE,
            least: None,
            shown: true,
            make: Box::new(move |common| {
                let proxy = Proxy::new(Arc::clone(&common.waken));
                let context = Context {
                    proxy: proxy.clone(),
                    spawner: common.spawner.clone(),
                };
                Pane::new(
                    state(context),
                    describe,
                    common.product.clone(),
                    host::kind(),
                    Rc::clone(&common.fonts),
                    proxy,
                    Guard::new(OnPanic::default()),
                )
            }),
            paints: Box::new(|surface| Box::new(Renderer::new(surface))),
        }
    }

    /// How large it is at first, in points. A phone, a tablet and a television
    /// decide that themselves.
    #[must_use]
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.size = (width, height);
        self
    }

    /// The smallest it can be made, in points.
    #[must_use]
    pub fn least(mut self, width: f64, height: f64) -> Self {
        self.least = Some((width, height));
        self
    }

    /// It is made and not shown. A test does this.
    #[must_use]
    pub fn unseen(mut self) -> Self {
        self.shown = false;
        self
    }

    /// Who draws it, where that is not the library's own [`Renderer`]. It is asked for
    /// again where a system takes a window's surface away and gives it another,
    /// as Android does each time an application goes to the background.
    #[must_use]
    pub fn painter<P: Painter + 'static>(
        mut self,
        mut painter: impl FnMut(Surface) -> P + 'static,
    ) -> Self {
        self.paints = Box::new(move |surface| Box::new(painter(surface)));
        self
    }
}

/// Opens windows while the application runs, from its own thread.
#[derive(Clone)]
pub struct Opener {
    pub(crate) waiting: Rc<RefCell<Vec<Window>>>,
    pub(crate) ends: Rc<Cell<bool>>,
    pub(crate) waken: Waken,
}

impl fmt::Debug for Opener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opener").finish_non_exhaustive()
    }
}

impl Opener {
    /// Opens a window, soon. A phone and a television have one, and there no other
    /// is opened.
    pub fn open(&self, window: Window) {
        self.waiting.borrow_mut().push(window);
        (self.waken)();
    }

    /// Closes every window, and ends the application. On Apple's phones, tablets
    /// and televisions only the person does that, and nothing happens.
    pub fn end(&self) {
        self.ends.set(true);
        (self.waken)();
    }
}

/// An application.
pub struct App {
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    pub(crate) events: host::Events,
    pub(crate) product: Preferences,
    pub(crate) opener: Opener,
    /// Makes another window, where a person asks the system for one.
    pub(crate) another: Option<Box<dyn Fn() -> Window>>,
}

impl fmt::Debug for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

impl App {
    /// An application, on the thread it was started on: a system gives its windows
    /// to no other.
    ///
    /// # Errors
    ///
    /// [`Error::Loop`] where there is no desktop.
    pub fn new() -> Result<Self, Error> {
        Self::on(false)
    }

    /// One that never comes to the front and has no place among the applications
    /// a person sees. A test does this: on a Mac an application otherwise takes the
    /// keyboard from the one in use, with no window at all.
    ///
    /// # Errors
    ///
    /// [`Error::Loop`] where there is no desktop.
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    pub fn behind() -> Result<Self, Error> {
        Self::on(true)
    }

    fn on(behind: bool) -> Result<Self, Error> {
        let (events, waken) = host::begin(behind)?;
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        let () = events;
        Ok(Self {
            #[cfg(any(target_os = "macos", target_os = "linux", windows))]
            events,
            product: Preferences::defaults(),
            opener: Opener {
                waiting: Rc::default(),
                ends: Rc::default(),
                waken,
            },
            another: None,
        })
    }

    /// What the product sets. What the person set on their system comes first.
    #[must_use]
    pub fn product(mut self, product: Preferences) -> Self {
        self.product = product;
        self
    }

    /// Opens a window as the application begins.
    #[must_use]
    pub fn window(self, window: Window) -> Self {
        self.opener.waiting.borrow_mut().push(window);
        self
    }

    /// Makes a window when a person asks the system for another, as an iPad's do.
    /// Without this an application has only the windows it opens itself.
    #[must_use]
    pub fn another(mut self, window: impl Fn() -> Window + 'static) -> Self {
        self.another = Some(Box::new(window));
        self
    }

    /// Opens windows later.
    #[must_use]
    pub fn opener(&self) -> Opener {
        self.opener.clone()
    }

    /// Runs until the last window is closed.
    ///
    /// # Errors
    ///
    /// [`Error::Loop`] where the system ended it, and [`Error::Window`] where it
    /// gave no window at all.
    pub fn run(self) -> Result<(), Error> {
        host::run(self)
    }

    /// What its windows share. The application begins now.
    pub(crate) fn common(&self) -> Common {
        Common {
            product: self.product.clone(),
            fonts: Rc::new(Fonts::new()),
            spawner: Spawner::new(Arc::clone(&self.opener.waken)),
            waken: Arc::clone(&self.opener.waken),
            start: Instant::now(),
        }
    }
}
