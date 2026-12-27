//! The screen of S-01, made with the library, in a window that walks through
//! itself for `tools/voiceover.sh`. It comes to the front, so ask the person
//! using the Mac first.
#![allow(
    unsafe_code,
    clippy::undocumented_unsafe_blocks,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(target_os = "macos")]
#[path = "common/shopping.rs"]
mod shopping;

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    probe::run();
}

#[cfg(target_os = "macos")]
mod probe {
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
    use objc2_app_kit::{
        NSAccessibilityCustomAction, NSApplication, NSApplicationActivationPolicy,
        NSBackingStoreType, NSEvent, NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString, NSTimer};
    use prismata_platform::apple::keyboard::MacKeys;
    use prismata_platform::apple::{MacKeyboard, MacReader};
    use prismata_text::{Change, Typing};
    use prismata_ui::access::Listened;
    use prismata_ui::{DeviceClass, Feel};

    use super::shopping::Shown;

    const WIDE: f64 = 480.0;
    const HIGH: f64 = 420.0;

    struct App {
        shown: Shown,
        window: Retained<NSWindow>,
        above: Retained<NSView>,
        ink: Retained<NSView>,
        keyboard: MacKeyboard,
        reader: MacReader,
        step: Cell<usize>,
    }

    thread_local! {
        static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    }

    struct Keys;

    impl MacKeys for Keys {
        fn key(&self, _: &NSEvent, _: Option<Change>) {}
        fn changed(&self) {}
    }

    fn later(seconds: f64, does: impl Fn() + 'static) {
        let block = block2::RcBlock::new(move |_: NonNull<NSTimer>| does());
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(seconds, false, &block) };
    }

    pub(super) fn run() {
        let main = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(main);
        if !unseen() {
            app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        }
        let frame = NSRect::new(NSPoint::new(200.0, 300.0), NSSize::new(WIDE, HIGH));
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                frame,
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str("Prismata Rust, tried with VoiceOver"));
        let content = window.contentView().unwrap();
        // The words are beneath, and only the library's own view is read.
        let ink = NSView::initWithFrame(NSView::alloc(main), content.bounds());
        let above = NSView::initWithFrame(NSView::alloc(main), content.bounds());
        content.addSubview(&ink);
        content.addSubview(&above);
        let shown = Shown::new(Feel::Mac, DeviceClass::Desktop, None);
        let typing = Rc::new(shown.screen.clone());
        let keyboard = MacKeyboard::new(&above, typing, Rc::new(Keys), main);
        let source = Rc::new(Listened::new(&shown.screen));
        let changed: Rc<dyn Fn()> = Rc::new(|| later(0.0, frame_now));
        let reader = MacReader::new(&above, source, &changed, main);
        APP.set(Some(Rc::new(App {
            shown,
            window,
            above,
            ink,
            keyboard,
            reader,
            step: Cell::new(0),
        })));
        frame_now();
        later(0.5, || {
            with(|app| {
                if unseen() {
                    return;
                }
                let main = MainThreadMarker::new().unwrap();
                app.window.makeKeyAndOrderFront(None);
                #[allow(deprecated, reason = "the newer one asks the person first")]
                NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
                app.reader.focused(true);
            });
        });
        later(3.0, walk);
        app.run();
    }

    /// Whether it only sees that every step can be done, before `VoiceOver` is on.
    fn unseen() -> bool {
        std::env::args().any(|a| a == "--unseen")
    }

    fn with(does: impl FnOnce(&App)) {
        let app = APP.with_borrow(Clone::clone).unwrap();
        does(&app);
    }

    fn frame_now() {
        with(|app| {
            app.shown.lay_out(WIDE, HIGH);
            app.paint();
            app.keyboard.frame();
            app.reader.frame();
        });
    }

    impl App {
        /// Stands in for the renderer (F-06).
        fn paint(&self) {
            let main = self.ink.mtm();
            for view in self.ink.subviews() {
                view.removeFromSuperview();
            }
            let root = self.shown.screen.0.borrow();
            let tree = root.tree();
            let floating = tree
                .layers()
                .iter()
                .filter_map(prismata_ui::layer::Layer::element);
            let mut waiting: Vec<_> = root.element().into_iter().chain(floating).collect();
            while let Some(id) = waiting.pop() {
                let Some(element) = tree.get(id) else {
                    continue;
                };
                waiting.extend(element.children());
                let words = match element.kind() {
                    prismata_ui::tree::Kind::Text(words, _) => words.clone(),
                    prismata_ui::tree::Kind::Field(..) => root
                        .editor(id)
                        .map_or_default(|(e, _)| e.block().shown().to_owned()),
                    _ => continue,
                };
                let f = tree.in_window(id);
                let label = NSTextField::labelWithString(&NSString::from_str(&words), main);
                let at = NSPoint::new(f.x, HIGH - f.y - f.height);
                label.setFrame(NSRect::new(at, NSSize::new(f.width.max(20.0), f.height)));
                let _: () = unsafe { msg_send![&*label, setAccessibilityElement: false] };
                self.ink.addSubview(&label);
            }
        }

        fn find(&self, name: &str) -> Retained<AnyObject> {
            let above: Retained<AnyObject> = self.above.clone().into();
            let mut waiting = vec![above];
            while let Some(of) = waiting.pop() {
                // What can be chosen has its name as its value.
                let title: Option<Retained<NSString>> =
                    unsafe { msg_send![&*of, accessibilityTitle] };
                let value: Option<Retained<AnyObject>> =
                    unsafe { msg_send![&*of, accessibilityValue] };
                let value = value.and_then(|v| v.downcast::<NSString>().ok());
                if title.or(value).is_some_and(|t| t.to_string() == name) {
                    return of;
                }
                let inside: Option<Retained<NSArray<AnyObject>>> =
                    unsafe { msg_send![&*of, accessibilityChildren] };
                waiting.extend(inside.map_or_default(|i| i.to_vec()));
            }
            panic!("no {name}");
        }

        fn go(&self, name: &str) {
            let to = self.find(name);
            let _: () = unsafe { msg_send![&*to, setAccessibilityFocused: true] };
        }

        fn press(&self, name: &str) {
            let on = self.find(name);
            let did: bool = unsafe { msg_send![&*on, accessibilityPerformPress] };
            assert!(did, "{name}");
        }

        fn act(&self, name: &str, act: &str) {
            let on = self.find(name);
            let acts: Option<Retained<NSArray<NSAccessibilityCustomAction>>> =
                unsafe { msg_send![&*on, accessibilityCustomActions] };
            let acts = acts.map_or_default(|a| a.to_vec());
            let found = acts.iter().find(|a| a.name().to_string() == act).unwrap();
            assert!(unsafe { (*found.handler()).call(()) }.as_bool());
        }
    }

    type Step = (&'static str, fn(&App));
    const STEPS: [Step; 13] = [
        ("Item name", |a| a.go("Item name")),
        ("typing", |a| {
            let words = "Tea".into();
            a.shown.screen.change(Change::Insert { words, over: None });
        }),
        ("Password", |a| a.go("Password")),
        ("Item name again", |a| a.go("Item name")),
        ("Add", |a| a.go("Add")),
        ("press Add", |a| a.press("Add")),
        ("Bread", |a| a.go("Bread")),
        ("the Arabic item", |a| a.go("نعناع")),
        ("the Japanese item", |a| a.go("お茶")),
        ("Bread again", |a| a.go("Bread")),
        ("Remove, by its name", |a| a.act("Bread", "Remove")),
        ("press Keep", |a| a.press("Keep")),
        (
            "the heading and what follows, by VoiceOver's own cursor",
            |a| {
                a.go("Item name");
            },
        ),
    ];

    fn walk() {
        with(|app| {
            let Some((name, does)) = STEPS.get(app.step.replace(app.step.get() + 1)) else {
                let rest = if unseen() { 0.0 } else { 20.0 };
                return later(rest, || std::process::exit(0));
            };
            println!("-- {name}");
            does(app);
            later(0.0, frame_now);
            later(if unseen() { 0.1 } else { 3.0 }, walk);
        });
    }
}
