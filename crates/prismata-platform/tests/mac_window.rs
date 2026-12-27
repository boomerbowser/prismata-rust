//! The Mac's keyboard and screen reader, on a real screen of the library's in a
//! real window that is never shown (F-11). What the system would call on the
//! view is called here, with the system's own types, so nothing is typed on the
//! Mac, nothing comes to the front and nothing is spoken.
//!
//! It has its own `main` because `AppKit` answers on the main thread only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::print_stdout,
    clippy::indexing_slicing,
    reason = "a test: it may panic, count and say that it passed"
)]

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    let tests: [(&str, fn()); 12] = [
        ("words come in however they are sent", mac::words_come_in),
        ("composing", mac::japanese_is_composed_in_place),
        ("where it is", mac::the_system_finds_the_letters),
        ("commands", mac::commands_mean_what_the_mac_means),
        ("keys", mac::keys_are_heard_by_what_is_around_first),
        (
            "the keyboard comes and goes",
            mac::the_keyboard_goes_with_the_focus,
        ),
        ("passwords", mac::a_password_is_dots),
        ("read aloud", mac::the_tree_is_read_and_worked),
        ("where things are", mac::everything_is_where_it_is_seen),
        (
            "secure input",
            mac::keys_are_kept_only_while_a_password_is_typed,
        ),
        ("the clipboard", mac::the_clipboard_keeps_words),
        ("the heading", mac::the_adapters_heading_has_another_name),
    ];
    let count = tests.len();
    for (name, test) in tests {
        test();
        println!("ok: {name}");
    }
    println!("mac_window: {count} passed");
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code, reason = "it calls what the system calls")]
mod mac {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::Duration;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Sel};
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send, sel};
    use objc2_app_kit::{
        NSAccessibilityCustomAction, NSBackingStoreType, NSEvent, NSEventModifierFlags,
        NSEventType, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{
        NSArray, NSAttributedString, NSNotFound, NSPoint, NSRange, NSRect, NSSize, NSString,
    };
    use prismata_platform::apple::keyboard::MacKeys;
    use prismata_platform::apple::{MacKeyboard, MacReader};
    use prismata_text::typing::Content;
    use prismata_text::{Change, Typing};
    use prismata_ui::access::{Listened, on_act, says};
    use prismata_ui::act::{on_key, on_press};
    use prismata_ui::basic::{column, row, text};
    use prismata_ui::field::field;
    use prismata_ui::layer::{Float, Place, floating};
    use prismata_ui::{
        AnyView, EventOutcome, Feel, Fonts, Guard, Is, Key, KeyEvent, OnPanic, Root, Shared, Space,
        Takes, View, Viewport,
    };

    #[derive(Debug, Default)]
    struct State {
        name: String,
        secret: String,
        notes: String,
        added: Vec<String>,
        asks: bool,
        downs: u32,
    }

    type Describe = fn(&mut State) -> AnyView<State>;
    type Screen = Shared<State, AnyView<State>, Describe>;

    fn screen(s: &mut State) -> AnyView<State> {
        let name = field(&s.name, |s: &mut State, w| w.clone_into(&mut s.name));
        let name = on_key(name, |s: &mut State, key: KeyEvent| {
            if key.key == Key::Down {
                s.downs += 1;
                return EventOutcome::Handled;
            }
            EventOutcome::Ignored
        });
        let secret = field(&s.secret, |s: &mut State, w| w.clone_into(&mut s.secret))
            .takes(Takes::Password)
            .content(Content::Password);
        let notes =
            field(&s.notes, |s: &mut State, w| w.clone_into(&mut s.notes)).takes(Takes::Paragraphs);
        let add = on_press(text("Add"), |s: &mut State| s.added.push(s.name.clone()));
        let add = on_act(add, "Take back", |s: &mut State| s.added.clear());
        let float = Float {
            place: Place::Center,
            edge: Space::Md,
            modal: true,
            dismissible: true,
        };
        let question = s.asks.then(|| {
            let keep = on_press(text("Keep"), |s: &mut State| s.asks = false).first(true);
            says(column((text("Bread goes."), keep)), Is::Warning).named("Remove this item?")
        });
        let remove = on_press(text("Remove"), |s: &mut State| s.asks = true);
        let remove = floating(remove, float, question, |s: &mut State, _| s.asks = false);
        let status = says(text(format!("{} items", s.added.len())), Is::Status);
        column((
            says(text("Shopping list"), Is::Heading(1)),
            says(name, Is::Field(Takes::Words)).named("Item name"),
            says(secret, Is::Field(Takes::Password)).named("Password"),
            says(notes, Is::Field(Takes::Paragraphs)).named("Notes"),
            row((add, remove)),
            status,
        ))
        .any()
    }

    /// The part of a host that turns a key into the library's.
    struct Keys {
        screen: Screen,
        heard: RefCell<Vec<(u16, Option<Change>)>>,
        frames: Cell<u32>,
    }

    impl MacKeys for Keys {
        fn key(&self, event: &NSEvent, means: Option<Change>) {
            let code = event.keyCode();
            self.heard.borrow_mut().push((code, means.clone()));
            let key = match code {
                125 => Key::Down,
                123 => Key::Left,
                36 => Key::Enter,
                _ => Key::Other,
            };
            let event = KeyEvent::down(key);
            let mut root = self.screen.0.borrow_mut();
            let at = Duration::from_secs(1);
            let _ = match means {
                Some(means) => root.input_meaning(event, means, at),
                None => root.input(&prismata_ui::InputEvent::Key(event), at),
            };
        }

        fn changed(&self) {
            self.frames.set(self.frames.get() + 1);
        }
    }

    thread_local! {
        /// What would have been asked of the whole Mac.
        static KEPT: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }

    fn note(secret: bool) {
        KEPT.with(|k| k.borrow_mut().push(secret));
    }

    struct Bench {
        window: Retained<NSWindow>,
        above: Retained<NSView>,
        screen: Screen,
        fonts: Rc<Fonts>,
        keys: Rc<Keys>,
        keyboard: MacKeyboard,
        reader: MacReader,
    }

    impl Bench {
        fn new() -> Self {
            let main = MainThreadMarker::new().unwrap();
            let frame = NSRect::new(NSPoint::new(100.0, 100.0), NSSize::new(480.0, 440.0));
            // Its place is asked for and never taken: the window stays unseen.
            let window = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(main),
                    frame,
                    NSWindowStyleMask::Titled,
                    NSBackingStoreType::Buffered,
                    true,
                )
            };
            unsafe { window.setReleasedWhenClosed(false) };
            let above = window.contentView().unwrap();
            let fonts = Rc::new(Fonts::bundled());
            let guard = Guard::new(OnPanic::Propagate);
            let mut root = Root::new(State::default(), screen as Describe, guard);
            root.set_fonts(Rc::clone(&fonts));
            root.set_feel(Feel::Mac);
            let screen = Shared::new(root);
            let keys = Rc::new(Keys {
                screen: screen.clone(),
                heard: RefCell::default(),
                frames: Cell::new(0),
            });
            let typing = Rc::new(screen.clone());
            let keyboard = MacKeyboard::keeping(&above, typing, Rc::clone(&keys) as _, note, main);
            let source = Rc::new(Listened::new(&screen));
            let changed: Rc<dyn Fn()> = Rc::new(|| {});
            let reader = MacReader::new(&above, source, &changed, main);
            let bench = Self {
                window,
                above,
                screen,
                fonts,
                keys,
                keyboard,
                reader,
            };
            bench.frame();
            assert!(!bench.window.isVisible());
            bench
        }

        fn frame(&self) {
            let size = Viewport {
                width: 480.0,
                height: Some(440.0),
            };
            let mut root = self.screen.0.borrow_mut();
            root.lay_out(&size, &*self.fonts);
            root.take_changes();
            drop(root);
            self.keyboard.frame();
            self.reader.frame();
        }

        /// Gives the focus to a field, from the top.
        fn focus(&self, at: usize) {
            let mut root = self.screen.0.borrow_mut();
            let top = root.element().unwrap();
            let field = root.tree().get(top).unwrap().children()[at + 1];
            assert!(root.set_focus(field));
            drop(root);
            self.frame();
        }

        fn view(&self) -> &NSView {
            self.keyboard.view()
        }

        fn insert(&self, words: &str, over: NSRange) {
            let words = NSString::from_str(words);
            let _: () =
                unsafe { msg_send![self.view(), insertText: &*words, replacementRange: over] };
            self.frame();
        }

        fn mark(&self, words: &str, at: usize) {
            let words = NSString::from_str(words);
            let words = NSAttributedString::from_nsstring(&words);
            let at = NSRange::new(at, 0);
            unsafe {
                let _: () = msg_send![self.view(), setMarkedText: &*words, selectedRange: at, replacementRange: NONE];
            };
            self.frame();
        }

        fn command(&self, command: Sel) {
            let _: () = unsafe { msg_send![self.view(), doCommandBySelector: command] };
            self.frame();
        }

        fn selected(&self) -> (usize, usize) {
            let range: NSRange = unsafe { msg_send![self.view(), selectedRange] };
            (range.location, range.length)
        }

        fn part(&self, range: NSRange) -> Option<String> {
            let part: Option<Retained<NSAttributedString>> = unsafe {
                msg_send![self.view(), attributedSubstringForProposedRange: range, actualRange: std::ptr::null_mut::<NSRange>()]
            };
            part.map(|p| p.string().to_string())
        }

        fn place(&self, range: NSRange) -> NSRect {
            unsafe {
                msg_send![self.view(), firstRectForCharacterRange: range, actualRange: std::ptr::null_mut::<NSRange>()]
            }
        }

        fn name(&self) -> String {
            self.screen.0.borrow().state().name.clone()
        }

        /// Sends a key to the view alone, as the window would.
        fn key(&self, code: u16, letters: &str) {
            self.key_with(code, letters, NSEventModifierFlags::empty());
        }

        fn key_with(&self, code: u16, letters: &str, with: NSEventModifierFlags) {
            let letters = NSString::from_str(letters);
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown,
                NSPoint::ZERO,
                with,
                0.0,
                self.window.windowNumber(),
                None,
                &letters,
                &letters,
                false,
                code,
            );
            self.view().keyDown(&event.unwrap());
            self.frame();
        }
    }

    #[allow(clippy::cast_sign_loss, reason = "the system's own word for none")]
    const NONE: NSRange = NSRange {
        location: NSNotFound as usize,
        length: 0,
    };

    /// What S-01 found lost or wrong with the windowing crate's own bridge.
    pub(super) fn words_come_in() {
        let bench = Bench::new();
        bench.focus(0);
        // The emoji viewer, in a field where nothing was composed.
        bench.insert("🍵", NONE);
        assert_eq!(bench.name(), "🍵");
        // Dictation, a phrase at once.
        bench.insert(" green tea", NONE);
        assert_eq!(bench.name(), "🍵 green tea");
        // A held key: the last letter is replaced. Places are in UTF-16.
        bench.insert("á", NSRange::new(11, 1));
        assert_eq!(bench.name(), "🍵 green teá");
        assert_eq!(bench.selected(), (12, 0));
        assert!(bench.keys.frames.get() >= 3);
    }

    pub(super) fn japanese_is_composed_in_place() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("a", NONE);
        let marked = || -> (bool, NSRange) {
            unsafe {
                (
                    msg_send![bench.view(), hasMarkedText],
                    msg_send![bench.view(), markedRange],
                )
            }
        };
        assert_eq!(marked(), (false, NONE));
        for (words, at) in [("に", 1), ("にほん", 1), ("にほん", 3), ("日本", 2)] {
            bench.mark(words, at);
            assert_eq!(bench.name(), format!("a{words}"));
            let long = words.chars().count();
            assert_eq!(marked(), (true, NSRange::new(1, long)));
            assert_eq!(bench.selected(), (1 + at, 0));
        }
        bench.insert("日本", NONE);
        assert_eq!((bench.name().as_str(), marked().0), ("a日本", false));
        bench.mark("شا", 2);
        let _: () = unsafe { msg_send![bench.view(), unmarkText] };
        assert_eq!((bench.name().as_str(), marked().0), ("a日本شا", false));
    }

    pub(super) fn the_system_finds_the_letters() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("Tea 日本", NONE);
        assert_eq!(bench.part(NSRange::new(4, 9)).as_deref(), Some("日本"));
        assert_eq!(bench.part(NSRange::new(40, 1)), None);
        assert_eq!(bench.part(NONE), None);
        // On the screen, counted from its bottom.
        let (first, last) = (
            bench.place(NSRange::new(0, 1)),
            bench.place(NSRange::new(5, 1)),
        );
        assert!(last.origin.x > first.origin.x && first.size.width > 4.0);
        let window = bench.window.frame();
        let top = window.origin.y + window.size.height;
        assert!(
            first.origin.y > window.origin.y && first.origin.y < top,
            "{first:?}"
        );
        assert!(first.origin.x >= window.origin.x);
        let caret = bench.place(NSRange::new(6, 0));
        assert!((caret.origin.x - (last.origin.x + last.size.width)).abs() < 1.0);
        let middle = NSPoint::new(
            last.origin.x + last.size.width / 4.0,
            last.origin.y + last.size.height / 2.0,
        );
        let at: usize = unsafe { msg_send![bench.view(), characterIndexForPoint: middle] };
        assert_eq!(at, 5);
        // Another field stands lower.
        bench.focus(2);
        let below = bench.place(NSRange::new(0, 0));
        assert!(below.origin.y < first.origin.y);
        // And its second line under its first.
        bench.insert("one\ntwo", NONE);
        let second = bench.place(NSRange::new(5, 1));
        let on = NSPoint::new(second.origin.x + 1.0, second.origin.y + 4.0);
        let at: usize = unsafe { msg_send![bench.view(), characterIndexForPoint: on] };
        assert_eq!(at, 5);
        let first = bench.place(NSRange::new(1, 1));
        let on = NSPoint::new(first.origin.x + 1.0, first.origin.y + 4.0);
        let at: usize = unsafe { msg_send![bench.view(), characterIndexForPoint: on] };
        assert_eq!(at, 1);
    }

    pub(super) fn commands_mean_what_the_mac_means() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("one two three", NONE);
        for (command, selected) in [
            (sel!(moveWordLeft:), (8, 0)),
            (sel!(moveLeftAndModifySelection:), (7, 1)),
            (sel!(moveToBeginningOfLineAndModifySelection:), (0, 8)),
            (sel!(moveRight:), (8, 0)),
            (sel!(moveToEndOfDocument:), (13, 0)),
            (sel!(moveToBeginningOfParagraph:), (0, 0)),
            (sel!(selectAll:), (0, 13)),
            (sel!(noop:), (0, 13)),
        ] {
            bench.command(command);
            assert_eq!(bench.selected(), selected, "{command:?}");
        }
        bench.command(sel!(moveRight:));
        bench.command(sel!(deleteWordBackward:));
        assert_eq!(bench.name(), "one two ");
        bench.command(sel!(deleteToBeginningOfLine:));
        assert_eq!(bench.name(), "");
        // The menu's own, sent to whatever has the keyboard.
        let menu = |s: Sel| -> () {
            let none: Option<&AnyObject> = None;
            // It gives nothing back, whatever `performSelector:` says.
            let _: *mut AnyObject =
                unsafe { msg_send![bench.view(), performSelector: s, withObject: none] };
            bench.frame();
        };
        menu(sel!(undo:));
        assert_eq!(bench.name(), "one two ");
        menu(sel!(selectAll:));
        menu(sel!(copy:));
        bench.command(sel!(moveRight:));
        menu(sel!(paste:));
        assert_eq!(bench.name(), "one two one two ");
        // Return is a line where there are lines, however it is asked for.
        bench.focus(2);
        bench.insert("a", NONE);
        bench.command(sel!(insertNewline:));
        bench.command(sel!(insertLineBreak:));
        assert_eq!(bench.screen.0.borrow().state().notes, "a\n\n");
    }

    pub(super) fn keys_are_heard_by_what_is_around_first() {
        let bench = Bench::new();
        bench.focus(0);
        bench.insert("ab", NONE);
        bench.key(123, "\u{f702}");
        let heard = bench.keys.heard.borrow().clone();
        assert_eq!(heard.len(), 1);
        assert!(
            matches!(heard[0], (123, Some(Change::Go { .. }))),
            "{heard:?}"
        );
        assert_eq!(bench.selected(), (1, 0));
        // A list around the field takes the arrow, and the caret stays.
        bench.key(125, "\u{f701}");
        assert_eq!(bench.screen.0.borrow().state().downs, 1);
        assert_eq!(bench.selected(), (1, 0));
        // A key that is no text's.
        bench.key(36, "\r");
        let last = bench.keys.heard.borrow().last().cloned();
        assert_eq!(last, Some((36, None)));
        assert_eq!(bench.name(), "ab");
        // A shortcut is no input method's, and the library's own keys know it.
        bench.key_with(8, "c", NSEventModifierFlags::Command);
        let last = bench.keys.heard.borrow().last().cloned();
        assert_eq!(last, Some((8, None)));
    }

    pub(super) fn the_keyboard_goes_with_the_focus() {
        let bench = Bench::new();
        let has = || {
            let now = bench.window.firstResponder();
            now.is_some_and(|now| std::ptr::eq(Retained::as_ptr(&now).cast(), bench.view()))
        };
        // Something else in the window has it, and gets it back.
        let main = MainThreadMarker::new().unwrap();
        let other = objc2_app_kit::NSTextView::new(main);
        bench.above.addSubview(&other);
        bench.window.makeFirstResponder(Some(&other));
        assert!(!has());
        assert_eq!(bench.selected(), (NONE.location, 0));
        bench.focus(0);
        assert!(has());
        bench.focus(2);
        assert!(has());
        bench.screen.0.borrow_mut().blur();
        bench.frame();
        assert!(!has());
        let now = bench.window.firstResponder().unwrap();
        assert!(std::ptr::eq(
            Retained::as_ptr(&now).cast(),
            Retained::as_ptr(&other)
        ));
        // The pointer goes to what is under it.
        let point = NSPoint::new(240.0, 220.0);
        assert!(bench.view().hitTest(point).is_none());
        // It goes with the bridge.
        let above = bench.above.clone();
        assert_eq!(above.subviews().len(), 2);
        drop(bench);
        assert_eq!(above.subviews().len(), 1);
    }

    pub(super) fn a_password_is_dots() {
        let bench = Bench::new();
        bench.focus(1);
        bench.insert("h🍵", NONE);
        assert_eq!(bench.screen.0.borrow().state().secret, "h🍵");
        assert_eq!(bench.part(NSRange::new(0, 3)).as_deref(), Some("•••"));
        let kind: Option<Retained<NSString>> = unsafe { msg_send![bench.view(), contentType] };
        assert!(kind.is_some_and(|k| k.to_string().contains("assword")));
        let may: isize = unsafe { msg_send![bench.view(), inlinePredictionType] };
        assert_eq!(may, 1, "nothing is suggested for a password");
        bench.focus(0);
        let may: isize = unsafe { msg_send![bench.view(), inlinePredictionType] };
        assert_eq!(may, 0);
    }

    // ------------------------------------------------------------ read aloud

    fn children(of: &AnyObject) -> Vec<Retained<AnyObject>> {
        let children: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![of, accessibilityChildren] };
        children.map_or_default(|c| c.to_vec())
    }

    fn says_of(of: &AnyObject, what: Sel) -> String {
        let said: Option<Retained<AnyObject>> = unsafe { msg_send![of, performSelector: what] };
        let said = said.and_then(|s| s.downcast::<NSString>().ok());
        said.map_or_default(|s| s.to_string())
    }

    fn all(of: &AnyObject) -> Vec<Retained<AnyObject>> {
        let mut found = Vec::new();
        for child in children(of) {
            found.push(child.clone());
            found.extend(all(&child));
        }
        found
    }

    impl Bench {
        fn read(&self) -> Vec<(String, String)> {
            let all = all(&self.above);
            all.iter()
                .map(|e| {
                    let title = says_of(e, sel!(accessibilityTitle));
                    let value = says_of(e, sel!(accessibilityValue));
                    let name = if title.is_empty() { value } else { title };
                    (says_of(e, sel!(accessibilityRole)), name)
                })
                .collect()
        }

        fn find(&self, name: &str) -> Retained<AnyObject> {
            let called = |e: &Retained<AnyObject>| says_of(e, sel!(accessibilityTitle)) == name;
            all(&self.above).into_iter().find(called).expect(name)
        }

        /// Chooses what can be done with something by its name, as `VoiceOver`
        /// does.
        fn act(&self, name: &str, act: &str) {
            let element = self.find(name);
            let asks = sel!(accessibilityCustomActions);
            let answers: bool =
                unsafe { msg_send![&*element, isAccessibilitySelectorAllowed: asks] };
            assert!(answers);
            let acts: Option<Retained<NSArray<NSAccessibilityCustomAction>>> =
                unsafe { msg_send![&*element, accessibilityCustomActions] };
            let acts = acts.map_or_default(|a| a.to_vec());
            let found = acts.iter().find(|a| a.name().to_string() == act);
            let block = found.expect(act).handler();
            assert!(unsafe { (*block).call(()) }.as_bool());
            self.frame();
        }
    }

    pub(super) fn the_tree_is_read_and_worked() {
        let bench = Bench::new();
        // The first question wakes it, and the next is answered.
        let _ = bench.read();
        bench.frame();
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let read = bench.read();
        for wanted in [
            pair("AXTextField", "Item name"),
            pair("AXTextArea", "Notes"),
            pair("AXButton", "Add"),
        ] {
            assert!(read.contains(&wanted), "{wanted:?} in {read:?}");
        }
        bench.focus(0);
        bench.insert("Tea", NONE);
        let name = bench.find("Item name");
        assert_eq!(says_of(&name, sel!(accessibilityValue)), "Tea");
        // The keyboard's own view is not in it, and says what the window's does.
        bench.reader.focused(true);
        let has: Option<Retained<AnyObject>> =
            unsafe { msg_send![bench.view(), accessibilityFocusedUIElement] };
        assert_eq!(
            has.map(|h| says_of(&h, sel!(accessibilityTitle))),
            Some("Item name".into())
        );

        let press = |name: &str| {
            let element = bench.find(name);
            let did: bool = unsafe { msg_send![&*element, accessibilityPerformPress] };
            assert!(did);
            bench.frame();
        };
        press("Add");
        assert_eq!(bench.screen.0.borrow().state().added, ["Tea"]);
        // A dialog is all there is.
        press("Remove");
        let read = bench.read();
        assert!(read.iter().any(|(_, name)| name == "Keep"), "{read:?}");
        assert!(read.iter().all(|(_, name)| name != "Add"), "{read:?}");
        press("Keep");
        assert!(bench.read().iter().any(|(_, name)| name == "Add"));
        // What a swipe would do is offered by its name.
        bench.act("Add", "Take back");
        assert_eq!(bench.screen.0.borrow().state().added, [""; 0]);
        // What is written by it is written.
        let name = bench.find("Item name");
        let words = NSString::from_str("Sugar");
        let _: () = unsafe { msg_send![&*name, setAccessibilityValue: &*words] };
        bench.frame();
        assert_eq!(bench.name(), "Sugar");
        assert_eq!(bench.screen.words(0..9), "Sugar");
    }

    /// In a window whose view counts from the bottom, on whatever screen the Mac
    /// has: the reader's ring is around what is seen.
    pub(super) fn everything_is_where_it_is_seen() {
        let bench = Bench::new();
        let _ = bench.read();
        bench.frame();
        bench.focus(2);
        bench.insert("one\ntwo", NONE);
        assert!(!bench.above.isFlipped());
        for name in ["Item name", "Notes", "Add"] {
            let element = bench.find(name);
            let frame: NSRect = unsafe { msg_send![&*element, accessibilityFrame] };
            // The same place, by the library's own account.
            let root = bench.screen.0.borrow();
            let screen = root.screen(1.0);
            let called = |n: &prismata_a11y::accesskit::Node| n.label() == Some(name);
            let (id, _) = screen.nodes.iter().find(|(_, n)| called(n)).unwrap();
            let mut waiting: Vec<_> = root.element().into_iter().collect();
            let mut found = None;
            while let Some(at) = waiting.pop() {
                if prismata_ui::access::node_of(at) == *id {
                    found = Some(root.tree().in_window(at));
                }
                waiting.extend(root.tree().get(at).unwrap().children());
            }
            let f = found.unwrap();
            let tall = bench.above.bounds().size.height;
            let seen = NSRect::new(
                NSPoint::new(f.x, tall - f.y - f.height),
                NSSize::new(f.width, f.height),
            );
            let seen = bench.above.convertRect_toView(seen, None);
            let seen = bench.window.convertRectToScreen(seen);
            let near = |a: f64, b: f64| (a - b).abs() < 0.6;
            assert!(
                near(frame.origin.x, seen.origin.x)
                    && near(frame.origin.y, seen.origin.y)
                    && near(frame.size.width, seen.size.width)
                    && near(frame.size.height, seen.size.height),
                "{name}: {frame:?} and {seen:?}"
            );
            // And what is under the pointer there is that.
            let middle = NSPoint::new(
                frame.origin.x + frame.size.width / 2.0,
                frame.origin.y + frame.size.height / 2.0,
            );
            drop(root);
            let hit: Option<Retained<AnyObject>> =
                unsafe { msg_send![&*bench.above, accessibilityHitTest: middle] };
            let hit = hit.expect("something is there");
            assert_eq!(says_of(&hit, sel!(accessibilityTitle)), name);
        }
    }

    /// The window is told that it has the keyboard and that it does not, by the
    /// notices the system sends. It never really has it.
    pub(super) fn keys_are_kept_only_while_a_password_is_typed() {
        use objc2_app_kit::{NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification};
        use objc2_foundation::NSNotificationCenter;
        let kept = || KEPT.with(|k| std::mem::take(&mut *k.borrow_mut()));
        let bench = Bench::new();
        let has = |key: bool| {
            let center = NSNotificationCenter::defaultCenter();
            unsafe {
                let name = if key {
                    NSWindowDidBecomeKeyNotification
                } else {
                    NSWindowDidResignKeyNotification
                };
                center.postNotificationName_object(name, Some(bench.window.as_ref()));
            }
        };
        bench.focus(1);
        assert_eq!(kept(), [] as [bool; 0], "it has no keyboard");
        has(true);
        assert_eq!(kept(), [true]);
        // At once, and not at the next frame.
        has(false);
        assert_eq!(kept(), [false]);
        has(true);
        bench.focus(0);
        assert_eq!(kept(), [true, false], "another field");
        bench.focus(1);
        assert_eq!(kept(), [true]);
        drop(bench);
        assert_eq!(kept(), [false], "it is gone");
    }

    pub(super) fn the_clipboard_keeps_words() {
        use objc2_app_kit::NSPasteboard;
        use prismata_platform::apple::AppleClipboard;
        use prismata_text::typing::Clipboard;
        // One of the test's own. The Mac's is not touched.
        let board = NSPasteboard::pasteboardWithUniqueName();
        let clipboard = AppleClipboard::on(board.clone());
        assert_eq!(clipboard.words(), None);
        // What another application left there, which is more than words, goes.
        let kind = NSString::from_str("test.prismata.other");
        board.clearContents();
        board.setString_forType(&NSString::from_str("other"), &kind);
        clipboard.put("Tea 日本 🍵");
        assert!(board.stringForType(&kind).is_none());
        clipboard.put("نعناع");
        assert_eq!(clipboard.words().as_deref(), Some("نعناع"));
        let _: () = unsafe { msg_send![&*board, releaseGlobally] };
    }

    /// The role of a heading is `AXHeading`, and the adapter of 26 December 2026
    /// gives another word (S-01 §3). This fails when that is mended, and then
    /// goes, with the note of it in the handoff.
    pub(super) fn the_adapters_heading_has_another_name() {
        let bench = Bench::new();
        let _ = bench.read();
        bench.frame();
        let read = bench.read();
        let heading = read.iter().find(|(_, name)| name == "Shopping list");
        assert_eq!(heading.map(|(role, _)| role.as_str()), Some("Heading"));
    }
}
