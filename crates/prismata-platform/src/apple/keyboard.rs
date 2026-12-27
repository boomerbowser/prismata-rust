//! What a person types on a Mac: the system's input methods, dictation, the
//! emoji and character viewer, held accents and a person's own key bindings
//! (design 08 §4).
//!
//! The system types into a view. This one is clear, lies over the window's own
//! and has the keyboard only while a field has the focus, so it works in any
//! window, whoever made it. The pointer passes through it.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSEvent, NSResponder, NSTextContent, NSTextContentType,
    NSTextContentTypeNewPassword, NSTextContentTypeOneTimeCode, NSTextContentTypePassword,
    NSTextContentTypeUsername, NSTextInputClient, NSTextInputTraitType, NSView,
    NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSNotFound, NSNotification,
    NSNotificationCenter, NSPoint, NSRange, NSRangePointer, NSRect, NSSize, NSString, NSUInteger,
};
use prismata_text::typing::{Content, Notice, Watch};
use prismata_text::{Change, Entry, Erase, Go, Rect, Typing};

/// What a bridge asks of whoever has the window.
pub trait MacKeys {
    /// A key that no input method took. `means` is what it means in a field, by
    /// the system's key bindings and the person's own. Whatever is around the
    /// field hears the key first.
    fn key(&self, event: &NSEvent, means: Option<Change>);

    /// The words changed, or the selection, and a frame is to be drawn.
    fn changed(&self);
}

struct Client {
    typing: Rc<dyn Typing>,
    keys: Rc<dyn MacKeys>,
    watch: RefCell<Watch>,
    /// The key that is going down, until something takes it.
    event: RefCell<Option<Retained<NSEvent>>>,
    /// This window has the keyboard.
    key: Cell<bool>,
    /// It asks for a password now, and no other application sees the keys.
    secret: Cell<bool>,
    /// Keeps the keys from other applications, or no longer.
    keep: fn(bool),
}

/// The change that one of the system's commands means in a field.
fn change_of(command: Sel, paragraphs: bool) -> Option<Change> {
    use Go::{
        Down, End, Left, LineEnd, LineStart, ParagraphEnd, ParagraphStart, Right, Start, Up,
        WordLeft, WordRight,
    };
    let name = command.name().to_str().ok()?.strip_suffix(':')?;
    let (name, extend) = match name.strip_suffix("AndModifySelection") {
        Some(name) => (name, true),
        None => (name, false),
    };
    let to = match name {
        "moveLeft" | "moveBackward" => Left,
        "moveRight" | "moveForward" => Right,
        "moveUp" => Up,
        "moveDown" => Down,
        "moveWordLeft" | "moveWordBackward" => WordLeft,
        "moveWordRight" | "moveWordForward" => WordRight,
        "moveToBeginningOfLine" | "moveToLeftEndOfLine" => LineStart,
        "moveToEndOfLine" | "moveToRightEndOfLine" => LineEnd,
        "moveToBeginningOfParagraph" | "moveParagraphBackward" => ParagraphStart,
        "moveToEndOfParagraph" | "moveParagraphForward" => ParagraphEnd,
        "moveToBeginningOfDocument" => Start,
        "moveToEndOfDocument" => End,
        _ => {
            return Some(match name {
                "deleteBackward" | "deleteBackwardByDecomposingPreviousCharacter" => {
                    Change::Erase(Erase::Back)
                }
                "deleteForward" => Change::Erase(Erase::Forward),
                "deleteWordBackward" => Change::Erase(Erase::WordBack),
                "deleteWordForward" => Change::Erase(Erase::WordForward),
                "deleteToBeginningOfLine" | "deleteToBeginningOfParagraph" => {
                    Change::Erase(Erase::LineBack)
                }
                "deleteToEndOfLine" | "deleteToEndOfParagraph" => Change::Erase(Erase::LineForward),
                "insertNewline" | "insertParagraphSeparator" if paragraphs => Change::Return,
                // Asked for with a modifier, so that it is a line even where
                // Return sends.
                "insertLineBreak" | "insertNewlineIgnoringFieldEditor" if paragraphs => {
                    Change::Insert {
                        words: "\n".to_owned(),
                        over: None,
                    }
                }
                "selectAll" => Change::SelectAll,
                "undo" => Change::Undo,
                "redo" => Change::Redo,
                "copy" => Change::Copy,
                "cut" => Change::Cut,
                "paste" | "pasteAsPlainText" => Change::Paste,
                _ => return None,
            });
        }
    };
    Some(Change::Go { to, extend })
}

/// A stretch as the system gives it. Nothing where it says there is none.
#[allow(clippy::cast_sign_loss, reason = "it is compared with what it is")]
fn stretch(range: NSRange) -> Option<Range<usize>> {
    let none = NSNotFound as usize;
    (range.location != none).then(|| range.location..range.location.saturating_add(range.length))
}

fn range(stretch: Option<Range<usize>>) -> NSRange {
    match stretch {
        Some(stretch) => NSRange::new(stretch.start, stretch.len()),
        #[allow(clippy::cast_sign_loss, reason = "the system's own word for none")]
        None => NSRange::new(NSNotFound as usize, 0),
    }
}

/// The words of a string, with attributes or without.
#[allow(unsafe_code, reason = "the system sends one of two classes")]
fn words(string: &AnyObject) -> String {
    if let Some(string) = string.downcast_ref::<NSAttributedString>() {
        return string.string().to_string();
    }
    let string = string.downcast_ref::<NSString>();
    string.map_or_default(ToString::to_string)
}

define_class!(
    // SAFETY: `NSView` allows subclasses; this one draws nothing, overrides what
    // is meant to be, and has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Client]
    struct TypingView;

    // SAFETY: nothing is asked of one but what `NSView` does already.
    unsafe impl NSObjectProtocol for TypingView {}

    impl TypingView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> *mut NSView {
            std::ptr::null_mut()
        }

        #[unsafe(method(prismataHasKeys:))]
        fn has_keys(&self, _: &NSNotification) {
            self.has_window(true);
        }

        #[unsafe(method(prismataLostKeys:))]
        fn lost_keys(&self, _: &NSNotification) {
            self.has_window(false);
        }

        #[unsafe(method(viewDidMoveToWindow))]
        fn moved(&self) {
            self.stop_listening();
            self.listen();
        }

        // The window's view has the tree. This one is not in it.
        #[unsafe(method(isAccessibilityElement))]
        fn is_accessibility_element(&self) -> bool {
            false
        }

        #[unsafe(method_id(accessibilityFocusedUIElement))]
        fn accessibility_focused(&self) -> Option<Retained<AnyObject>> {
            self.above_says()
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.typed(event);
        }

        #[unsafe(method(copy:))]
        fn copy_words(&self, _: Option<&AnyObject>) {
            self.does(Change::Copy);
        }

        #[unsafe(method(cut:))]
        fn cut_words(&self, _: Option<&AnyObject>) {
            self.does(Change::Cut);
        }

        #[unsafe(method(paste:))]
        fn paste_words(&self, _: Option<&AnyObject>) {
            self.does(Change::Paste);
        }

        #[unsafe(method(selectAll:))]
        fn select_all(&self, _: Option<&AnyObject>) {
            self.does(Change::SelectAll);
        }

        #[unsafe(method(undo:))]
        fn undo(&self, _: Option<&AnyObject>) {
            self.does(Change::Undo);
        }

        #[unsafe(method(redo:))]
        fn redo(&self, _: Option<&AnyObject>) {
            self.does(Change::Redo);
        }

        // What the system may do by itself while a person types.
        #[unsafe(method(autocorrectionType))]
        fn autocorrection(&self) -> NSTextInputTraitType {
            self.may(|e| e.corrects)
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking(&self) -> NSTextInputTraitType {
            self.may(|e| e.corrects)
        }

        #[unsafe(method(textCompletionType))]
        fn completion(&self) -> NSTextInputTraitType {
            self.may(|e| e.corrects)
        }

        #[unsafe(method(inlinePredictionType))]
        fn prediction(&self) -> NSTextInputTraitType {
            self.may(|e| e.corrects)
        }
    }

    // SAFETY: every method that has to be there is, with the types it asks for.
    unsafe impl NSTextInputClient for TypingView {
        #[unsafe(method(insertText:replacementRange:))]
        fn insert(&self, string: &AnyObject, over: NSRange) {
            self.takes_key();
            self.does(Change::Insert {
                words: words(string),
                over: stretch(over),
            });
        }

        #[unsafe(method(doCommandBySelector:))]
        fn command(&self, command: Sel) {
            self.commanded(command);
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        fn compose(&self, string: &AnyObject, selected: NSRange, over: NSRange) {
            self.takes_key();
            self.does(Change::Compose {
                words: words(string),
                selected: stretch(selected),
                over: stretch(over),
            });
        }

        #[unsafe(method(unmarkText))]
        fn finish(&self) {
            self.takes_key();
            self.does(Change::Finish);
        }

        #[unsafe(method(selectedRange))]
        fn selected(&self) -> NSRange {
            range(self.ivars().typing.standing().map(|s| s.selected()))
        }

        #[unsafe(method(markedRange))]
        fn marked(&self) -> NSRange {
            range(self.ivars().typing.standing().and_then(|s| s.composing))
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked(&self) -> bool {
            let now = self.ivars().typing.standing();
            now.is_some_and(|s| s.composing.is_some())
        }

        #[unsafe(method_id(attributedSubstringForProposedRange:actualRange:))]
        fn part(&self, asked: NSRange, actual: NSRangePointer) -> Option<Retained<NSAttributedString>> {
            self.words_of(asked, actual)
        }

        #[unsafe(method_id(validAttributesForMarkedText))]
        fn attributes(&self) -> Retained<NSArray<NSAttributedStringKey>> {
            NSArray::new()
        }

        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        fn place(&self, asked: NSRange, actual: NSRangePointer) -> NSRect {
            let typing = &self.ivars().typing;
            let Some(part) = self.within(asked) else {
                return self.on_screen(typing.field().unwrap_or_default());
            };
            tell(actual, range(Some(part.clone())));
            let first = typing.places(part.clone()).into_iter().next();
            let caret = || typing.caret(part.start);
            self.on_screen(first.or_else(caret).unwrap_or_default())
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn index_at(&self, point: NSPoint) -> NSUInteger {
            let window = self.window();
            let point = window.map(|w| w.convertPointFromScreen(point));
            let point = point.map(|p| self.convertPoint_fromView(p, None));
            let at = point.and_then(|p| self.ivars().typing.nearest((p.x, p.y)));
            #[allow(clippy::cast_sign_loss, reason = "the system's own word for none")]
            at.unwrap_or(NSNotFound as usize)
        }

        #[unsafe(method(documentVisibleRect))]
        fn visible(&self) -> NSRect {
            self.on_screen(self.ivars().typing.field().unwrap_or_default())
        }
    }

    // SAFETY: the one property there is, read and written.
    unsafe impl NSTextContent for TypingView {
        #[unsafe(method_id(contentType))]
        fn content(&self) -> Option<Retained<NSTextContentType>> {
            let content = self.ivars().typing.entry().and_then(|e| e.content);
            content.and_then(content_type)
        }

        #[unsafe(method(setContentType:))]
        fn set_content(&self, _: Option<&NSTextContentType>) {}
    }
);

#[allow(unsafe_code, reason = "AppKit's own names")]
fn content_type(content: Content) -> Option<Retained<NSTextContentType>> {
    // SAFETY: these are constants of every macOS the library supports.
    let name = unsafe {
        match content {
            Content::Username => NSTextContentTypeUsername,
            Content::Password => NSTextContentTypePassword,
            Content::NewPassword => NSTextContentTypeNewPassword,
            Content::OneTimeCode => NSTextContentTypeOneTimeCode,
            _ => return None,
        }
    };
    Some(name.retain())
}

#[allow(unsafe_code, reason = "the system may ask what it really got")]
fn tell(actual: NSRangePointer, range: NSRange) {
    if !actual.is_null() {
        // SAFETY: not null, and the system's own place for the answer.
        unsafe { actual.write(range) };
    }
}

#[link(name = "Carbon", kind = "framework")]
#[allow(unsafe_code, reason = "what a password field of the system's calls")]
unsafe extern "C" {
    fn EnableSecureEventInput() -> i32;
    fn DisableSecureEventInput() -> i32;
}

impl TypingView {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(
        typing: Rc<dyn Typing>,
        keys: Rc<dyn MacKeys>,
        keep: fn(bool),
        frame: NSRect,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Client {
            typing,
            keys,
            watch: RefCell::default(),
            event: RefCell::default(),
            key: Cell::new(false),
            secret: Cell::new(false),
            keep,
        });
        // SAFETY: `NSView`'s own initialiser.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    /// Does what the system asks, and notes that the system knows of it.
    fn does(&self, change: Change) {
        let client = self.ivars();
        client.typing.change(change);
        client.watch.borrow_mut().knows(&*client.typing);
        client.keys.changed();
    }

    /// Something took the key that is going down.
    fn takes_key(&self) -> Option<Retained<NSEvent>> {
        self.ivars().event.borrow_mut().take()
    }

    fn typed(&self, event: &NSEvent) {
        let client = self.ivars();
        *client.event.borrow_mut() = Some(event.retain());
        let took = self.inputContext().is_some_and(|c| c.handleEvent(event));
        // It may have been taken by an input method without a word.
        if let Some(event) = self.takes_key().filter(|_| !took) {
            client.keys.key(&event, None);
        }
    }

    fn commanded(&self, command: Sel) {
        let client = self.ivars();
        let paragraphs = client.typing.entry().is_some_and(|e| e.paragraphs);
        let means = change_of(command, paragraphs);
        match (self.takes_key(), means) {
            (Some(event), means) => {
                client.keys.key(&event, means);
                client.watch.borrow_mut().knows(&*client.typing);
            }
            // With no key: dictation, or Voice Control.
            (None, Some(change)) => self.does(change),
            (None, None) if command == sel!(insertNewline:) => self.does(Change::Return),
            (None, None) => {}
        }
    }

    fn words_of(
        &self,
        asked: NSRange,
        actual: NSRangePointer,
    ) -> Option<Retained<NSAttributedString>> {
        let part = self.within(asked)?;
        tell(actual, range(Some(part.clone())));
        let words = NSString::from_str(&self.ivars().typing.words(part));
        Some(NSAttributedString::from_nsstring(&words))
    }

    /// A stretch the system asks for, as much of it as there is.
    fn within(&self, asked: NSRange) -> Option<Range<usize>> {
        let length = self.ivars().typing.standing()?.length;
        let asked = stretch(asked)?;
        (asked.start <= length).then(|| asked.start..asked.end.min(length))
    }

    /// A place in the window as the system has it: on the screen, from the
    /// bottom.
    fn on_screen(&self, place: Rect) -> NSRect {
        let place = NSRect::new(
            NSPoint::new(place.x, place.y),
            NSSize::new(place.width, place.height),
        );
        let place = self.convertRect_toView(place, None);
        self.window()
            .map_or(place, |w| w.convertRectToScreen(place))
    }

    fn may(&self, asks: impl Fn(&Entry) -> bool) -> NSTextInputTraitType {
        match self.ivars().typing.entry() {
            Some(entry) if asks(&entry) => NSTextInputTraitType::Default,
            _ => NSTextInputTraitType::No,
        }
    }

    #[allow(unsafe_code, reason = "a property of the view that it lies on")]
    fn above_says(&self) -> Option<Retained<AnyObject>> {
        // SAFETY: only this view's owner takes it out of the one above, on this
        // thread.
        let above = unsafe { self.superview() }?;
        // SAFETY: every `NSView` answers this, with an object or nil.
        unsafe { msg_send![&*above, accessibilityFocusedUIElement] }
    }

    /// Keeps the keys of a password from other applications, while this window has
    /// the keyboard. That is so for every application on the Mac until it is
    /// taken back, so it is taken back the moment the window has it no longer
    /// (Apple's TN2150), and not at the next frame: there may be none.
    fn keep_secret(&self) {
        let client = self.ivars();
        let entry = client.typing.entry();
        let secret = client.key.get() && entry.is_some_and(|e| e.secret);
        if client.secret.replace(secret) != secret {
            (client.keep)(secret);
        }
    }

    fn has_window(&self, key: bool) {
        self.ivars().key.set(key);
        self.keep_secret();
    }

    /// Hears when the window has the keyboard, and when it does not.
    #[allow(unsafe_code, reason = "names of AppKit's, and methods of this view")]
    fn listen(&self) {
        let center = NSNotificationCenter::defaultCenter();
        let window = self.window();
        self.ivars()
            .key
            .set(window.as_ref().is_some_and(|w| w.isKeyWindow()));
        let window = window.as_deref().map(AsRef::as_ref);
        // SAFETY: this view has both methods, which take the notice, and is taken
        // off the list before it is gone.
        unsafe {
            for (name, method) in [
                (NSWindowDidBecomeKeyNotification, sel!(prismataHasKeys:)),
                (NSWindowDidResignKeyNotification, sel!(prismataLostKeys:)),
            ] {
                center.addObserver_selector_name_object(self, method, Some(name), window);
            }
        }
    }

    #[allow(unsafe_code, reason = "a call that takes any object")]
    fn stop_listening(&self) {
        // SAFETY: taking off what is not on the list does nothing.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(self) };
    }
}

/// The system's own call for it. Each is made once for the other.
#[allow(unsafe_code, reason = "Carbon's call, which has no other name")]
fn keep_keys(secret: bool) {
    // SAFETY: they take nothing.
    unsafe {
        if secret {
            EnableSecureEventInput();
        } else {
            DisableSecureEventInput();
        }
    }
}

/// A Mac's keyboard, for one window.
pub struct MacKeyboard {
    view: Retained<TypingView>,
    /// What had the keyboard before a field did.
    before: RefCell<Option<Weak<NSResponder>>>,
}

impl core::fmt::Debug for MacKeyboard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MacKeyboard").finish_non_exhaustive()
    }
}

impl MacKeyboard {
    /// Lets the system type into whatever field `typing` has, over `above`, which
    /// is what the library draws in.
    #[must_use]
    pub fn new(
        above: &NSView,
        typing: Rc<dyn Typing>,
        keys: Rc<dyn MacKeys>,
        main: MainThreadMarker,
    ) -> Self {
        Self::keeping(above, typing, keys, keep_keys, main)
    }

    /// The same, with another way to keep the keys of a password from other
    /// applications: a test must not do that to the whole Mac.
    #[doc(hidden)]
    #[must_use]
    pub fn keeping(
        above: &NSView,
        typing: Rc<dyn Typing>,
        keys: Rc<dyn MacKeys>,
        keep: fn(bool),
        main: MainThreadMarker,
    ) -> Self {
        let view = TypingView::new(typing, keys, keep, above.bounds(), main);
        let all = NSAutoresizingMaskOptions::ViewWidthSizable
            | NSAutoresizingMaskOptions::ViewHeightSizable;
        view.setAutoresizingMask(all);
        above.addSubview(&view);
        Self {
            view,
            before: RefCell::default(),
        }
    }

    /// The view that the system types into.
    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.view
    }

    /// Tells the system what it did not do itself. A host calls this after each
    /// frame.
    pub fn frame(&self) {
        let client = self.view.ivars();
        let notices = client.watch.borrow_mut().look(&*client.typing);
        let context = self.view.inputContext();
        for notice in notices {
            match notice {
                Notice::Began(_) => self.begin(),
                Notice::Ended => self.end(),
                Notice::Words(now) | Notice::Selected(now) => {
                    if let Some(context) = &context {
                        if now.composing.is_none() {
                            context.discardMarkedText();
                        }
                        context.textInputClientDidUpdateSelection();
                    }
                }
                Notice::Moved(_) => {
                    if let Some(context) = &context {
                        context.invalidateCharacterCoordinates();
                    }
                }
            }
        }
        self.view.keep_secret();
    }

    fn begin(&self) {
        let Some(window) = self.view.window() else {
            return;
        };
        let now = window.firstResponder();
        let mine: &NSResponder = &self.view;
        if now.as_deref().is_some_and(|now| std::ptr::eq(now, mine)) {
            // The same view, and another field.
            if let Some(context) = self.view.inputContext() {
                context.discardMarkedText();
                context.invalidateCharacterCoordinates();
            }
            return;
        }
        *self.before.borrow_mut() = now.as_deref().map(Weak::new);
        window.makeFirstResponder(Some(mine));
    }

    #[allow(unsafe_code, reason = "a property of the view that it lies on")]
    fn end(&self) {
        let Some(window) = self.view.window() else {
            return;
        };
        let mine: &NSResponder = &self.view;
        let has = window.firstResponder();
        if has.is_some_and(|has| std::ptr::eq(&raw const *has, mine)) {
            let before = self.before.borrow_mut().take().and_then(|b| b.load());
            // SAFETY: only this takes the view out of the one above.
            let above = unsafe { self.view.superview() }.map(Retained::into_super);
            window.makeFirstResponder(before.or(above).as_deref());
        }
    }
}

impl Drop for MacKeyboard {
    fn drop(&mut self) {
        self.view.stop_listening();
        self.view.has_window(false);
        self.end();
        self.view.removeFromSuperview();
    }
}
