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
use std::time::Duration;

use prismata_platform::Watcher;
use prismata_platform::settings::Notices;
use prismata_ui::input::{Modifiers, Phase};
use prismata_ui::{EventOutcome, InputEvent};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{WindowAttributes, WindowId};

use crate::app::{App, Common, Error, Opener, Window};
use crate::paint::Painter;
use crate::pane::{Extent, Kind, Pane, Rest};
use crate::task::Waken;
use bridge::Bridge;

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

pub(crate) fn kind() -> Kind {
    KIND
}

pub(crate) type Events = EventLoop;

/// The event loop, and what wakes it. One that is `behind` takes no notice of the
/// person and gets none.
pub(crate) fn begin(behind: bool) -> Result<(Events, Waken), Error> {
    #[allow(unused_mut, reason = "only a Mac is asked for it")]
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "macos")]
    if behind {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder
            .with_activation_policy(ActivationPolicy::Prohibited)
            .with_default_menu(false)
            .with_activate_ignoring_other_apps(false);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = behind;
    let events = builder.build().map_err(|e| Error::Loop(e.to_string()))?;
    let proxy = events.create_proxy();
    Ok((events, Arc::new(move || proxy.wake_up())))
}

pub(crate) fn run(app: App) -> Result<(), Error> {
    let failed = Rc::new(RefCell::new(None));
    let running = Running {
        common: app.common(),
        opener: app.opener,
        windows: HashMap::new(),
        failed: Rc::clone(&failed),
    };
    app.events
        .run_app(Box::new(running))
        .map_err(|e| Error::Loop(e.to_string()))?;
    let failed = failed.borrow_mut().take();
    failed.map_or(Ok(()), Err)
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
    fn open(&mut self, events: &dyn ActiveEventLoop, mut window: Window) -> Result<(), Error> {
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
        pane.borrow()
            .set_language(bridge.platform().settings().language());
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
