//! The library's own screen on an Apple TV, with the system's focus, its screen
//! reader's objects and its keyboard (F-11). `tools/simulator.sh` runs it with
//! `--script`, which asks what the system would ask and says what came of it.
//! Without that it waits for a remote.
#![allow(
    clippy::print_stdout,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::struct_field_names,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(target_os = "tvos")]
#[path = "common/acts.rs"]
mod acts;
#[cfg(target_os = "tvos")]
#[path = "common/shopping.rs"]
mod shopping;

#[cfg(not(target_os = "tvos"))]
fn main() {}

#[cfg(target_os = "tvos")]
fn main() {
    probe::run();
}

#[cfg(target_os = "tvos")]
#[allow(unsafe_code, reason = "it calls what the system calls")]
mod probe {
    use std::cell::{Cell, OnceCell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObjectProtocol};
    use objc2::{
        ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    };
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSArray, NSString, NSTimer};
    use objc2_ui_kit::{
        UIApplication, UIApplicationDelegate, UIColor, UILabel, UIPressType, UIResponder, UIScene,
        UISceneConnectionOptions, UISceneDelegate, UISceneSession, UITextField, UIView,
        UIViewController, UIWindow, UIWindowScene,
    };
    use prismata_platform::apple::TvBridge;
    use prismata_platform::apple::tv::TvKeys;
    use prismata_ui::access::Listened;
    use prismata_ui::{DeviceClass, EventOutcome, Feel, InputEvent, Key, KeyEvent};

    use super::shopping::Shown;

    struct App {
        shown: Shown,
        view: Retained<UIView>,
        ink: Retained<UIView>,
        bridge: OnceCell<TvBridge>,
        asked: Cell<bool>,
    }

    thread_local! {
        static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    }

    fn app() -> Option<Rc<App>> {
        APP.with(|a| a.borrow().clone())
    }

    fn later(seconds: f64, does: impl Fn() + 'static) {
        let block = block2::RcBlock::new(move |_: NonNull<NSTimer>| does());
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(seconds, false, &block) };
    }

    fn draw_soon() {
        if let Some(app) = app().filter(|a| !a.asked.replace(true)) {
            later(0.0, move || {
                app.asked.set(false);
                app.frame();
            });
        }
    }

    struct Keys;

    impl TvKeys for Keys {
        fn press(&self, button: UIPressType, down: bool) -> bool {
            let key = match button {
                UIPressType::Select => Key::Select,
                UIPressType::Menu => Key::Back,
                UIPressType::PlayPause => Key::PlayPause,
                // The system moves the focus by these.
                _ => return false,
            };
            let Some(app) = app() else { return false };
            let event = KeyEvent::down(key).on_remote();
            let event = if down { event } else { event.up() };
            let outcome = app.shown.input(&InputEvent::Key(event));
            println!("button {key:?} down={down} {outcome:?}");
            draw_soon();
            outcome == EventOutcome::Handled
        }

        fn holds(&self) -> bool {
            false
        }

        fn changed(&self) {
            draw_soon();
        }
    }

    impl App {
        fn frame(&self) {
            let bounds = self.view.bounds().size;
            self.shown.lay_out(bounds.width, bounds.height);
            self.paint();
            if let Some(bridge) = self.bridge.get() {
                bridge.frame();
            }
            println!("state {} focus={:?}", self.shown.line(), self.focus());
        }

        /// What the library has the focus on, by name.
        fn focus(&self) -> String {
            let root = self.shown.screen.0.borrow();
            let screen = root.screen(1.0);
            let node = screen.nodes.get(&screen.focus);
            node.and_then(|n| n.label()).unwrap_or_default().to_owned()
        }

        /// Stands in for the renderer (F-06).
        fn paint(&self) {
            let main = self.view.mtm();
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
                        .map_or_default(|(e, _)| format!("[{}]", e.block().shown())),
                    _ => continue,
                };
                let f = tree.in_window(id);
                let size = CGSize::new(f.width.max(1.0), f.height);
                let frame = CGRect::new(CGPoint::new(f.x, f.y), size);
                let label = UILabel::initWithFrame(UILabel::alloc(main), frame);
                label.setText(Some(&NSString::from_str(&words)));
                label.setAdjustsFontSizeToFitWidth(true);
                let ringed = root.focus() == Some(id);
                let ink = if ringed {
                    UIColor::systemRedColor()
                } else {
                    UIColor::blackColor()
                };
                unsafe { label.setTextColor(Some(&ink)) };
                self.ink.addSubview(&label);
            }
        }

        // -------------------------------------------------------- the script

        fn read(&self) -> Vec<Read> {
            fn walk(of: &AnyObject, deep: usize, all: &mut Vec<Read>) {
                let inside: Option<Retained<NSArray<AnyObject>>> =
                    unsafe { msg_send![of, accessibilityElements] };
                for object in inside.map_or_default(|i| i.to_vec()) {
                    let text = |s: Option<Retained<NSString>>| s.map_or_default(|s| s.to_string());
                    all.push(unsafe {
                        Read {
                            label: text(msg_send![&*object, accessibilityLabel]),
                            value: text(msg_send![&*object, accessibilityValue]),
                            traits: msg_send![&*object, accessibilityTraits],
                            read: msg_send![&*object, isAccessibilityElement],
                            container: msg_send![&*object, accessibilityContainerType],
                            deep,
                            object: object.clone(),
                        }
                    });
                    walk(&object, deep + 1, all);
                }
            }
            let mut all = Vec::new();
            walk(self.bridge.get().unwrap().view(), 0, &mut all);
            all
        }

        fn find(&self, label: &str) -> Read {
            let all = self.read();
            let found = all.iter().find(|r| r.label == label).cloned();
            found.unwrap_or_else(|| panic!("no {label} in {all:?}"))
        }

        /// What the system has the focus on, by name.
        fn system_focus(&self) -> String {
            unsafe {
                let class = objc2::class!(UIFocusSystem);
                let system: Option<Retained<AnyObject>> =
                    msg_send![class, focusSystemForEnvironment: &*self.view];
                let Some(system) = system else {
                    return "no focus system".into();
                };
                let item: Option<Retained<AnyObject>> = msg_send![&*system, focusedItem];
                let Some(item) = item else {
                    return String::new();
                };
                let label: Option<Retained<NSString>> = msg_send![&*item, accessibilityLabel];
                label.map_or_default(|l| l.to_string())
            }
        }

        fn script(self: &Rc<Self>) {
            const HEADER: u64 = 1 << 16;
            const BUTTON: u64 = 1;
            const SELECTED: u64 = 1 << 3;
            const LIST: isize = 2;
            for r in self.read() {
                println!(
                    "element {}{:?} {:?} {:#x} read={} container={}",
                    "  ".repeat(r.deep),
                    r.label,
                    r.value,
                    r.traits,
                    r.read,
                    r.container
                );
            }
            // The system found somewhere to begin, and the library is there too.
            assert!(
                !self.system_focus().is_empty(),
                "the remote has nowhere to be"
            );
            assert_eq!(self.system_focus(), self.focus());
            assert_eq!(self.find("Shopping list").traits & HEADER, HEADER);
            assert_eq!(self.find("Add").traits & BUTTON, BUTTON);
            assert_eq!(self.find("Bread").traits & SELECTED, SELECTED);
            let items = self.find("Items");
            assert_eq!((items.read, items.container), (false, LIST));
            assert_eq!(self.find("نعناع").deep, items.deep + 1);
            // A field is what the system's own is.
            let main = self.view.mtm();
            let own: u64 = unsafe { msg_send![&*UITextField::new(main), accessibilityTraits] };
            println!("a field of the system's own is {own:#x}");
            assert_eq!(self.find("Item name").traits & own, own);
            super::acts::act(&self.find("Bread").object, "Remove");
            self.frame();
            let keep = self.find("Keep");
            let _: bool = unsafe { msg_send![&*keep.object, accessibilityActivate] };
            self.frame();
            println!("ok reading");

            // The library leads, and the system goes along.
            assert!(self.shown.focus(2));
            self.frame();
            assert_eq!(self.system_focus(), "Notes");
            let remove = self.find("Remove");
            let did: bool = unsafe { msg_send![&*remove.object, accessibilityActivate] };
            assert!(did);
            self.frame();
            let all = self.read();
            assert!(all.iter().any(|r| r.label == "Keep"));
            assert!(
                all.iter().all(|r| r.label != "Add"),
                "beneath a dialog is nothing"
            );
            let app = Rc::clone(self);
            later(0.5, move || app.second_half());
        }

        fn second_half(self: &Rc<Self>) {
            assert_eq!(self.system_focus(), "Keep");
            assert_eq!(self.focus(), "Keep");
            let keep = self.find("Keep");
            let _: bool = unsafe { msg_send![&*keep.object, accessibilityActivate] };
            self.frame();
            assert!(self.read().iter().any(|r| r.label == "Add"));
            println!("ok focus");

            // The system's own screen for typing, and what comes back from it.
            assert!(self.shown.focus(0));
            self.frame();
            let bridge = self.bridge.get().unwrap().view();
            let fields = bridge.subviews();
            let field = fields
                .iter()
                .find_map(|v| v.downcast::<UITextField>().ok())
                .unwrap();
            assert!(
                !field.isFirstResponder(),
                "the focus alone opens no keyboard"
            );
            let screen = self.shown.screen.clone();
            prismata_text::Typing::change(
                &screen,
                prismata_text::Change::Insert {
                    words: "Tea".into(),
                    over: None,
                },
            );
            self.frame();
            let _: () = unsafe { msg_send![bridge, prismataOpenField] };
            assert_eq!(field.text().map(|t| t.to_string()).as_deref(), Some("Tea"));
            println!(
                "ok script, the keyboard is opened={}",
                field.isFirstResponder()
            );
            println!("script done");
        }
    }

    #[derive(Debug, Clone)]
    #[allow(dead_code, reason = "all of it is printed")]
    struct Read {
        label: String,
        value: String,
        traits: u64,
        read: bool,
        container: isize,
        deep: usize,
        object: Retained<AnyObject>,
    }

    // --------------------------------------------------------------- the host

    define_class!(
        // SAFETY: a responder that adds nothing its class forbids.
        #[unsafe(super(UIResponder))]
        #[thread_kind = MainThreadOnly]
        #[name = "PrismataProbeApp"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UIApplicationDelegate for Delegate {}
    );

    define_class!(
        // SAFETY: a responder that adds nothing its class forbids.
        #[unsafe(super(UIResponder))]
        #[thread_kind = MainThreadOnly]
        #[name = "PrismataProbeScene"]
        #[ivars = OnceCell<Retained<UIWindow>>]
        struct Scene;

        impl Scene {
            #[unsafe(method_id(init))]
            fn init(this: objc2::rc::Allocated<Self>) -> Retained<Self> {
                let this = this.set_ivars(OnceCell::new());
                unsafe { msg_send![super(this), init] }
            }
        }

        unsafe impl NSObjectProtocol for Scene {}

        unsafe impl UISceneDelegate for Scene {
            #[unsafe(method(scene:willConnectToSession:options:))]
            fn connected(&self, scene: &UIScene, _: &UISceneSession, _: &UISceneConnectionOptions) {
                self.show(scene);
            }
        }
    );

    impl Scene {
        fn show(&self, scene: &UIScene) {
            let main = self.mtm();
            let scene = scene
                .downcast_ref::<UIWindowScene>()
                .expect("a window scene");
            let window = UIWindow::initWithWindowScene(UIWindow::alloc(main), scene);
            let controller = UIViewController::new(main);
            let page = UIView::new(main);
            page.setBackgroundColor(Some(&UIColor::whiteColor()));
            controller.setView(Some(&page));
            window.setRootViewController(Some(&controller));
            window.makeKeyAndVisible();
            // What a television hides at its edges, as core says (`room.safe`).
            let whole = page.bounds();
            let (x, y) = (96.0, 60.0);
            let frame = CGRect::new(
                CGPoint::new(x, y),
                CGSize::new(whole.size.width - 2.0 * x, whole.size.height - 2.0 * y),
            );
            let ink = UIView::initWithFrame(UIView::alloc(main), frame);
            let view = UIView::initWithFrame(UIView::alloc(main), frame);
            page.addSubview(&ink);
            page.addSubview(&view);

            let shown = Shown::new(Feel::Room, DeviceClass::Tv, None);
            let source = Rc::new(Listened::new(&shown.screen));
            let typing = Rc::new(shown.screen.clone());
            let app = Rc::new(App {
                shown,
                view: view.clone(),
                ink,
                bridge: OnceCell::new(),
                asked: Cell::new(false),
            });
            let bridge = TvBridge::new(&view, source, typing, Rc::new(Keys), main);
            let _ = app.bridge.set(bridge);
            APP.with(|a| *a.borrow_mut() = Some(Rc::clone(&app)));
            let _ = self.ivars().set(window);
            app.frame();
            println!("ready");
            if std::env::args().any(|a| a == "--script") {
                later(1.5, move || app.script());
            }
        }
    }

    pub(super) fn run() {
        let main = MainThreadMarker::new().expect("the main thread");
        let _ = Scene::class();
        UIApplication::main(None, Some(&NSString::from_class(Delegate::class())), main);
    }
}
