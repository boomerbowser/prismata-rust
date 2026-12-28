//! A window's scene: the view, its display link, and the bridges on it.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use block2::RcBlock;
use dispatch2::MainThreadBound;
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_foundation::{NSArray, NSObject, NSRunLoop, NSRunLoopCommonModes, NSSet, NSTimer};
use objc2_quartz_core::CADisplayLink;
use objc2_ui_kit::{
    UIEvent, UITouch, UITraitEnvironment, UIView, UIViewController, UIWindow, UIWindowScene,
};
use prismata_platform::apple::TouchPlatform;
use prismata_platform::settings::Notices;
use prismata_platform::{Platform, Watcher};

use super::{Open, Surface, running};
use crate::app::Common;
use crate::paint::Painter;
use crate::pane::{Extent, Rest};

#[cfg(target_os = "ios")]
#[path = "typed.rs"]
mod bridge;
#[cfg(target_os = "tvos")]
#[path = "remote.rs"]
mod bridge;
#[cfg(target_os = "ios")]
#[path = "hands.rs"]
mod hands;

use bridge::Bridge;

/// Whose it is. The window may be gone by the time that the system asks.
pub(super) struct Whose(Weak<Open>);

define_class!(
    // SAFETY: `UIView` allows subclasses, and this one has no `Drop`.
    #[unsafe(super(UIView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrismataShellView"]
    #[ivars = Whose]
    pub(super) struct HostView;

    impl HostView {
        #[unsafe(method(layoutSubviews))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn lays_out(&self) {
            // SAFETY: the method of the class above, with nothing in it.
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };
            self.poke();
        }

        #[unsafe(method(touchesBegan:withEvent:))]
        fn began(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touched(touches, event);
        }

        #[unsafe(method(touchesMoved:withEvent:))]
        fn moved(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touched(touches, event);
        }

        #[unsafe(method(touchesEnded:withEvent:))]
        fn ended(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touched(touches, event);
        }

        #[unsafe(method(touchesCancelled:withEvent:))]
        fn cancelled(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
            self.touched(touches, event);
        }

        #[cfg(target_os = "ios")]
        #[unsafe(method(hovers:))]
        fn hovers(&self, by: &objc2_ui_kit::UIHoverGestureRecognizer) {
            if let Some(open) = self.open() {
                let _ = open.input(&hands::hover(self, by));
            }
        }

        #[cfg(target_os = "ios")]
        #[unsafe(method(scrolls:))]
        fn scrolls(&self, by: &objc2_ui_kit::UIPanGestureRecognizer) {
            if let Some(open) = self.open() {
                let _ = open.input(&hands::scroll(self, by));
            }
        }
    }

    // SAFETY: nothing is asked of one but what its class does already.
    unsafe impl NSObjectProtocol for HostView {}
);

impl HostView {
    #[allow(unsafe_code, reason = "making an object")]
    fn new(open: &Rc<Open>, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Whose(Rc::downgrade(open)));
        // SAFETY: a view is made so.
        unsafe { msg_send![super(this), init] }
    }

    pub(super) fn open(&self) -> Option<Rc<Open>> {
        self.ivars().0.upgrade()
    }

    fn poke(&self) {
        if let Some(open) = self.open() {
            open.poke();
        }
    }

    #[cfg(target_os = "ios")]
    fn touched(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
        if let Some(open) = self.open() {
            for touch in touches {
                let _ = open.input(&hands::touch(self, &touch, event));
            }
        }
    }

    /// A remote's surface moves the focus, which the bridge hears.
    #[cfg(target_os = "tvos")]
    #[allow(clippy::unused_self, reason = "a phone's needs it")]
    fn touched(&self, _: &NSSet<UITouch>, _: Option<&UIEvent>) {}
}

define_class!(
    // SAFETY: an object that adds nothing its class forbids, with no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrismataShellClock"]
    #[ivars = Whose]
    struct Clock;

    impl Clock {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &CADisplayLink) {
            if let Some(open) = self.ivars().0.upgrade()
                && let Some(seat) = open.seat()
            {
                seat.tick(&open);
            }
        }
    }

    // SAFETY: nothing is asked of one but what its class does already.
    unsafe impl NSObjectProtocol for Clock {}
);

/// Everything that a window has only while it has a scene.
pub(super) struct Seat {
    painter: RefCell<Box<dyn Painter>>,
    bridge: Bridge,
    platform: TouchPlatform,
    watcher: RefCell<Watcher>,
    /// The system says that a setting may have changed.
    noticed: Rc<Cell<bool>>,
    _notices: Notices,
    link: Retained<CADisplayLink>,
    timer: RefCell<Option<Retained<NSTimer>>>,
    view: Retained<HostView>,
    /// Kept for as long as it is to be seen.
    window: Retained<UIWindow>,
}

impl Seat {
    pub(super) fn new(
        open: &Rc<Open>,
        scene: &UIWindowScene,
        common: &Common,
        main: MainThreadMarker,
    ) -> Rc<Self> {
        let window = UIWindow::initWithWindowScene(UIWindow::alloc(main), scene);
        let view = HostView::new(open, main);
        #[cfg(target_os = "ios")]
        view.setMultipleTouchEnabled(true);
        let controller = UIViewController::new(main);
        let whole = UIView::new(main);
        controller.setView(Some(&whole));
        place(&view, &whole);
        window.setRootViewController(Some(&controller));

        let above: Retained<UIView> = view.clone().into_super();
        let platform = TouchPlatform::new(&above);
        let watcher = Watcher::new(platform.settings());
        open.pane.borrow().set_settings(watcher.last());
        open.pane
            .borrow()
            .set_language(platform.settings().language());
        let noticed = Rc::new(Cell::new(false));
        let (notes, of) = (Rc::clone(&noticed), Rc::downgrade(open));
        let telling = platform.settings().on_notice(Box::new(move || {
            notes.set(true);
            if let Some(open) = of.upgrade() {
                open.poke();
            }
        }));
        let bridge = Bridge::new(open, &view, common, main);
        #[cfg(target_os = "ios")]
        hands::listen(&view, main);
        let surface = Surface(Arc::new(MainThreadBound::new(above, main)));
        let painter = (open.paints.borrow_mut())(surface);
        let seat = Rc::new(Self {
            painter: RefCell::new(painter),
            bridge,
            platform,
            watcher: RefCell::new(watcher),
            noticed,
            _notices: telling,
            link: clock(open, main),
            timer: RefCell::default(),
            view,
            window,
        });
        seat.window.makeKeyAndVisible();
        seat
    }

    /// Lets the display's clock run, until a tick finds nothing to draw.
    pub(super) fn starts(&self) {
        self.link.setPaused(false);
    }

    pub(super) fn stops(&self) {
        self.link.setPaused(true);
        if let Some(timer) = self.timer.borrow_mut().take() {
            timer.invalidate();
        }
    }

    pub(super) fn spares(&self) {
        self.painter.borrow_mut().spare_memory();
    }

    pub(super) fn look_again(&self) {
        self.noticed.set(true);
    }

    #[allow(unsafe_code, reason = "reading a trait")]
    fn measure(&self) -> Extent {
        let size = self.view.bounds().size;
        // SAFETY: a question about the view, with no input.
        let scale = unsafe { self.view.traitCollection().displayScale() };
        Extent {
            width: size.width,
            height: size.height,
            scale: scale.max(1.0),
        }
    }

    fn tick(&self, open: &Rc<Open>) {
        let Some(running) = running() else { return };
        self.stops();
        if self.noticed.take() {
            let settings = self.watcher.borrow_mut().look(self.platform.settings());
            if let Some(settings) = settings {
                open.pane.borrow().set_settings(settings);
            }
        }
        let now = running.common.now();
        let drew = {
            let mut pane = open.pane.borrow_mut();
            pane.resize(self.measure());
            pane.frame(now, &mut **self.painter.borrow_mut())
        };
        // The pane is let go of first: the system asks back while it is told.
        if drew {
            self.bridge.frame();
        }
        let rest = open.pane.borrow().rest();
        match rest {
            Rest::Frame => self.starts(),
            Rest::Until(at) => self.wakes(open, at.saturating_sub(now).as_secs_f64()),
            Rest::Idle => {}
        }
    }

    #[allow(unsafe_code, reason = "a timer on the main thread")]
    fn wakes(&self, open: &Rc<Open>, after: f64) {
        let whose = Rc::downgrade(open);
        let block = RcBlock::new(move |_: std::ptr::NonNull<NSTimer>| {
            if let Some(open) = whose.upgrade() {
                open.poke();
            }
        });
        // SAFETY: the block runs on the run loop it is made on, the main thread's.
        let timer =
            unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(after, false, &block) };
        *self.timer.borrow_mut() = Some(timer);
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.stops();
        // The clock and its link hold each other until then.
        self.link.invalidate();
        self.window.setHidden(true);
    }
}

#[allow(unsafe_code, reason = "a target and its method")]
fn clock(open: &Rc<Open>, main: MainThreadMarker) -> Retained<CADisplayLink> {
    let clock = Clock::alloc(main).set_ivars(Whose(Rc::downgrade(open)));
    // SAFETY: an object is made so; and the clock has the method, with a link.
    unsafe {
        let clock: Retained<Clock> = msg_send![super(clock), init];
        let link = CADisplayLink::displayLinkWithTarget_selector(&clock, sel!(tick:));
        link.setPaused(true);
        link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
        link
    }
}

/// Puts the view where nothing of the system's lies over it.
fn place(view: &UIView, whole: &UIView) {
    whole.addSubview(view);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    let safe = whole.safeAreaLayoutGuide();
    // It ends above the keyboard, and goes along with it.
    #[cfg(target_os = "ios")]
    let bottom = whole.keyboardLayoutGuide().topAnchor();
    #[cfg(target_os = "tvos")]
    let bottom = safe.bottomAnchor();
    let all = [
        view.leadingAnchor()
            .constraintEqualToAnchor(&safe.leadingAnchor()),
        view.trailingAnchor()
            .constraintEqualToAnchor(&safe.trailingAnchor()),
        view.topAnchor().constraintEqualToAnchor(&safe.topAnchor()),
        view.bottomAnchor().constraintEqualToAnchor(&bottom),
    ];
    for one in NSArray::from_retained_slice(&all) {
        one.setActive(true);
    }
}
