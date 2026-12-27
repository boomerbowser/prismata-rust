//! The life of one window, with no window in it: what comes in, when a frame is
//! drawn, and when nothing happens at all (design 01 §6).
//!
//! A host gives it what the system says, asks after each time whether there is a
//! frame to draw ([`Pane::rest`]), and sleeps for as long as that says. At rest
//! that is for ever, and the window costs nothing.

use std::fmt;
use std::rc::Rc;
use std::time::Duration;

use prismata_a11y::Source;
use prismata_core::preferences::Preferences;
use prismata_platform::SystemSettings;
use prismata_text::{Change, Typing};
use prismata_ui::access::Listened;
use prismata_ui::field::Clipboard;
use prismata_ui::{
    DeviceClass, EventOutcome, Feel, Fonts, Guard, InputEvent, KeyEvent, Root, Shared, Theme, View,
    Viewport,
};

use crate::paint::{Painter, Picture};
use crate::task::Proxy;

/// What there is to do until something comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    /// There is a frame to draw.
    Frame,
    /// Nothing before then, on the host's clock.
    Until(Duration),
    /// Nothing at all.
    Idle,
}

/// The size of a window.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Extent {
    /// How wide it is, in points.
    pub width: f64,
    /// How tall it is, in points.
    pub height: f64,
    /// How many pixels there are to a point.
    pub scale: f64,
}

/// A window's screen, whatever its state and its views are.
trait Screen {
    fn input(&self, event: &InputEvent, at: Duration) -> EventOutcome;
    fn input_meaning(&self, event: KeyEvent, means: Change, at: Duration) -> EventOutcome;
    fn advance(&self, now: Duration);
    fn wakes(&self) -> Option<Duration>;
    fn needs_frame(&self) -> bool;
    fn bring(&self);
    fn theme(&self, change: &dyn Fn(&Theme) -> Theme);
    fn lay_out(&self, viewport: &Viewport, fonts: &Fonts);
    fn paint(&self, extent: Extent, fonts: &Fonts, painter: &mut dyn Painter);
    fn clipboard(&self, clipboard: Rc<dyn Clipboard>);
    fn holds(&self) -> bool;
    fn goes_back(&self) -> bool;
}

struct Its<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> {
    root: Shared<S, V, F>,
    proxy: Proxy<S>,
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Screen for Its<S, V, F> {
    fn input(&self, event: &InputEvent, at: Duration) -> EventOutcome {
        self.root.0.borrow_mut().input(event, at)
    }

    fn input_meaning(&self, event: KeyEvent, means: Change, at: Duration) -> EventOutcome {
        self.root.0.borrow_mut().input_meaning(event, means, at)
    }

    fn advance(&self, now: Duration) {
        self.root.0.borrow_mut().advance(now);
    }

    fn wakes(&self) -> Option<Duration> {
        self.root.0.borrow().wakes()
    }

    fn needs_frame(&self) -> bool {
        self.root.0.borrow().needs_frame()
    }

    fn bring(&self) {
        let brought = self.proxy.take();
        if brought.is_empty() {
            return;
        }
        // Described once for all of them.
        self.root.0.borrow_mut().update(|state| {
            for change in brought {
                change(state);
            }
        });
    }

    fn theme(&self, change: &dyn Fn(&Theme) -> Theme) {
        let mut root = self.root.0.borrow_mut();
        let theme = change(root.theme());
        root.set_theme(theme);
    }

    fn lay_out(&self, viewport: &Viewport, fonts: &Fonts) {
        let mut root = self.root.0.borrow_mut();
        root.lay_out(viewport, fonts);
        root.take_changes();
    }

    fn paint(&self, extent: Extent, fonts: &Fonts, painter: &mut dyn Painter) {
        let root = self.root.0.borrow();
        painter.paint(&Picture {
            tree: root.tree(),
            element: root.element(),
            theme: root.theme(),
            stage: root.stage(),
            fonts,
            width: extent.width,
            height: extent.height,
            scale: extent.scale,
        });
    }

    fn clipboard(&self, clipboard: Rc<dyn Clipboard>) {
        self.root.0.borrow_mut().set_clipboard(clipboard);
    }

    fn holds(&self) -> bool {
        self.root.0.borrow().holds()
    }

    fn goes_back(&self) -> bool {
        self.root.0.borrow().goes_back()
    }
}

/// What a system is, to a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kind {
    /// The device.
    pub device: DeviceClass,
    /// How things move under the hand.
    pub feel: Feel,
}

/// One window, without the window.
pub struct Pane {
    screen: Box<dyn Screen>,
    typing: Rc<dyn Typing>,
    source: Rc<dyn Source>,
    fonts: Rc<Fonts>,
    extent: Extent,
    /// The window cannot be seen, and nothing is drawn.
    hidden: bool,
    /// Something is to be drawn that the library does not know of: the window is
    /// another size, or its picture is gone.
    stale: bool,
}

impl fmt::Debug for Pane {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pane")
            .field("extent", &self.extent)
            .field("hidden", &self.hidden)
            .field("stale", &self.stale)
            .finish_non_exhaustive()
    }
}

impl Pane {
    /// A window that shows `describe` of `state`. `proxy` is the way to that state
    /// from elsewhere.
    pub fn new<S: 'static, V: View<S> + 'static, F: FnMut(&mut S) -> V + 'static>(
        state: S,
        describe: F,
        product: Preferences,
        kind: Kind,
        fonts: Rc<Fonts>,
        proxy: Proxy<S>,
        guard: Guard,
    ) -> Self {
        let mut root = Root::with_theme(state, describe, guard, Theme::new(product));
        root.set_fonts(Rc::clone(&fonts));
        root.set_feel(kind.feel);
        root.set_device(kind.device);
        let root = Shared::new(root);
        Self {
            typing: Rc::new(root.clone()),
            source: Rc::new(Listened::new(&root)),
            screen: Box::new(Its { root, proxy }),
            fonts,
            extent: Extent::default(),
            hidden: false,
            stale: true,
        }
    }

    /// The field that has the focus, for a system's keyboard.
    #[must_use]
    pub fn typing(&self) -> Rc<dyn Typing> {
        Rc::clone(&self.typing)
    }

    /// The screen, for a system's screen reader.
    #[must_use]
    pub fn source(&self) -> Rc<dyn Source> {
        Rc::clone(&self.source)
    }

    /// Copies and pastes with the system's clipboard.
    pub fn set_clipboard(&self, clipboard: Rc<dyn Clipboard>) {
        self.screen.clipboard(clipboard);
    }

    /// The person has set something, or set it otherwise.
    pub fn set_settings(&self, settings: SystemSettings) {
        self.screen.theme(&|theme| theme.clone().system(settings));
    }

    /// The person's own language, which some letters are drawn by.
    pub fn set_language(&self, language: Option<String>) {
        let language: Option<Rc<str>> = language.map(Into::into);
        self.screen
            .theme(&|theme| theme.clone().reader(language.clone()));
    }

    /// What the person did. `at` is on the host's own clock, which only goes on.
    pub fn input(&self, event: &InputEvent, at: Duration) -> EventOutcome {
        self.screen.input(event, at)
    }

    /// A key that the system has given a meaning in a field, as a Mac does with a
    /// person's own key bindings.
    pub fn input_meaning(&self, event: KeyEvent, means: Change, at: Duration) -> EventOutcome {
        self.screen.input_meaning(event, means, at)
    }

    /// Whether a remote has hold of something, and its arrows are that's.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.screen.holds()
    }

    /// Whether Back would do something here. Where it would not, it leaves the
    /// application.
    #[must_use]
    pub fn goes_back(&self) -> bool {
        self.screen.goes_back()
    }

    /// The window is of this size now.
    pub fn resize(&mut self, extent: Extent) {
        if self.extent != extent {
            self.extent = extent;
            self.stale = true;
        }
    }

    /// The size it has.
    #[must_use]
    pub fn extent(&self) -> Extent {
        self.extent
    }

    /// The window is behind others, put away or in the background, or it is seen
    /// again. What is not seen is not drawn, and is drawn anew when it is.
    pub fn set_hidden(&mut self, hidden: bool, now: Duration) {
        if self.hidden && !hidden {
            self.stale = true;
        }
        if hidden && !self.hidden {
            // The end of what was begun would never be told.
            let _ = self.screen.input(&InputEvent::Away, now);
        }
        self.hidden = hidden;
    }

    /// The view it was shown in is gone, and there may be another. What a keyboard
    /// was composing is finished: the next one knows nothing of it, and would put
    /// its own first letter in the place of all of it.
    pub fn unseat(&mut self) {
        if self
            .typing
            .standing()
            .is_some_and(|s| s.composing.is_some())
        {
            self.typing.change(Change::Finish);
        }
        self.stale = true;
    }

    /// What was drawn is gone, as when the graphics processor was lost.
    pub fn lost(&mut self) {
        self.stale = true;
    }

    /// Takes what background work brought.
    pub fn bring(&self) {
        self.screen.bring();
    }

    /// What there is to do until something comes in.
    #[must_use]
    pub fn rest(&self) -> Rest {
        let seen = !self.hidden && self.extent.width > 0.0 && self.extent.height > 0.0;
        if seen && (self.stale || self.screen.needs_frame()) {
            return Rest::Frame;
        }
        self.screen.wakes().map_or(Rest::Idle, Rest::Until)
    }

    /// Goes on to `now`, for what no input brings: a finger that has rested for
    /// long enough.
    pub fn advance(&self, now: Duration) {
        self.screen.advance(now);
    }

    /// Lays out what changed and draws it. Returns whether it did: where there
    /// was nothing to draw nothing is.
    pub fn frame(&mut self, now: Duration, painter: &mut dyn Painter) -> bool {
        self.screen.advance(now);
        if self.rest() != Rest::Frame {
            return false;
        }
        self.stale = false;
        let viewport = Viewport {
            width: self.extent.width,
            height: Some(self.extent.height),
        };
        self.screen.lay_out(&viewport, &self.fonts);
        self.screen.paint(self.extent, &self.fonts, painter);
        true
    }
}
