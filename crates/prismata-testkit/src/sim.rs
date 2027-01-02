//! A simulated host: a screen driven by the virtual clock and simulated input
//! (design 09 §5: input scripts, on a simulated host).

use std::rc::Rc;
use std::time::Duration;

use prismata_ui::input::{
    Button, Modifiers, Phase, PointerEvent, PointerKind, WheelEvent, WheelPhase,
};
use prismata_ui::{
    Canvas, DeviceClass, EventOutcome, Feel, Fonts, Guard, InputEvent, Key, KeyEvent, OnPanic,
    Root, Theme, View, Viewport,
};

use crate::picture::{self, DrawError, Shot};
use crate::snapshot;
use crate::time::{Clock, FRAME};

/// How many frames a screen may take to come to rest before it is said not to.
const FRAMES: u32 = 2000;

/// The window a [`Setup`] starts with when a test does not name one: 480
/// points wide and 640 tall, as the library's own tests open their screens.
/// Not a design value.
pub const DEFAULT_VIEWPORT: Viewport = Viewport {
    width: 480.0,        // lint-tokens: allow(default test window width)
    height: Some(640.0), // lint-tokens: allow(default test window height)
};

const DOWN: Phase = Phase::Down(Button::Primary);
const UP: Phase = Phase::Up(Button::Primary);

/// How a [`Host`] is opened: its window, its theme and its guard.
pub struct Setup {
    /// The window, in points.
    pub viewport: Viewport,
    /// Pixels to a point, for the accessibility tree and pictures.
    pub scale: f64,
    /// The theme, or core's own where `None`.
    pub theme: Option<Theme>,
    /// How a finger behaves.
    pub feel: Feel,
    /// What kind of device it is.
    pub device: DeviceClass,
    /// Where the virtual clock starts.
    pub clock: Clock,
    /// What happens when the application's callback panics.
    pub guard: Guard,
    /// The fonts to lay out with. Bundled Manrope by default, so every machine
    /// lays out alike.
    pub fonts: Rc<Fonts>,
}

impl Default for Setup {
    fn default() -> Self {
        Self::new()
    }
}

impl Setup {
    /// The defaults: [`DEFAULT_VIEWPORT`], scale 1, core's theme, a desktop's
    /// feel, a phone, a clock at [`Clock::new`], panics propagated, and bundled
    /// fonts.
    #[must_use]
    pub fn new() -> Self {
        Self {
            viewport: DEFAULT_VIEWPORT,
            scale: 1.0,
            theme: None,
            feel: Feel::Desktop,
            device: DeviceClass::Phone,
            clock: Clock::new(),
            guard: Guard::new(OnPanic::Propagate),
            fonts: Rc::new(Fonts::bundled()),
        }
    }

    /// The window to lay out in.
    #[must_use]
    pub const fn viewport(mut self, viewport: Viewport) -> Self {
        self.viewport = viewport;
        self
    }

    /// Pixels to a point.
    #[must_use]
    pub const fn scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }

    /// The theme to draw with.
    #[must_use]
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// How a finger behaves.
    #[must_use]
    pub const fn feel(mut self, feel: Feel) -> Self {
        self.feel = feel;
        self
    }

    /// What kind of device it is.
    #[must_use]
    pub const fn device(mut self, device: DeviceClass) -> Self {
        self.device = device;
        self
    }

    /// Where the virtual clock starts.
    #[must_use]
    pub const fn clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// What happens when the application's callback panics.
    #[must_use]
    pub fn guard(mut self, guard: Guard) -> Self {
        self.guard = guard;
        self
    }

    /// The fonts to lay out with.
    #[must_use]
    pub fn fonts(mut self, fonts: Rc<Fonts>) -> Self {
        self.fonts = fonts;
        self
    }
}

/// A screen that did not come to rest within its bound: a motion that would
/// not settle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotSettled {
    /// The frames it was given.
    pub frames: u32,
}

impl core::fmt::Display for NotSettled {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "the screen did not come to rest within {} frames",
            self.frames
        )
    }
}

impl std::error::Error for NotSettled {}

/// A screen without a window: a [`Root`], the virtual clock, and the window it
/// is laid out in.
///
/// Nothing here waits on the wall clock. Time moves when [`tick`](Self::tick),
/// [`rest`](Self::rest) or [`wait`](Self::wait) moves it, and input is sent at
/// the virtual clock's own reading.
pub struct Host<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> {
    root: Root<S, V, F>,
    clock: Clock,
    viewport: Viewport,
    scale: f64,
    fonts: Rc<Fonts>,
    drawn: u32,
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Host<S, V, F> {
    /// Opens `state` described by `describe` on a simulated host, and lays it
    /// out.
    #[must_use]
    pub fn new(state: S, describe: F, setup: Setup) -> Self {
        let Setup {
            viewport,
            scale,
            theme,
            feel,
            device,
            clock,
            guard,
            fonts,
        } = setup;
        let mut root = match theme {
            Some(theme) => Root::with_theme(state, describe, guard, theme),
            None => Root::new(state, describe, guard),
        };
        root.set_fonts(Rc::clone(&fonts));
        root.set_feel(feel);
        root.set_device(device);
        let mut host = Self {
            root,
            clock,
            viewport,
            scale,
            fonts,
            drawn: 0,
        };
        host.draw();
        host
    }

    /// The screen.
    #[must_use]
    pub const fn root(&self) -> &Root<S, V, F> {
        &self.root
    }

    /// The screen, to change it from outside an event.
    pub const fn root_mut(&mut self) -> &mut Root<S, V, F> {
        &mut self.root
    }

    /// The application's state.
    #[must_use]
    pub fn state(&self) -> &S {
        self.root.state()
    }

    /// Changes the state from outside an event, and lays the screen out again.
    pub fn update(&mut self, change: impl FnOnce(&mut S)) {
        self.root.update(change);
        self.draw();
    }

    /// The virtual clock.
    #[must_use]
    pub const fn clock(&self) -> Clock {
        self.clock
    }

    /// What the virtual clock reads.
    #[must_use]
    pub const fn now(&self) -> Duration {
        self.clock.now()
    }

    /// The window, in points.
    #[must_use]
    pub const fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// Pixels to a point.
    #[must_use]
    pub const fn scale(&self) -> f64 {
        self.scale
    }

    /// The fonts it lays out with.
    #[must_use]
    pub fn fonts(&self) -> &Rc<Fonts> {
        &self.fonts
    }

    /// How many frames it has drawn since it was opened.
    #[must_use]
    pub const fn frames_drawn(&self) -> u32 {
        self.drawn
    }

    /// Lays the screen out for one frame, without moving the clock, and takes
    /// what changed as drawn.
    pub fn draw(&mut self) {
        self.root.lay_out(&self.viewport, &*self.fonts);
        let _ = self.root.take_changes();
        self.drawn = self.drawn.saturating_add(1);
    }

    /// Moves the clock on one frame, tells the screen the time, and lays it out
    /// again if it asks.
    pub fn tick(&mut self) {
        let now = self.clock.tick();
        self.root.advance(now);
        if self.root.needs_frame() {
            self.draw();
        }
    }

    /// Ticks frames until nothing moves any more. Returns how many frames it
    /// took.
    ///
    /// # Errors
    ///
    /// [`NotSettled`] where it is still moving after 2,000 frames.
    pub fn rest(&mut self) -> Result<u32, NotSettled> {
        let mut frames = 0;
        while self.root.needs_frame() {
            if frames >= FRAMES {
                return Err(NotSettled { frames });
            }
            self.tick();
            frames = frames.saturating_add(1);
        }
        Ok(frames)
    }

    /// Moves the clock on by `by`, a frame at a time, with the last step the
    /// remainder, laying out as it goes. Returns how many steps passed.
    ///
    /// # Errors
    ///
    /// [`NotSettled`] where `by` takes more than 2,000 steps.
    #[allow(
        clippy::arithmetic_side_effects,
        reason = "the clock's own saturating count of frames"
    )]
    pub fn wait(&mut self, by: Duration) -> Result<u32, NotSettled> {
        let until = self.clock.now().saturating_add(by);
        let mut frames = 0;
        while self.clock.now() < until {
            if frames >= FRAMES {
                return Err(NotSettled { frames });
            }
            let left = until.saturating_sub(self.clock.now());
            let step = if left < FRAME { left } else { FRAME };
            let _ = self.clock.advance(step);
            let now = self.clock.now();
            self.root.advance(now);
            if self.root.needs_frame() {
                self.draw();
            }
            frames += 1;
        }
        Ok(frames)
    }

    /// Sends one input at the clock's reading, then lays the screen out.
    pub fn send(&mut self, event: &InputEvent) -> EventOutcome {
        let outcome = self.root.input(event, self.clock.now());
        self.draw();
        outcome
    }

    /// A key going down and then up, on the current frame. Gives the outcome of
    /// the press.
    pub fn key(&mut self, key: Key) -> EventOutcome {
        self.press(KeyEvent::down(key))
    }

    /// A key event as given, and then its release. Gives the outcome of the
    /// event.
    pub fn press(&mut self, event: KeyEvent) -> EventOutcome {
        let down = self.send(&InputEvent::Key(event));
        let _ = self.send(&InputEvent::Key(event.up()));
        down
    }

    /// Types each character as a key, one after another.
    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let _ = self.key(Key::Char(character));
        }
    }

    /// One pointer event for `id`.
    pub fn pointer(
        &mut self,
        kind: PointerKind,
        id: u64,
        phase: Phase,
        at: (f64, f64),
    ) -> EventOutcome {
        let event = PointerEvent {
            id,
            kind,
            phase,
            x: at.0,
            y: at.1,
            pressure: None,
            with: Modifiers::NONE,
        };
        self.send(&InputEvent::Pointer(event))
    }

    /// One finger event for `id`.
    pub fn touch(&mut self, id: u64, phase: Phase, at: (f64, f64)) -> EventOutcome {
        self.pointer(PointerKind::Touch, id, phase, at)
    }

    /// A mouse press and release at `at`. Gives the outcome of the release,
    /// where a press happens.
    pub fn click(&mut self, at: (f64, f64)) -> EventOutcome {
        let _ = self.pointer(PointerKind::Mouse, 1, DOWN, at);
        self.pointer(PointerKind::Mouse, 1, UP, at)
    }

    /// A finger's press and release at `at`. Gives the outcome of the release,
    /// where a press happens.
    pub fn tap(&mut self, at: (f64, f64)) -> EventOutcome {
        let _ = self.touch(1, DOWN, at);
        self.touch(1, UP, at)
    }

    /// Drags `kind`'s pointer from `from` to `to` over `frames` frames, moving
    /// a frame at a time, and leaves it down. At least one frame is used.
    #[allow(
        clippy::arithmetic_side_effects,
        clippy::cast_precision_loss,
        reason = "points along a line between two places, in a test helper"
    )]
    pub fn drag(&mut self, kind: PointerKind, from: (f64, f64), to: (f64, f64), frames: u32) {
        let _ = self.pointer(kind, 1, DOWN, from);
        let steps = frames.max(1);
        for step in 1..=steps {
            self.tick();
            let share = f64::from(step) / f64::from(steps);
            let at = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            let _ = self.pointer(kind, 1, Phase::Move, at);
        }
    }

    /// [`drag`](Self::drag)s and then lets go at `to`. Gives the outcome of the
    /// release.
    pub fn throw(
        &mut self,
        kind: PointerKind,
        from: (f64, f64),
        to: (f64, f64),
        frames: u32,
    ) -> EventOutcome {
        self.drag(kind, from, to, frames);
        self.pointer(kind, 1, UP, to)
    }

    /// A wheel or trackpad scroll at `at`, by `by` points.
    pub fn wheel(&mut self, at: (f64, f64), by: (f64, f64), phase: WheelPhase) -> EventOutcome {
        let event = WheelEvent {
            x: at.0,
            y: at.1,
            by_x: by.0,
            by_y: by.1,
            phase,
        };
        self.send(&InputEvent::Wheel(event))
    }

    /// The accessibility tree as text, one node to a line, at this host's
    /// scale.
    #[must_use]
    pub fn outline(&self) -> String {
        snapshot::outline(&self.root, self.scale)
    }

    /// The canvas a [`Shot`] is taken of, where the viewport has a height.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoHeight`] where the viewport may be as tall as it likes.
    pub fn canvas(&self) -> Result<Canvas, DrawError> {
        let height = self.viewport.height.ok_or(DrawError::NoHeight)?;
        Ok(Canvas {
            width: self.viewport.width,
            height,
            scale: self.scale,
        })
    }

    /// The screen drawn as the software renderer draws it.
    ///
    /// # Errors
    ///
    /// [`DrawError`] where a material's value is missing, something cannot be
    /// drawn, or the viewport has no height.
    pub fn shot(&self) -> Result<Shot, DrawError> {
        let canvas = self.canvas()?;
        picture::capture(&self.root, &self.fonts, canvas)
    }
}
