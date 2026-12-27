//! The library's own screen on an iPhone and an iPad, with the system's keyboard
//! and screen reader on it (F-11). `tools/simulator.sh` runs it with `--script`,
//! which asks what the system would ask and says what came of it. Without that it
//! waits to be typed into.
#![allow(
    clippy::print_stdout,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a probe: what it prints is its result, and it may fail loudly"
)]

#[cfg(target_os = "ios")]
#[path = "common/acts.rs"]
mod acts;
#[cfg(target_os = "ios")]
#[path = "common/shopping.rs"]
mod shopping;

#[cfg(not(target_os = "ios"))]
fn main() {}

#[cfg(target_os = "ios")]
fn main() {
    probe::run();
}

#[cfg(target_os = "ios")]
#[allow(unsafe_code, reason = "it calls what the system calls")]
mod probe {
    use std::cell::{Cell, OnceCell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    use objc2::rc::{Retained, Weak};
    use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
    use objc2::{
        ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
    };
    use objc2_core_foundation::{CGPoint, CGRect};
    use objc2_foundation::{NSArray, NSObject, NSRange, NSSet, NSString, NSTimer};
    use objc2_ui_kit::{
        NSObjectUIAccessibility, UIApplication, UIApplicationDelegate, UIColor, UIEvent, UILabel,
        UIPress, UIResponder, UIScene, UISceneConnectionOptions, UISceneDelegate, UISceneSession,
        UITextPosition, UITextRange, UITouch, UITouchPhase, UIView, UIViewController, UIWindow,
        UIWindowScene,
    };
    use prismata_platform::apple::touch_keyboard::TouchKeys;
    use prismata_platform::apple::{AppleClipboard, TouchKeyboard, TouchReader};
    use prismata_text::Typing;
    use prismata_ui::access::Listened;
    use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
    use prismata_ui::{DeviceClass, Feel, InputEvent};

    use super::shopping::Shown;

    struct App {
        shown: Shown,
        view: Retained<HostView>,
        /// What stands in for the picture, beneath it.
        ink: Retained<UIView>,
        keyboard: OnceCell<TouchKeyboard>,
        reader: Rc<TouchReader>,
        asked: Cell<bool>,
    }

    thread_local! {
        static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    }

    fn app() -> Option<Rc<App>> {
        APP.with(|a| a.borrow().clone())
    }

    /// Asks for one frame, however often it is called before that.
    fn draw_soon() {
        let Some(app) = app().filter(|a| !a.asked.replace(true)) else {
            return;
        };
        let block = block2::RcBlock::new(move |_: NonNull<NSTimer>| {
            app.asked.set(false);
            app.frame();
        });
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.0, false, &block) };
    }

    struct Keys;

    impl TouchKeys for Keys {
        fn press(&self, press: &UIPress, down: bool) -> bool {
            println!("press {:?} {down}", press.r#type());
            false
        }

        fn changed(&self) {
            draw_soon();
        }
    }

    define_class!(
        // SAFETY: a view that adds nothing its class forbids.
        #[unsafe(super(UIView))]
        #[thread_kind = MainThreadOnly]
        #[name = "PrismataHostView"]
        struct HostView;

        impl HostView {
            #[unsafe(method(touchesBegan:withEvent:))]
            fn began(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
                self.touched(touches);
            }

            #[unsafe(method(touchesMoved:withEvent:))]
            fn moved(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
                self.touched(touches);
            }

            #[unsafe(method(touchesEnded:withEvent:))]
            fn ended(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
                self.touched(touches);
            }

            #[unsafe(method(touchesCancelled:withEvent:))]
            fn cancelled(&self, touches: &NSSet<UITouch>, _: Option<&UIEvent>) {
                self.touched(touches);
            }

            #[unsafe(method(layoutSubviews))]
            fn lay_out(&self) {
                draw_soon();
            }
        }
    );

    impl HostView {
        fn touched(&self, touches: &NSSet<UITouch>) {
            let Some(app) = app() else { return };
            for touch in touches {
                let at = touch.locationInView(Some(self));
                let phase = match touch.phase() {
                    UITouchPhase::Began => Phase::Down(Button::Primary),
                    UITouchPhase::Ended => Phase::Up(Button::Primary),
                    UITouchPhase::Cancelled => Phase::Cancel,
                    _ => Phase::Move,
                };
                println!("touch {phase:?} {:.0} {:.0}", at.x, at.y);
                let event = PointerEvent {
                    id: std::ptr::from_ref(&*touch).addr() as u64,
                    kind: PointerKind::Touch,
                    phase,
                    x: at.x,
                    y: at.y,
                    pressure: None,
                    with: Modifiers::NONE,
                };
                let _ = app.shown.input(&InputEvent::Pointer(event));
            }
            draw_soon();
        }
    }

    impl App {
        fn frame(&self) {
            let bounds = self.view.bounds().size;
            self.shown.lay_out(bounds.width, bounds.height);
            self.paint();
            if let Some(keyboard) = self.keyboard.get() {
                keyboard.frame();
            }
            self.reader.frame();
            let focus = self.shown.screen.0.borrow().focus().is_some();
            let at = self.shown.screen.standing().map(|s| (s.anchor, s.focus));
            println!("state {} focus={focus} at={at:?}", self.shown.line());
        }

        /// Stands in for the renderer (F-06): the words, where the library puts
        /// them, so that what the system draws over them can be looked at.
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
                        .map_or_default(|(e, _)| e.block().shown().to_owned()),
                    _ => continue,
                };
                let f = tree.in_window(id);
                let frame = CGRect::new(
                    CGPoint::new(f.x, f.y),
                    objc2_core_foundation::CGSize::new(f.width.max(1.0), f.height),
                );
                let label = UILabel::initWithFrame(UILabel::alloc(main), frame);
                label.setText(Some(&NSString::from_str(&words)));
                label.setNumberOfLines(0);
                label.setIsAccessibilityElement(false, main);
                if matches!(element.kind(), prismata_ui::tree::Kind::Field(..)) {
                    label.setBackgroundColor(Some(&UIColor::systemGray5Color()));
                }
                label.setAdjustsFontSizeToFitWidth(true);
                self.ink.insertSubview_atIndex(&label, 0);
            }
        }
    }

    // ------------------------------------------------------------ the script

    impl App {
        fn typing(&self) -> &UIView {
            self.keyboard.get().unwrap().view()
        }

        /// What the keyboard says, as the keyboard says it.
        fn insert(&self, words: &str) {
            let words = NSString::from_str(words);
            let _: () = unsafe { msg_send![self.typing(), insertText: &*words] };
            self.frame();
        }

        fn mark(&self, words: &str, at: usize) {
            let words = NSString::from_str(words);
            let at = NSRange::new(at, 0);
            let _: () =
                unsafe { msg_send![self.typing(), setMarkedText: &*words, selectedRange: at] };
            self.frame();
        }

        fn range(&self, from: isize, to: isize) -> Retained<UITextRange> {
            unsafe {
                let view = self.typing();
                let start: Retained<UITextPosition> = msg_send![view, beginningOfDocument];
                let of = |by: isize| -> Retained<UITextPosition> {
                    msg_send![view, positionFromPosition: &*start, offset: by]
                };
                msg_send![view, textRangeFromPosition: &*of(from), toPosition: &*of(to)]
            }
        }

        fn text(&self, range: &UITextRange) -> String {
            let text: Option<Retained<NSString>> =
                unsafe { msg_send![self.typing(), textInRange: range] };
            text.map_or_default(|t| t.to_string())
        }

        fn selected(&self) -> (isize, isize) {
            unsafe {
                let view = self.typing();
                let start: Retained<UITextPosition> = msg_send![view, beginningOfDocument];
                let range: Option<Retained<UITextRange>> = msg_send![view, selectedTextRange];
                let Some(range) = range else { return (-1, -1) };
                let of = |p: &UITextPosition| -> isize {
                    msg_send![view, offsetFromPosition: &*start, toPosition: p]
                };
                (of(&range.start()), of(&range.end()))
            }
        }

        fn name(&self) -> String {
            self.shown.screen.0.borrow().state().name.clone()
        }

        fn elements(&self) -> Vec<(String, u64, String, Retained<AnyObject>)> {
            fn walk(of: &AnyObject, all: &mut Vec<(String, u64, String, Retained<AnyObject>)>) {
                let inside: Option<Retained<NSArray<AnyObject>>> =
                    unsafe { msg_send![of, accessibilityElements] };
                for element in inside.map_or_default(|i| i.to_vec()) {
                    unsafe {
                        let is: bool = msg_send![&*element, isAccessibilityElement];
                        let label: Option<Retained<NSString>> =
                            msg_send![&*element, accessibilityLabel];
                        let value: Option<Retained<NSString>> =
                            msg_send![&*element, accessibilityValue];
                        let traits: u64 = msg_send![&*element, accessibilityTraits];
                        if is {
                            let text =
                                |s: Option<Retained<NSString>>| s.map_or_default(|s| s.to_string());
                            all.push((text(label), traits, text(value), element.clone()));
                        }
                    }
                    walk(&element, all);
                }
            }
            let mut all = Vec::new();
            walk(&self.view, &mut all);
            all
        }

        fn press(&self, name: &str) {
            let elements = self.elements();
            let found = elements.iter().find(|e| e.0 == name);
            let (.., element) = found.unwrap_or_else(|| panic!("no {name} in {elements:?}"));
            let did: bool = unsafe { msg_send![&**element, accessibilityActivate] };
            assert!(did, "{name} was not pressed");
            self.frame();
        }

        fn script(&self) {
            self.typing_script();
            println!("ok typing");
            self.place_script();
            println!("ok places");
            self.traits_script();
            println!("ok keyboards");
            self.reading_script();
            println!("ok reading");
            println!("script done");
        }

        fn typing_script(&self) {
            assert!(!self.typing().isFirstResponder());
            assert!(self.shown.focus(0));
            self.frame();
            assert!(
                self.typing().isFirstResponder(),
                "the keyboard comes with the focus"
            );
            // A correction, before the space that ends the word.
            self.insert("teh");
            let word = self.range(0, 3);
            let the = NSString::from_str("the");
            let _: () = unsafe { msg_send![self.typing(), replaceRange: &*word, withText: &*the] };
            self.frame();
            assert_eq!((self.name().as_str(), self.selected()), ("the", (3, 3)));
            self.insert(" ");
            // Dictation and an emoji.
            self.insert("green tea 🍵");
            assert_eq!(self.name(), "the green tea 🍵");
            let _: () = unsafe { msg_send![self.typing(), deleteBackward] };
            self.frame();
            assert_eq!(self.name(), "the green tea ");
            // Japanese.
            for (words, at) in [("に", 1), ("にほん", 2), ("日本", 2)] {
                self.mark(words, at);
                assert_eq!(self.name(), format!("the green tea {words}"));
                let marked: Option<Retained<UITextRange>> =
                    unsafe { msg_send![self.typing(), markedTextRange] };
                assert_eq!(self.text(&marked.expect("it is composed")), words);
                let at = 14 + isize::try_from(at).unwrap();
                assert_eq!(self.selected(), (at, at));
            }
            let _: () = unsafe { msg_send![self.typing(), unmarkText] };
            self.frame();
            assert_eq!(self.name(), "the green tea 日本");
            let marked: Option<Retained<UITextRange>> =
                unsafe { msg_send![self.typing(), markedTextRange] };
            assert!(marked.is_none());
            // The edit menu, and what it offers.
            let can = |action: Sel| -> bool {
                let none: Option<&AnyObject> = None;
                unsafe { msg_send![self.typing(), canPerformAction: action, withSender: none] }
            };
            assert!(can(sel!(select:)) && can(sel!(selectAll:)));
            assert!(!can(sel!(copy:)) && !can(sel!(cut:)));
            let does = |action: Sel| {
                let none: Option<&AnyObject> = None;
                let _: *mut AnyObject =
                    unsafe { msg_send![self.typing(), performSelector: action, withObject: none] };
                self.frame();
            };
            does(sel!(selectAll:));
            assert_eq!(self.selected(), (0, 16));
            assert!(can(sel!(copy:)) && can(sel!(cut:)) && !can(sel!(selectAll:)));
            does(sel!(copy:));
            self.insert("x");
            assert_eq!(self.name(), "x");
            // The keyboard's own Return sends nothing here and ends no line.
            self.insert("\n");
            assert_eq!(self.name(), "x");
            // The person selects, which the system tells by the same protocol.
            self.insert("yz");
            let part = self.range(1, 3);
            let _: () = unsafe { msg_send![self.typing(), setSelectedTextRange: &*part] };
            self.frame();
            assert_eq!(self.selected(), (1, 3));
            self.insert("");
        }

        fn place_script(&self) {
            // UITextGranularity, UITextDirection and UITextLayoutDirection.
            const WORD: isize = 1;
            const FORWARD: isize = 0;
            const DOWN: isize = 5;
            self.shown.focus(2);
            self.frame();
            self.insert("One two\nThree");
            let view = self.typing();
            let field = self.shown.screen.field().unwrap();
            let frame = view.frame();
            assert!((frame.origin.y - field.y).abs() < 0.01 && frame.size.width > 100.0);
            let start: Retained<UITextPosition> = unsafe { msg_send![view, beginningOfDocument] };
            let end: Retained<UITextPosition> = unsafe { msg_send![view, endOfDocument] };
            let caret = |p: &UITextPosition| -> CGRect {
                unsafe { msg_send![view, caretRectForPosition: p] }
            };
            // In the view's own points, the first at its corner.
            let (first, last) = (caret(&start), caret(&end));
            assert!(
                first.origin.x.abs() < 0.01 && first.origin.y.abs() < 0.01,
                "{first:?}"
            );
            assert!(last.origin.y > first.origin.y + 10.0 && last.origin.x > 20.0);
            let rects: Retained<NSArray<AnyObject>> =
                unsafe { msg_send![view, selectionRectsForRange: &*self.range(0, 13)] };
            assert_eq!(rects.len(), 2, "one to a line");
            let word: CGRect = unsafe { msg_send![view, firstRectForRange: &*self.range(4, 7)] };
            assert!(word.origin.x > 10.0 && word.size.width > 10.0, "{word:?}");
            let on = CGPoint::new(word.origin.x + 2.0, word.origin.y + 5.0);
            let letter: Option<Retained<UITextRange>> =
                unsafe { msg_send![view, characterRangeAtPoint: on] };
            assert_eq!(self.text(&letter.expect("a letter")), "t");
            // The system finds words by what it is told here.
            let tokens: Retained<AnyObject> = unsafe { msg_send![view, tokenizer] };
            let near: Retained<UITextPosition> =
                unsafe { msg_send![view, closestPositionToPoint: on] };
            let found: Option<Retained<UITextRange>> = unsafe {
                msg_send![&*tokens, rangeEnclosingPosition: &*near, withGranularity: WORD, inDirection: FORWARD]
            };
            assert_eq!(self.text(&found.expect("a word")), "two");
            let below: Option<Retained<UITextPosition>> = unsafe {
                msg_send![view, positionFromPosition: &*near, inDirection: DOWN, offset: 1isize]
            };
            let below = caret(&below.expect("a line below"));
            assert!((below.origin.y - last.origin.y).abs() < 0.01);
        }

        fn traits_script(&self) {
            let secret = || -> bool { unsafe { msg_send![self.typing(), isSecureTextEntry] } };
            let corrects = || -> isize { unsafe { msg_send![self.typing(), autocorrectionType] } };
            assert!(!secret() && corrects() == 0);
            assert!(self.shown.focus(1));
            self.frame();
            assert!(self.typing().isFirstResponder());
            assert!(secret() && corrects() == 1);
            self.insert("h🍵");
            let shown: Option<Retained<NSString>> =
                unsafe { msg_send![self.typing(), accessibilityValue] };
            assert_eq!(shown.map(|s| s.to_string()).as_deref(), Some("•••"));
            assert_eq!(self.text(&self.range(0, 3)), "•••");
            let kind: Option<Retained<NSString>> =
                unsafe { msg_send![self.typing(), textContentType] };
            assert_eq!(kind.map(|k| k.to_string()).as_deref(), Some("password"));
        }

        fn reading_script(&self) {
            const BUTTON: u64 = 1;
            const HEADER: u64 = 1 << 16;
            const SELECTED: u64 = 1 << 3;
            self.shown.screen.0.borrow_mut().blur();
            self.frame();
            assert!(
                !self.typing().isFirstResponder(),
                "the keyboard goes with the focus"
            );
            let _ = self.elements();
            self.frame();
            let elements = self.elements();
            for (label, traits, value, _) in &elements {
                println!("element {label:?} {traits:#x} {value:?}");
            }
            let has = |name: &str, traits: u64| {
                let found = elements.iter().find(|e| e.0 == name || e.2 == name);
                let found = found.unwrap_or_else(|| panic!("no {name}"));
                assert_eq!(found.1 & traits, traits, "{name}");
            };
            has("Shopping list", HEADER);
            has("Item name", 0);
            has("Add", BUTTON);
            has("Bread", SELECTED);
            has("نعناع", 0);
            let bread = elements.iter().find(|e| e.0 == "Bread").unwrap();
            super::acts::act(&bread.3, "Remove");
            self.frame();
            assert!(self.elements().iter().any(|e| e.0 == "Keep"));
            self.press("Keep");
            self.press("Remove");
            let elements = self.elements();
            assert!(elements.iter().any(|e| e.0 == "Keep"));
            assert!(
                elements.iter().all(|e| e.0 != "Add"),
                "beneath a dialog is nothing"
            );
            self.press("Keep");
            assert!(self.elements().iter().any(|e| e.0 == "Add"));
        }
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
            // Clear of the status bar, so that the library's own corner is this
            // view's.
            let whole = page.bounds();
            let safe = window.safeAreaInsets();
            let mut frame = whole;
            frame.origin.y += safe.top;
            frame.size.height -= safe.top;
            let view: Retained<HostView> =
                unsafe { msg_send![HostView::alloc(main), initWithFrame: frame] };
            let ink = UIView::initWithFrame(UIView::alloc(main), frame);
            page.addSubview(&ink);
            page.addSubview(&view);

            // One of its own: a simulator may share the other with the Mac.
            let board = objc2_ui_kit::UIPasteboard::pasteboardWithUniqueName();
            let board = Rc::new(AppleClipboard::on(board));
            let shown = Shown::new(Feel::Ios, DeviceClass::Phone, Some(board));
            let source = Rc::new(Listened::new(&shown.screen));
            let changed: Rc<dyn Fn()> = Rc::new(draw_soon);
            let reader = Rc::new(TouchReader::new(&view, source, &changed, main));
            let typing = Rc::new(shown.screen.clone());
            let app = Rc::new(App {
                shown,
                view: view.clone(),
                ink,
                keyboard: OnceCell::new(),
                reader: Rc::clone(&reader),
                asked: Cell::new(false),
            });
            let keyboard = TouchKeyboard::new(&view, typing, Rc::new(Keys), reader, main);
            let _ = app.keyboard.set(keyboard);
            APP.with(|a| *a.borrow_mut() = Some(Rc::clone(&app)));
            let _ = self.ivars().set(window);
            app.frame();
            println!("ready");
            if std::env::args().any(|a| a == "--script") {
                let block = block2::RcBlock::new(move |_: NonNull<NSTimer>| app.script());
                unsafe {
                    NSTimer::scheduledTimerWithTimeInterval_repeats_block(1.0, false, &block)
                };
            }
        }
    }

    pub(super) fn run() {
        let main = MainThreadMarker::new().expect("the main thread");
        let _ = Scene::class();
        let _: Option<Weak<NSObject>> = None;
        UIApplication::main(None, Some(&NSString::from_class(Delegate::class())), main);
    }
}
