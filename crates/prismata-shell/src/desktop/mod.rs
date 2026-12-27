//! An application on a desktop: its windows, on winit's event loop.
//!
//! The loop sleeps until something comes in. A window is drawn when something in
//! it changed, once, and at rest nothing runs.

mod bridge;
mod says;
#[cfg(any(target_os = "linux", test))]
mod typist;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use prismata_core::preferences::Preferences;
use prismata_platform::Watcher;
use prismata_platform::settings::Notices;
use prismata_ui::input::{Modifiers, Phase};
use prismata_ui::{EventOutcome, Fonts, Guard, InputEvent, OnPanic, View};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{WindowAttributes, WindowId};

use crate::paint::{Painter, Picture};
use crate::pane::{Extent, Kind, Pane, Rest};
use crate::task::{Context, Proxy, Spawner, Waken};
use bridge::Bridge;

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

/// What a window is drawn on. It can be handed to a graphics library, on any
/// thread, and keeps the window for as long as it is kept.
#[derive(Clone)]
pub struct Surface(Arc<dyn winit::window::Window>);

impl fmt::Debug for Surface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Surface").field(&self.0.id()).finish()
    }
}

impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.rwh_06_window_handle().window_handle()
    }
}

impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.rwh_06_display_handle().display_handle()
    }
}

/// Everything that windows of one application share.
struct Common {
    product: Preferences,
    fonts: Rc<Fonts>,
    spawner: Spawner,
    waken: Waken,
    start: Instant,
}

impl Common {
    /// The application's own clock, which only goes on.
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

type Make = Box<dyn FnOnce(&Common) -> Pane>;
type Paints = Box<dyn FnOnce(Surface) -> Box<dyn Painter>>;

/// A window that is to be opened.
pub struct Window {
    title: String,
    size: (f64, f64),
    least: Option<(f64, f64)>,
    shown: bool,
    make: Make,
    paints: Paints,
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
                    KIND,
                    Rc::clone(&common.fonts),
                    proxy,
                    Guard::new(OnPanic::default()),
                )
            }),
            paints: Box::new(|_| Box::new(|_: &Picture<'_>| {})),
        }
    }

    /// How large it is at first, in points.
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

    /// Who draws it. Until `prismata-render` is there, nobody does.
    #[must_use]
    pub fn painter<P: Painter + 'static>(
        mut self,
        painter: impl FnOnce(Surface) -> P + 'static,
    ) -> Self {
        self.paints = Box::new(move |surface| Box::new(painter(surface)));
        self
    }
}

#[cfg(target_os = "macos")]
const KIND: Kind = Kind {
    device: prismata_ui::DeviceClass::Desktop,
    feel: prismata_ui::Feel::Mac,
};
#[cfg(not(target_os = "macos"))]
const KIND: Kind = Kind {
    device: prismata_ui::DeviceClass::Desktop,
    feel: prismata_ui::Feel::Desktop,
};

/// Opens windows while the application runs, from its own thread.
#[derive(Clone)]
pub struct Opener {
    waiting: Rc<RefCell<Vec<Window>>>,
    ends: Rc<Cell<bool>>,
    waken: Waken,
}

impl fmt::Debug for Opener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opener").finish_non_exhaustive()
    }
}

impl Opener {
    /// Opens a window, soon.
    pub fn open(&self, window: Window) {
        self.waiting.borrow_mut().push(window);
        (self.waken)();
    }

    /// Closes every window, and ends the application.
    pub fn end(&self) {
        self.ends.set(true);
        (self.waken)();
    }
}

/// An application.
#[derive(Debug)]
pub struct App {
    events: EventLoop,
    product: Preferences,
    opener: Opener,
}

impl App {
    /// An application, on the thread it was started on: a system gives its windows
    /// to no other.
    ///
    /// # Errors
    ///
    /// [`Error::Loop`] where there is no desktop.
    pub fn new() -> Result<Self, Error> {
        Self::on(EventLoop::new())
    }

    /// One that never comes to the front and has no place among the applications
    /// a person sees. A test does this: on a Mac an application otherwise takes the
    /// keyboard from the one in use, with no window at all.
    ///
    /// # Errors
    ///
    /// [`Error::Loop`] where there is no desktop.
    pub fn behind() -> Result<Self, Error> {
        #[allow(unused_mut, reason = "only a Mac is asked for it")]
        let mut builder = EventLoop::builder();
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
            builder
                .with_activation_policy(ActivationPolicy::Prohibited)
                .with_default_menu(false)
                .with_activate_ignoring_other_apps(false);
        }
        Self::on(builder.build())
    }

    fn on(events: Result<EventLoop, winit::error::EventLoopError>) -> Result<Self, Error> {
        let events = events.map_err(|e| Error::Loop(e.to_string()))?;
        let proxy = events.create_proxy();
        let waken: Waken = Arc::new(move || proxy.wake_up());
        Ok(Self {
            events,
            product: Preferences::defaults(),
            opener: Opener {
                waiting: Rc::default(),
                ends: Rc::default(),
                waken,
            },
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
        let failed = Rc::new(RefCell::new(None));
        let running = Running {
            common: Common {
                product: self.product,
                fonts: Rc::new(Fonts::new()),
                spawner: Spawner::new(Arc::clone(&self.opener.waken)),
                waken: Arc::clone(&self.opener.waken),
                start: Instant::now(),
            },
            opener: self.opener,
            windows: HashMap::new(),
            failed: Rc::clone(&failed),
        };
        self.events
            .run_app(Box::new(running))
            .map_err(|e| Error::Loop(e.to_string()))?;
        let failed = failed.borrow_mut().take();
        failed.map_or(Ok(()), Err)
    }
}

/// A window that is open.
struct Open {
    window: Arc<dyn winit::window::Window>,
    /// The bridges to the system hold it, too: a key may come through them.
    pane: Rc<RefCell<Pane>>,
    painter: Box<dyn Painter>,
    /// Dropped before the window, which it is on.
    bridge: Bridge,
    watcher: Watcher,
    /// The system says that a setting may have changed.
    noticed: Rc<Cell<bool>>,
    _notices: Notices,
    with: Modifiers,
    at: (f64, f64),
    /// It was made to be seen. Windows asks for no picture of one that was not.
    shown: bool,
}

impl Open {
    fn scale(&self) -> f64 {
        self.window.scale_factor()
    }

    fn measure(&self) {
        let size: LogicalSize<f64> = self.window.surface_size().to_logical(self.scale());
        self.pane.borrow_mut().resize(Extent {
            width: size.width,
            height: size.height,
            scale: self.scale(),
        });
    }

    fn look(&mut self) {
        let settings = self.bridge.platform().settings();
        if let Some(settings) = self.watcher.look(settings) {
            self.pane.borrow().set_settings(settings);
        }
    }

    fn point(&mut self, position: winit::dpi::PhysicalPosition<f64>) -> says::Point {
        let scale = self.scale();
        self.at = (position.x / scale, position.y / scale);
        says::Point {
            at: self.at,
            with: self.with,
        }
    }

    fn input(&self, event: &InputEvent, now: Duration) -> EventOutcome {
        self.pane.borrow().input(event, now)
    }

    fn key(&self, event: &winit::event::KeyEvent, now: Duration) {
        let heard = self.input(&InputEvent::Key(says::key(event, self.with)), now);
        // What nobody has a meaning for is written.
        if heard == EventOutcome::Ignored
            && let Some(words) = says::letters(event, self.with)
        {
            self.bridge.letters(words, &self.pane);
        }
    }

    fn hears(&mut self, event: &WindowEvent, now: Duration) {
        match event {
            WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.measure();
            }
            WindowEvent::Occluded(hidden) => self.pane.borrow_mut().set_hidden(*hidden, now),
            WindowEvent::Focused(focused) => {
                self.bridge.focused(*focused);
                if !focused {
                    let _ = self.input(&InputEvent::Away, now);
                }
            }
            WindowEvent::ThemeChanged(_) => self.look(),
            WindowEvent::ModifiersChanged(with) => self.with = says::modifiers(with.state()),
            // Those of the keys that were down as the window came are told again.
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => self.key(event, now),
            WindowEvent::PointerMoved {
                position, source, ..
            } => {
                let point = self.point(*position);
                let kind = source.clone().into();
                let event = says::pointer(kind, Phase::Move, point, None);
                let _ = self.input(&InputEvent::Pointer(event), now);
            }
            WindowEvent::PointerButton {
                state,
                position,
                button,
                ..
            } => {
                let point = self.point(*position);
                if let Some(event) = says::pressed(button, *state, point) {
                    let _ = self.input(&InputEvent::Pointer(event), now);
                    self.bridge
                        .touched(&event, *state == ElementState::Released);
                }
            }
            WindowEvent::PointerLeft { position, kind, .. } => {
                let point = position.map_or(
                    says::Point {
                        at: self.at,
                        with: self.with,
                    },
                    |at| self.point(at),
                );
                let event = says::pointer(*kind, Phase::Leave, point, None);
                let _ = self.input(&InputEvent::Pointer(event), now);
            }
            WindowEvent::MouseWheel {
                delta,
                phase,
                source,
                ..
            } => {
                let event = says::wheel(*delta, *phase, *source, self.at, self.scale());
                let _ = self.input(&InputEvent::Wheel(event), now);
            }
            #[cfg(target_os = "linux")]
            WindowEvent::Ime(event) => self.bridge.hears(event),
            #[cfg(target_os = "linux")]
            WindowEvent::DataTransferReceived { value, .. } => self.bridge.received(&**value),
            WindowEvent::RedrawRequested => self.draw(now),
            _ => {}
        }
    }

    fn draw(&mut self, now: Duration) {
        let drew = {
            let mut pane = self.pane.borrow_mut();
            // The system asks, too, when it has nothing of the window any more.
            pane.lost();
            self.window.pre_present_notify();
            pane.frame(now, &mut *self.painter)
        };
        // The pane is let go of first: the system asks back while it is told.
        if drew {
            self.bridge.frame(self.scale());
        }
    }
}

struct Running {
    common: Common,
    opener: Opener,
    windows: HashMap<WindowId, Open>,
    failed: Rc<RefCell<Option<Error>>>,
}

impl Running {
    fn open(&mut self, events: &dyn ActiveEventLoop, window: Window) -> Result<(), Error> {
        let (width, height) = window.size;
        let mut attributes = WindowAttributes::default()
            .with_title(window.title)
            .with_surface_size(LogicalSize::new(width, height))
            // The bridges are there before it is seen: Windows asks for what is
            // read as a window is shown, and does not ask again.
            .with_visible(false);
        if let Some((width, height)) = window.least {
            attributes = attributes.with_min_surface_size(LogicalSize::new(width, height));
        }
        let made = events.create_window(attributes);
        let made: Arc<dyn winit::window::Window> =
            Arc::from(made.map_err(|e| Error::Window(e.to_string()))?);
        let pane = Rc::new(RefCell::new((window.make)(&self.common)));
        let bridge = Bridge::new(&made, &pane, &self.common).ok_or_else(|| {
            Error::Window("Its keyboard and its settings could not be asked for.".to_owned())
        })?;
        pane.borrow().set_clipboard(bridge.clipboard());
        let watcher = Watcher::new(bridge.platform().settings());
        pane.borrow().set_settings(watcher.last());
        let noticed = Rc::new(Cell::new(false));
        let (notes, waken) = (Rc::clone(&noticed), Arc::clone(&self.common.waken));
        let telling = bridge.platform().settings().on_notice(Box::new(move || {
            notes.set(true);
            waken();
        }));
        let painter = (window.paints)(Surface(Arc::clone(&made)));
        let open = Open {
            window: Arc::clone(&made),
            pane,
            painter,
            bridge,
            watcher,
            noticed,
            _notices: telling,
            with: Modifiers::NONE,
            at: (0.0, 0.0),
            shown: window.shown,
        };
        open.measure();
        self.windows.insert(made.id(), open);
        if window.shown {
            made.set_visible(true);
        }
        Ok(())
    }

    fn open_all(&mut self, events: &dyn ActiveEventLoop) {
        let waiting = self.opener.waiting.take();
        for window in waiting {
            if let Err(why) = self.open(events, window) {
                *self.failed.borrow_mut() = Some(why);
            }
        }
        if self.windows.is_empty() || self.opener.ends.get() {
            self.windows.clear();
            events.exit();
        }
    }
}

impl ApplicationHandler for Running {
    fn can_create_surfaces(&mut self, events: &dyn ActiveEventLoop) {
        self.open_all(events);
    }

    fn proxy_wake_up(&mut self, events: &dyn ActiveEventLoop) {
        self.common.spawner.run();
        for open in self.windows.values_mut() {
            open.bridge.deliver();
            open.pane.borrow().bring();
            if open.noticed.take() {
                open.look();
            }
        }
        if !self.opener.waiting.borrow().is_empty() || self.opener.ends.get() {
            self.open_all(events);
        }
    }

    fn window_event(&mut self, events: &dyn ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            self.windows.remove(&id);
            if self.windows.is_empty() {
                events.exit();
            }
            return;
        }
        let now = self.common.now();
        if let Some(open) = self.windows.get_mut(&id) {
            open.hears(&event, now);
        }
    }

    fn about_to_wait(&mut self, events: &dyn ActiveEventLoop) {
        let now = self.common.now();
        let mut next: Option<Duration> = None;
        for open in self.windows.values_mut() {
            #[cfg(target_os = "linux")]
            open.bridge.exchange(events);
            open.pane.borrow().advance(now);
            let mut rest = open.pane.borrow().rest();
            if rest == Rest::Frame && !open.shown {
                open.draw(now);
                rest = open.pane.borrow().rest();
            }
            match rest {
                Rest::Frame if !open.shown => (self.common.waken)(),
                Rest::Frame => open.window.request_redraw(),
                Rest::Until(at) => next = Some(next.map_or(at, |n| n.min(at))),
                Rest::Idle => {}
            }
        }
        let at = next.and_then(|at| self.common.start.checked_add(at));
        events.set_control_flow(at.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
