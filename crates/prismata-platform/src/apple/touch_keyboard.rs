//! What a person types on an iPhone and an iPad: the keyboard with its
//! corrections and suggestions, dictation, Scribble, passwords and codes the
//! system offers, and a keyboard of keys (design 08 §4).
//!
//! The system types into a view. This one is clear and lies over the field that
//! has the focus, no larger than that. The system draws its own caret, handles,
//! loupe and menu on it, so the library draws none of those here.

use std::cell::{OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSNotFound,
    NSRange, NSSet, NSString,
};
use objc2_ui_kit::{
    NSWritingDirection, UIKeyInput, UIKeyboardType, UIPasteboard, UIPress, UIPressesEvent,
    UIReturnKeyType, UITextAutocapitalizationType, UITextAutocorrectionType, UITextContentType,
    UITextContentTypeAddressCity, UITextContentTypeAddressState, UITextContentTypeCountryName,
    UITextContentTypeEmailAddress, UITextContentTypeFamilyName, UITextContentTypeFullStreetAddress,
    UITextContentTypeGivenName, UITextContentTypeName, UITextContentTypeNewPassword,
    UITextContentTypeOneTimeCode, UITextContentTypeOrganizationName, UITextContentTypePassword,
    UITextContentTypePostalCode, UITextContentTypeTelephoneNumber, UITextContentTypeUsername,
    UITextInlinePredictionType, UITextInput, UITextInputDelegate, UITextInputTokenizer,
    UITextInputTraits, UITextInteraction, UITextInteractionMode, UITextLayoutDirection,
    UITextPosition, UITextRange, UITextSelectionRect, UITextSmartDashesType, UITextSmartQuotesType,
    UITextSpellCheckingType, UITextStorageDirection, UIView,
};
use prismata_text::typing::{Capitals, Content, Keys, Notice, Returns, Watch};
use prismata_text::{Change, Entry, Erase, Go, Rect, Typing};

use super::old;
use super::touch_reader::TouchReader;

/// What a bridge asks of whoever has the window.
pub trait TouchKeys {
    /// A key of a keyboard went down or came up. Returns whether it meant
    /// something to what is around the field, and is not the text's.
    fn press(&self, press: &UIPress, down: bool) -> bool;

    /// The words changed, or the selection, and a frame is to be drawn.
    fn changed(&self);
}

struct Client {
    typing: Rc<dyn Typing>,
    keys: Rc<dyn TouchKeys>,
    reader: Rc<TouchReader>,
    watch: RefCell<Watch>,
    /// Where the field stands in the view above.
    place: RefCell<Rect>,
    delegate: RefCell<Option<Retained<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<ProtocolObject<dyn UITextInputTokenizer>>>,
}

define_class!(
    // SAFETY: `UIView` allows subclasses; this one overrides what is meant to be,
    // and has no `Drop`.
    #[unsafe(super(UIView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Client]
    struct TypingView;

    // SAFETY: nothing is asked of one but what `UIView` does already.
    unsafe impl NSObjectProtocol for TypingView {}

    impl TypingView {
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first(&self) -> bool {
            true
        }

        #[unsafe(method(becomeFirstResponder))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn become_first(&self) -> bool {
            // SAFETY: the class above answers it.
            let did: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if did {
                let field = self.ivars().typing.standing().map(|s| s.field);
                self.ivars().reader.types_into(self, field);
            }
            did
        }

        #[unsafe(method(resignFirstResponder))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn resign_first(&self) -> bool {
            self.ivars().reader.types_into(self, None);
            // SAFETY: the class above answers it.
            unsafe { msg_send![super(self), resignFirstResponder] }
        }

        #[unsafe(method(accessibilityElementDidBecomeFocused))]
        fn read_here(&self) {
            self.ivars().reader.redirect();
        }

        // Of a password it is as many dots, which `Typing` gives.
        #[unsafe(method_id(accessibilityValue))]
        fn accessibility_value(&self) -> Option<Retained<NSString>> {
            Some(NSString::from_str(&self.ivars().typing.words(0..usize::MAX)))
        }

        #[unsafe(method(canPerformAction:withSender:))]
        fn can_do(&self, action: Sel, _: Option<&AnyObject>) -> bool {
            self.may(action)
        }

        #[unsafe(method(copy:))]
        fn copy_words(&self, _: Option<&AnyObject>) {
            self.does_unasked(Change::Copy);
        }

        #[unsafe(method(cut:))]
        fn cut_words(&self, _: Option<&AnyObject>) {
            self.does_unasked(Change::Cut);
        }

        #[unsafe(method(paste:))]
        fn paste_words(&self, _: Option<&AnyObject>) {
            self.does_unasked(Change::Paste);
        }

        #[unsafe(method(select:))]
        fn select_word(&self, _: Option<&AnyObject>) {
            let typing = &self.ivars().typing;
            let word = typing.standing().map(|now| typing.word(now.focus));
            if let Some(word) = word {
                self.does_unasked(Change::Select {
                    anchor: word.start,
                    focus: word.end,
                });
            }
        }

        #[unsafe(method(selectAll:))]
        fn select_all(&self, _: Option<&AnyObject>) {
            self.does_unasked(Change::SelectAll);
        }

        #[unsafe(method(pressesBegan:withEvent:))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.pressed(presses, true) {
                // SAFETY: the class above answers it.
                let _: () = unsafe { msg_send![super(self), pressesBegan: presses, withEvent: event] };
            }
        }

        #[unsafe(method(pressesEnded:withEvent:))]
        #[allow(unsafe_code, reason = "what the class above does")]
        fn presses_ended(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.pressed(presses, false) {
                // SAFETY: the class above answers it.
                let _: () = unsafe { msg_send![super(self), pressesEnded: presses, withEvent: event] };
            }
        }

        // The bar over the space key, held and dragged.
        #[unsafe(method(beginFloatingCursorAtPoint:))]
        fn begin_floating(&self, _: CGPoint) {}

        #[unsafe(method(updateFloatingCursorAtPoint:))]
        fn float(&self, point: CGPoint) {
            if let Some(at) = self.nearest(point) {
                self.does_unasked(Change::Select {
                    anchor: at,
                    focus: at,
                });
            }
        }

        #[unsafe(method(endFloatingCursor))]
        fn end_floating(&self) {}
    }

    // SAFETY: each has the type it asks for.
    unsafe impl UITextInputTraits for TypingView {
        #[unsafe(method(autocapitalizationType))]
        fn capitals(&self) -> UITextAutocapitalizationType {
            match self.entry().capitals {
                Capitals::None => UITextAutocapitalizationType::None,
                Capitals::Words => UITextAutocapitalizationType::Words,
                Capitals::Sentences => UITextAutocapitalizationType::Sentences,
                Capitals::All => UITextAutocapitalizationType::AllCharacters,
            }
        }

        #[unsafe(method(autocorrectionType))]
        fn corrects(&self) -> UITextAutocorrectionType {
            if self.entry().corrects {
                UITextAutocorrectionType::Default
            } else {
                UITextAutocorrectionType::No
            }
        }

        #[unsafe(method(spellCheckingType))]
        fn spells(&self) -> UITextSpellCheckingType {
            if self.entry().corrects {
                UITextSpellCheckingType::Default
            } else {
                UITextSpellCheckingType::No
            }
        }

        #[unsafe(method(smartQuotesType))]
        fn quotes(&self) -> UITextSmartQuotesType {
            if self.entry().corrects {
                UITextSmartQuotesType::Default
            } else {
                UITextSmartQuotesType::No
            }
        }

        #[unsafe(method(smartDashesType))]
        fn dashes(&self) -> UITextSmartDashesType {
            if self.entry().corrects {
                UITextSmartDashesType::Default
            } else {
                UITextSmartDashesType::No
            }
        }

        #[unsafe(method(inlinePredictionType))]
        fn predicts(&self) -> UITextInlinePredictionType {
            if self.entry().corrects {
                UITextInlinePredictionType::Default
            } else {
                UITextInlinePredictionType::No
            }
        }

        #[unsafe(method(keyboardType))]
        fn keyboard(&self) -> UIKeyboardType {
            match self.entry().keys {
                Keys::Words => UIKeyboardType::Default,
                Keys::Number => UIKeyboardType::NumbersAndPunctuation,
                Keys::Digits => UIKeyboardType::NumberPad,
                Keys::Email => UIKeyboardType::EmailAddress,
                Keys::Phone => UIKeyboardType::PhonePad,
                Keys::Address => UIKeyboardType::URL,
                Keys::Search => UIKeyboardType::WebSearch,
            }
        }

        #[unsafe(method(returnKeyType))]
        fn returns(&self) -> UIReturnKeyType {
            match self.entry().returns {
                Returns::Plain => UIReturnKeyType::Default,
                Returns::Done => UIReturnKeyType::Done,
                Returns::Go => UIReturnKeyType::Go,
                Returns::Next => UIReturnKeyType::Next,
                Returns::Search => UIReturnKeyType::Search,
                Returns::Send => UIReturnKeyType::Send,
            }
        }

        #[unsafe(method(isSecureTextEntry))]
        fn is_secret(&self) -> bool {
            self.entry().secret
        }

        #[unsafe(method_id(textContentType))]
        fn content(&self) -> Option<Retained<UITextContentType>> {
            self.entry().content.and_then(content_type)
        }
    }

    // SAFETY: each has the type it asks for.
    unsafe impl UIKeyInput for TypingView {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.ivars().typing.standing().is_some_and(|s| s.length > 0)
        }

        #[unsafe(method(insertText:))]
        fn insert(&self, words: &NSString) {
            let words = words.to_string();
            self.does(if words == "\n" {
                Change::Return
            } else {
                Change::Insert { words, over: None }
            });
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            self.does(Change::Erase(Erase::Back));
        }
    }

    // SAFETY: every method that has to be there is, with the types it asks for.
    unsafe impl UITextInput for TypingView {
        #[unsafe(method_id(textInRange:))]
        fn text_in(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            let words = self.ivars().typing.words(self.stretch(range));
            Some(NSString::from_str(&words))
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace(&self, range: &UITextRange, words: &NSString) {
            self.does(Change::Insert {
                words: words.to_string(),
                over: Some(self.stretch(range)),
            });
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected(&self) -> Option<Retained<UITextRange>> {
            let now = self.ivars().typing.standing();
            now.map(|s| old::range(s.selected(), self.mtm()))
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected(&self, range: Option<&UITextRange>) {
            let now = self.ivars().typing.standing().map(|s| s.selected());
            let to = range.map(|r| self.stretch(r));
            if let Some(to) = to.filter(|to| now.as_ref() != Some(to)) {
                self.does(Change::Select {
                    anchor: to.start,
                    focus: to.end,
                });
            }
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked(&self) -> Option<Retained<UITextRange>> {
            let now = self.ivars().typing.standing();
            let range = now.and_then(|s| s.composing);
            range.map(|range| old::range(range, self.mtm()))
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_style(
            &self,
        ) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            None
        }

        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_style(&self, _: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>) {}

        #[unsafe(method(setMarkedText:selectedRange:))]
        fn compose(&self, words: Option<&NSString>, selected: NSRange) {
            #[allow(clippy::cast_sign_loss, reason = "the system's own word for none")]
            let none = NSNotFound as usize;
            let end = selected.location.saturating_add(selected.length);
            self.does(Change::Compose {
                words: words.map_or_default(ToString::to_string),
                selected: (selected.location != none).then_some(selected.location..end),
                over: None,
            });
        }

        #[unsafe(method(unmarkText))]
        fn finish(&self) {
            self.does(Change::Finish);
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn start(&self) -> Retained<UITextPosition> {
            old::position(0, self.mtm())
        }

        #[unsafe(method_id(endOfDocument))]
        fn end(&self) -> Retained<UITextPosition> {
            old::position(self.length(), self.mtm())
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn range_between(
            &self,
            from: &UITextPosition,
            to: &UITextPosition,
        ) -> Option<Retained<UITextRange>> {
            let (from, to) = (self.place(from), self.place(to));
            Some(old::range(from.min(to)..from.max(to), self.mtm()))
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_by(
            &self,
            from: &UITextPosition,
            by: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            let to = self.place(from).checked_add_signed(by);
            let to = to.filter(|to| *to <= self.length());
            to.map(|to| old::position(to, self.mtm()))
        }

        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_toward(
            &self,
            from: &UITextPosition,
            way: UITextLayoutDirection,
            by: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            let to = self.toward(self.place(from), way, by);
            Some(old::position(to, self.mtm()))
        }

        #[unsafe(method(comparePosition:toPosition:))]
        fn compare(&self, one: &UITextPosition, other: &UITextPosition) -> NSComparisonResult {
            self.place(one).cmp(&self.place(other)).into()
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            let whole = |at: usize| NSInteger::try_from(at).unwrap_or(NSInteger::MAX);
            whole(self.place(to)).saturating_sub(whole(self.place(from)))
        }

        #[unsafe(method_id(inputDelegate))]
        fn delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.ivars().delegate.borrow().clone()
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_delegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().delegate.borrow_mut() = delegate.map(Message::retain);
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let made = || self.ivars().reader.tokenizer(self);
            self.ivars().tokenizer.get_or_init(made).clone()
        }

        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn farthest(
            &self,
            range: &UITextRange,
            way: UITextLayoutDirection,
        ) -> Option<Retained<UITextPosition>> {
            let range = self.stretch(range);
            let to = if is_back(way) { range.start } else { range.end };
            Some(old::position(to, self.mtm()))
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn extended(
            &self,
            from: &UITextPosition,
            way: UITextLayoutDirection,
        ) -> Option<Retained<UITextRange>> {
            let from = self.place(from);
            let to = if is_back(way) { 0..from } else { from..self.length() };
            Some(old::range(to, self.mtm()))
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn writing_direction(
            &self,
            _: &UITextPosition,
            _: UITextStorageDirection,
        ) -> NSWritingDirection {
            NSWritingDirection::Natural
        }

        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_writing_direction(&self, _: NSWritingDirection, _: &UITextRange) {}

        #[unsafe(method(firstRectForRange:))]
        fn first_rect(&self, range: &UITextRange) -> CGRect {
            let range = self.stretch(range);
            let typing = &self.ivars().typing;
            let first = typing.places(range.clone()).into_iter().next();
            let place = first.or_else(|| typing.caret(range.start));
            self.within(place.unwrap_or_default())
        }

        #[unsafe(method(caretRectForPosition:))]
        fn caret(&self, position: &UITextPosition) -> CGRect {
            const WIDE: f64 = 2.0;
            let caret = self.ivars().typing.caret(self.place(position));
            let caret = self.within(caret.unwrap_or_default());
            CGRect::new(caret.origin, CGSize::new(WIDE, caret.size.height))
        }

        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects(&self, range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
            let places = self.ivars().typing.places(self.stretch(range));
            let places: Vec<_> = places.into_iter().map(|p| self.within(p)).collect();
            old::selection(&places, self.mtm())
        }

        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest(&self, point: CGPoint) -> Option<Retained<UITextPosition>> {
            let at = self.nearest(point);
            at.map(|at| old::position(at, self.mtm()))
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_within(
            &self,
            point: CGPoint,
            range: &UITextRange,
        ) -> Option<Retained<UITextPosition>> {
            let range = self.stretch(range);
            let at = self.nearest(point);
            at.map(|at| old::position(at.clamp(range.start, range.end), self.mtm()))
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn letter_at(&self, point: CGPoint) -> Option<Retained<UITextRange>> {
            let letter = self.letter(point);
            letter.map(|letter| old::range(letter, self.mtm()))
        }
    }
);

#[allow(unsafe_code, reason = "a call that the bindings do not vouch for")]
fn has_words() -> bool {
    // SAFETY: it says yes or no, and reads nothing of what is there.
    unsafe { UIPasteboard::generalPasteboard().hasStrings() }
}

#[allow(unsafe_code, reason = "UIKit's own names")]
fn content_type(content: Content) -> Option<Retained<UITextContentType>> {
    // SAFETY: these are constants of every iOS the library supports.
    let name = unsafe {
        match content {
            Content::Name => UITextContentTypeName,
            Content::GivenName => UITextContentTypeGivenName,
            Content::FamilyName => UITextContentTypeFamilyName,
            Content::Organisation => UITextContentTypeOrganizationName,
            Content::Email => UITextContentTypeEmailAddress,
            Content::Phone => UITextContentTypeTelephoneNumber,
            Content::Street => UITextContentTypeFullStreetAddress,
            Content::City => UITextContentTypeAddressCity,
            Content::Region => UITextContentTypeAddressState,
            Content::PostalCode => UITextContentTypePostalCode,
            Content::Country => UITextContentTypeCountryName,
            Content::Username => UITextContentTypeUsername,
            Content::Password => UITextContentTypePassword,
            Content::NewPassword => UITextContentTypeNewPassword,
            Content::OneTimeCode => UITextContentTypeOneTimeCode,
            _ => return None,
        }
    };
    Some(name.retain())
}

fn is_back(way: UITextLayoutDirection) -> bool {
    way == UITextLayoutDirection::Left || way == UITextLayoutDirection::Up
}

impl TypingView {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(
        typing: Rc<dyn Typing>,
        keys: Rc<dyn TouchKeys>,
        reader: Rc<TouchReader>,
        main: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Client {
            typing,
            keys,
            reader,
            watch: RefCell::default(),
            place: RefCell::default(),
            delegate: RefCell::default(),
            tokenizer: OnceCell::new(),
        });
        // SAFETY: `UIView`'s own initialiser.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        let mode = UITextInteractionMode::Editable;
        let interaction = UITextInteraction::textInteractionForMode(mode, main);
        // SAFETY: the view conforms to `UITextInput`, and outlives what it holds.
        unsafe { interaction.setTextInput(Some(&view)) };
        view.addInteraction(ProtocolObject::from_ref(&*interaction));
        view
    }

    fn entry(&self) -> Entry {
        self.ivars().typing.entry().unwrap_or_default()
    }

    /// Does what the keyboard asks, and notes that it knows of it.
    fn does(&self, change: Change) {
        let client = self.ivars();
        client.typing.change(change);
        client.watch.borrow_mut().knows(&*client.typing);
        client.keys.changed();
    }

    /// Does what the keyboard did not ask for, and tells it.
    fn does_unasked(&self, change: Change) {
        self.around(|| self.does(change));
    }

    fn around(&self, work: impl FnOnce()) {
        let delegate = self.ivars().delegate.borrow().clone();
        let me = ProtocolObject::from_ref(self);
        if let Some(delegate) = &delegate {
            delegate.textWillChange(Some(me));
            delegate.selectionWillChange(Some(me));
        }
        work();
        if let Some(delegate) = &delegate {
            delegate.selectionDidChange(Some(me));
            delegate.textDidChange(Some(me));
        }
    }

    fn pressed(&self, presses: &NSSet<UIPress>, down: bool) -> bool {
        let mut all = true;
        for press in presses {
            all &= self.ivars().keys.press(&press, down);
        }
        all
    }

    fn may(&self, action: Sel) -> bool {
        let (entry, Some(now)) = (self.entry(), self.ivars().typing.standing()) else {
            return false;
        };
        let some = !now.selected().is_empty();
        if action == sel!(copy:) {
            some && !entry.secret
        } else if action == sel!(cut:) {
            some && !entry.secret && !entry.read_only
        } else if action == sel!(paste:) {
            // Whether there is something is asked without reading it.
            !entry.read_only && has_words()
        } else if action == sel!(select:) {
            !some && now.length > 0
        } else if action == sel!(selectAll:) {
            now.selected().len() < now.length
        } else {
            false
        }
    }

    fn length(&self) -> usize {
        self.ivars().typing.standing().map_or(0, |s| s.length)
    }

    fn place(&self, position: &UITextPosition) -> usize {
        old::place(position).unwrap_or(0).min(self.length())
    }

    fn stretch(&self, range: &UITextRange) -> Range<usize> {
        let length = self.length();
        let range = old::stretch(range).unwrap_or(0..0);
        range.start.min(length)..range.end.min(length)
    }

    /// Goes as the letters are seen, as the caret does.
    fn toward(&self, from: usize, way: UITextLayoutDirection, by: NSInteger) -> usize {
        let (go, back) = match way {
            UITextLayoutDirection::Left => (Go::Left, Go::Right),
            UITextLayoutDirection::Up => (Go::Up, Go::Down),
            UITextLayoutDirection::Down => (Go::Down, Go::Up),
            _ => (Go::Right, Go::Left),
        };
        let go = if by < 0 { back } else { go };
        let mut at = from;
        for _ in 0..by.unsigned_abs() {
            let next = self.ivars().typing.after(at, go);
            if next == at {
                break;
            }
            at = next;
        }
        at
    }

    /// A place in the view above, in this one.
    fn within(&self, place: Rect) -> CGRect {
        let own = self.ivars().place.borrow();
        CGRect::new(
            CGPoint::new(place.x - own.x, place.y - own.y),
            CGSize::new(place.width, place.height),
        )
    }

    fn nearest(&self, point: CGPoint) -> Option<usize> {
        let own = *self.ivars().place.borrow();
        self.ivars()
            .typing
            .nearest((point.x + own.x, point.y + own.y))
    }

    fn letter(&self, point: CGPoint) -> Option<Range<usize>> {
        let at = self.nearest(point)?;
        let typing = &self.ivars().typing;
        // The letter is on one side of the place, and which is seen by where it
        // stands.
        let own = *self.ivars().place.borrow();
        let on = |range: &Range<usize>| {
            let places = typing.places(range.clone());
            let x = point.x + own.x;
            places.iter().any(|p| (p.x..p.x + p.width).contains(&x))
        };
        let before = at.checked_sub(1).map(|before| before..at);
        let after = Some(at..at.saturating_add(1)).filter(|r| r.end <= self.length());
        before.into_iter().chain(after).find(on)
    }

    fn stand(&self) {
        let Some(field) = self.ivars().typing.field() else {
            return;
        };
        if self.ivars().place.replace(field) != field {
            let (at, size) = (
                CGPoint::new(field.x, field.y),
                // The adapter takes no view that has no size.
                CGSize::new(field.width.max(1.0), field.height.max(1.0)),
            );
            self.setFrame(CGRect::new(at, size));
        }
    }
}

/// An iPhone's and an iPad's keyboard, for one window.
pub struct TouchKeyboard {
    view: Retained<TypingView>,
}

impl core::fmt::Debug for TouchKeyboard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TouchKeyboard").finish_non_exhaustive()
    }
}

impl TouchKeyboard {
    /// Lets the system type into whatever field `typing` has, over `above`, which
    /// is what the library draws in, from its top left.
    #[must_use]
    pub fn new(
        above: &UIView,
        typing: Rc<dyn Typing>,
        keys: Rc<dyn TouchKeys>,
        reader: Rc<TouchReader>,
        main: MainThreadMarker,
    ) -> Self {
        let view = TypingView::new(typing, keys, reader, main);
        view.setHidden(true);
        above.addSubview(&view);
        Self { view }
    }

    /// The view that the system types into.
    #[must_use]
    pub fn view(&self) -> &UIView {
        &self.view
    }

    /// Tells the system what it did not do itself, and puts the view over the
    /// field. A host calls this after each frame.
    pub fn frame(&self) {
        let view = &self.view;
        let client = view.ivars();
        view.stand();
        let notices = client.watch.borrow_mut().look(&*client.typing);
        for notice in notices {
            match notice {
                Notice::Began(_) => {
                    view.setHidden(false);
                    if view.isFirstResponder() {
                        // The same view, and another field or another keyboard.
                        let field = client.typing.standing().map(|s| s.field);
                        client.reader.types_into(view, field);
                        view.around(|| ());
                        view.reloadInputViews();
                    } else {
                        view.becomeFirstResponder();
                    }
                }
                Notice::Ended => {
                    view.resignFirstResponder();
                    view.setHidden(true);
                }
                Notice::Words(_) | Notice::Selected(_) => view.around(|| ()),
                Notice::Moved(_) => {}
            }
        }
    }
}

impl Drop for TouchKeyboard {
    fn drop(&mut self) {
        self.view.resignFirstResponder();
        self.view.removeFromSuperview();
    }
}
